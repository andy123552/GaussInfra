#[cfg(feature = "distributed")]
use ballista_core::serde::BallistaLogicalExtensionCodec;
#[cfg(feature = "distributed")]
use datafusion::catalog::TableProvider;
#[cfg(feature = "distributed")]
use datafusion::common::{Result as DFResult, TableReference};
#[cfg(feature = "distributed")]
use datafusion::execution::context::TaskContext;
#[cfg(feature = "distributed")]
use datafusion::logical_expr::{Extension, LogicalPlan};
#[cfg(feature = "distributed")]
use datafusion_proto::logical_plan::LogicalExtensionCodec;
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
use crate::distributed_runtime::{block_on_lance, df_exec_err};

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
        Self::with_fallback(Arc::new(BallistaLogicalExtensionCodec::default()))
    }
}

#[cfg(feature = "distributed")]
impl LanceLogicalPlanSerde {
    fn with_fallback(fallback_logical_serde: Arc<dyn LogicalExtensionCodec>) -> Self {
        Self {
            fallback_logical_serde,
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

#[cfg(all(test, feature = "distributed"))]
mod tests {
    use super::*;
    use datafusion::arrow::datatypes::Schema;
    use datafusion::common::DataFusionError;
    use datafusion::execution::context::SessionContext;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Debug, Default)]
    struct RecordingFallbackCodec {
        decode_table_provider_calls: AtomicUsize,
    }

    impl RecordingFallbackCodec {
        fn decode_table_provider_calls(&self) -> usize {
            self.decode_table_provider_calls.load(Ordering::SeqCst)
        }
    }

    impl LogicalExtensionCodec for RecordingFallbackCodec {
        fn try_decode(
            &self,
            _buf: &[u8],
            _inputs: &[LogicalPlan],
            _ctx: &TaskContext,
        ) -> DFResult<Extension> {
            Err(DataFusionError::Internal(
                "unexpected logical extension fallback decode".to_string(),
            ))
        }

        fn try_encode(&self, _node: &Extension, _buf: &mut Vec<u8>) -> DFResult<()> {
            Err(DataFusionError::Internal(
                "unexpected logical extension fallback encode".to_string(),
            ))
        }

        fn try_decode_table_provider(
            &self,
            _buf: &[u8],
            _table_ref: &TableReference,
            _schema: datafusion::arrow::datatypes::SchemaRef,
            _ctx: &TaskContext,
        ) -> DFResult<Arc<dyn TableProvider>> {
            self.decode_table_provider_calls
                .fetch_add(1, Ordering::SeqCst);
            Err(df_exec_err("fallback decode table provider"))
        }

        fn try_encode_table_provider(
            &self,
            _table_ref: &TableReference,
            _node: Arc<dyn TableProvider>,
            _buf: &mut Vec<u8>,
        ) -> DFResult<()> {
            Err(DataFusionError::Internal(
                "unexpected logical extension fallback encode table provider".to_string(),
            ))
        }
    }

    fn task_ctx() -> Arc<TaskContext> {
        SessionContext::new().task_ctx()
    }

    #[test]
    fn wrong_magic_table_provider_payload_falls_back() {
        let fallback = Arc::new(RecordingFallbackCodec::default());
        let serde = LanceLogicalPlanSerde::with_fallback(fallback.clone());
        let schema = Arc::new(Schema::empty());
        let table_ref = TableReference::bare("demo");
        let ctx = task_ctx();
        let buf = LanceTableProviderProto {
            magic: "gaussinfra.other_provider.v1".to_string(),
            uri: "memory://ignored".to_string(),
        }
        .encode_to_vec();

        let err = serde
            .try_decode_table_provider(&buf, &table_ref, schema, ctx.as_ref())
            .unwrap_err();

        assert_eq!(fallback.decode_table_provider_calls(), 1);
        assert!(err.to_string().contains("fallback decode table provider"));
    }

    #[test]
    fn truncated_table_provider_payload_falls_back_without_panicking() {
        let fallback = Arc::new(RecordingFallbackCodec::default());
        let serde = LanceLogicalPlanSerde::with_fallback(fallback.clone());
        let schema = Arc::new(Schema::empty());
        let table_ref = TableReference::bare("demo");
        let ctx = task_ctx();
        let mut buf = LanceTableProviderProto {
            magic: LANCE_TABLE_PROVIDER_MAGIC.to_string(),
            uri: "memory://ignored".to_string(),
        }
        .encode_to_vec();
        buf.truncate(buf.len().saturating_sub(1));

        let err = serde
            .try_decode_table_provider(&buf, &table_ref, schema, ctx.as_ref())
            .unwrap_err();

        assert_eq!(fallback.decode_table_provider_calls(), 1);
        assert!(err.to_string().contains("fallback decode table provider"));
    }

    #[test]
    fn missing_uri_returns_execution_error() {
        let fallback = Arc::new(RecordingFallbackCodec::default());
        let serde = LanceLogicalPlanSerde::with_fallback(fallback.clone());
        let schema = Arc::new(Schema::empty());
        let table_ref = TableReference::bare("demo");
        let ctx = task_ctx();
        let buf = LanceTableProviderProto {
            magic: LANCE_TABLE_PROVIDER_MAGIC.to_string(),
            uri: String::new(),
        }
        .encode_to_vec();

        let err = serde
            .try_decode_table_provider(&buf, &table_ref, schema, ctx.as_ref())
            .unwrap_err();

        assert_eq!(fallback.decode_table_provider_calls(), 0);
        assert!(matches!(err, DataFusionError::Execution(_)));
    }
}
