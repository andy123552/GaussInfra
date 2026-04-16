#[cfg(feature = "distributed")]
use ballista_core::serde::BallistaLogicalExtensionCodec;
#[cfg(feature = "distributed")]
use datafusion::catalog::TableProvider;
#[cfg(feature = "distributed")]
use datafusion::common::{DataFusionError, Result as DFResult, TableReference};
#[cfg(feature = "distributed")]
use datafusion::execution::context::TaskContext;
#[cfg(feature = "distributed")]
use datafusion::logical_expr::{Extension, LogicalPlan};
#[cfg(feature = "distributed")]
use datafusion_proto::logical_plan::LogicalExtensionCodec;
#[cfg(feature = "distributed")]
use futures::executor;
#[cfg(feature = "distributed")]
use lance::datafusion::LanceTableProvider;
#[cfg(feature = "distributed")]
use lance::Dataset;
#[cfg(feature = "distributed")]
use prost::Message;
#[cfg(feature = "distributed")]
use std::sync::Arc;

#[cfg(feature = "distributed")]
const LANCE_TABLE_PROVIDER_MAGIC: &str = "gaussinfra.lance_table_provider.v1";

#[cfg(feature = "distributed")]
fn df_exec_err(msg: impl Into<String>) -> DataFusionError {
    DataFusionError::Execution(msg.into())
}

#[cfg(feature = "distributed")]
fn block_on_lance<T, E, F>(future: F) -> DFResult<T>
where
    F: std::future::Future<Output = std::result::Result<T, E>>,
    E: std::fmt::Display,
{
    match tokio::runtime::Handle::try_current() {
        Ok(handle) => {
            let _guard = handle.enter();
            executor::block_on(future).map_err(|e| df_exec_err(e.to_string()))
        }
        Err(_) => {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| df_exec_err(format!("failed to create tokio runtime: {e}")))?;
            runtime
                .block_on(future)
                .map_err(|e| df_exec_err(e.to_string()))
        }
    }
}

#[cfg(feature = "distributed")]
#[derive(Clone, PartialEq, Message)]
struct LanceTableProviderProto {
    #[prost(string, tag = "1")]
    magic: String,
    #[prost(string, tag = "2")]
    uri: String,
}

#[cfg(feature = "distributed")]
#[derive(Debug)]
pub struct LanceLogicalPlanSerde {
    fallback_logical_serde: Arc<dyn LogicalExtensionCodec>,
}

#[cfg(feature = "distributed")]
impl Default for LanceLogicalPlanSerde {
    fn default() -> Self {
        Self {
            fallback_logical_serde: Arc::new(BallistaLogicalExtensionCodec::default()),
        }
    }
}

#[cfg(feature = "distributed")]
impl LogicalExtensionCodec for LanceLogicalPlanSerde {
    fn try_decode(
        &self,
        buf: &[u8],
        inputs: &[LogicalPlan],
        ctx: &TaskContext,
    ) -> DFResult<Extension> {
        self.fallback_logical_serde.try_decode(buf, inputs, ctx)
    }

    fn try_encode(&self, node: &Extension, buf: &mut Vec<u8>) -> DFResult<()> {
        self.fallback_logical_serde.try_encode(node, buf)
    }

    fn try_decode_table_provider(
        &self,
        buf: &[u8],
        table_ref: &TableReference,
        schema: datafusion::arrow::datatypes::SchemaRef,
        ctx: &TaskContext,
    ) -> DFResult<Arc<dyn TableProvider>> {
        if let Ok(proto) = LanceTableProviderProto::decode(buf) {
            if proto.magic == LANCE_TABLE_PROVIDER_MAGIC {
                if proto.uri.is_empty() {
                    return Err(df_exec_err(format!(
                        "missing dataset uri for Lance table '{table_ref}'"
                    )));
                }
                let dataset = block_on_lance(Dataset::open(&proto.uri))?;
                return Ok(Arc::new(LanceTableProvider::new(
                    Arc::new(dataset),
                    false,
                    false,
                )));
            }
        }

        self.fallback_logical_serde
            .try_decode_table_provider(buf, table_ref, schema, ctx)
    }

    fn try_encode_table_provider(
        &self,
        table_ref: &TableReference,
        node: Arc<dyn TableProvider>,
        buf: &mut Vec<u8>,
    ) -> DFResult<()> {
        if let Some(provider) = node.as_any().downcast_ref::<LanceTableProvider>() {
            let proto = LanceTableProviderProto {
                magic: LANCE_TABLE_PROVIDER_MAGIC.to_string(),
                uri: provider.dataset().uri().to_string(),
            };
            proto.encode(buf).map_err(|e| {
                df_exec_err(format!(
                    "failed to encode Lance table provider for '{table_ref}': {e}"
                ))
            })?;
            return Ok(());
        }

        self.fallback_logical_serde
            .try_encode_table_provider(table_ref, node, buf)
    }
}

#[cfg(feature = "distributed")]
pub fn lance_ballista_logical_serde() -> Arc<dyn LogicalExtensionCodec> {
    Arc::new(LanceLogicalPlanSerde::default())
}
