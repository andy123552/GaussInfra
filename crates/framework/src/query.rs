use anyhow::Result;
use arrow_array::RecordBatch;
#[cfg(feature = "distributed")]
use async_trait::async_trait;
#[cfg(feature = "distributed")]
use ballista::prelude::SessionConfigExt;
#[cfg(feature = "distributed")]
use datafusion::catalog::{Session, TableProviderFactory};
#[cfg(feature = "distributed")]
use datafusion::execution::context::SessionState;
#[cfg(feature = "distributed")]
use datafusion::execution::runtime_env::RuntimeEnvBuilder;
#[cfg(feature = "distributed")]
use datafusion::execution::session_state::SessionStateBuilder;
#[cfg(feature = "distributed")]
use datafusion::logical_expr::CreateExternalTable;
#[cfg(feature = "distributed")]
use datafusion::prelude::SessionConfig;
use datafusion::{datasource::TableProvider, prelude::SessionContext};
use futures::TryStreamExt;
#[cfg(feature = "distributed")]
use lance::datafusion::LanceTableProvider;
use lance::Dataset;
use std::sync::Arc;

#[cfg(feature = "distributed")]
use crate::distributed_serde::lance_ballista_logical_serde;

pub fn create_session(tables: Vec<(&str, Arc<dyn TableProvider>)>) -> Result<SessionContext> {
    let ctx = SessionContext::new();
    for (name, provider) in tables {
        ctx.register_table(name, provider)?;
    }
    Ok(ctx)
}

pub async fn sql_query(ctx: &SessionContext, sql: &str) -> Result<Vec<RecordBatch>> {
    let df = ctx.sql(sql).await?;
    Ok(df.collect().await?)
}

#[cfg(feature = "distributed")]
#[derive(Debug, Default)]
struct LanceTableFactory;

#[cfg(feature = "distributed")]
#[async_trait]
impl TableProviderFactory for LanceTableFactory {
    async fn create(
        &self,
        _state: &dyn Session,
        cmd: &CreateExternalTable,
    ) -> datafusion::error::Result<Arc<dyn TableProvider>> {
        let uri = cmd.location.to_string();
        let dataset = Dataset::open(&uri).await.map_err(|e| {
            datafusion::error::DataFusionError::Execution(format!(
                "failed to open lance dataset '{uri}': {e}"
            ))
        })?;
        Ok(Arc::new(LanceTableProvider::new(
            Arc::new(dataset),
            false,
            false,
        )))
    }
}

#[cfg(feature = "distributed")]
fn distributed_client_state() -> datafusion::common::Result<SessionState> {
    let runtime = Arc::new(RuntimeEnvBuilder::new().build()?);
    let config = SessionConfig::new_with_ballista()
        .with_ballista_logical_extension_codec(lance_ballista_logical_serde());
    let mut state = SessionStateBuilder::new()
        .with_default_features()
        .with_config(config)
        .with_runtime_env(runtime)
        .build();
    state
        .table_factories_mut()
        .insert("LANCE".to_string(), Arc::new(LanceTableFactory));
    Ok(state)
}

#[cfg(feature = "distributed")]
pub async fn distributed_sql_query(scheduler: &str, sql: &str) -> Result<Vec<RecordBatch>> {
    distributed_sql_script(scheduler, &[sql]).await
}

#[cfg(feature = "distributed")]
pub async fn distributed_sql_script(
    scheduler: &str,
    statements: &[impl AsRef<str>],
) -> Result<Vec<RecordBatch>> {
    use ballista::prelude::SessionContextExt;

    if statements.is_empty() {
        anyhow::bail!("distributed SQL script is empty");
    }

    let scheduler_url = format!("df://{scheduler}");
    let state = distributed_client_state()?;
    let ctx = SessionContext::remote_with_state(&scheduler_url, state).await?;
    let mut last_batches = Vec::new();

    for statement in statements {
        let sql = statement.as_ref();
        let df = ctx.sql(sql).await?;
        last_batches = df.collect().await?;
    }

    Ok(last_batches)
}

pub async fn vector_search(
    dataset: &Dataset,
    column: &str,
    query: &[f32],
    k: usize,
    filter: Option<&str>,
) -> Result<Vec<RecordBatch>> {
    let query_array = arrow_array::Float32Array::from(query.to_vec());

    let mut scanner = dataset.scan();
    scanner.nearest(column, &query_array, k)?;
    if let Some(expr) = filter {
        scanner.filter(expr)?;
    }

    let stream = scanner.try_into_stream().await?;
    Ok(stream.try_collect::<Vec<_>>().await?)
}
