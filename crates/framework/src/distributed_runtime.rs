#[cfg(feature = "distributed")]
use async_trait::async_trait;
#[cfg(feature = "distributed")]
use ballista_core::extension::{
    ballista_aggregate_functions, ballista_scalar_functions, ballista_window_functions,
};
#[cfg(feature = "distributed")]
use datafusion::catalog::{Session, TableProviderFactory};
#[cfg(feature = "distributed")]
use datafusion::datasource::TableProvider;
#[cfg(feature = "distributed")]
use datafusion::execution::context::SessionState;
#[cfg(feature = "distributed")]
use datafusion::execution::runtime_env::RuntimeEnv;
#[cfg(feature = "distributed")]
use datafusion::execution::session_state::SessionStateBuilder;
#[cfg(feature = "distributed")]
use datafusion::logical_expr::CreateExternalTable;
#[cfg(feature = "distributed")]
use datafusion::prelude::SessionConfig;
#[cfg(feature = "distributed")]
use futures::executor;
#[cfg(feature = "distributed")]
use lance::datafusion::LanceTableProvider;
#[cfg(feature = "distributed")]
use lance::Dataset;
#[cfg(feature = "distributed")]
use std::sync::Arc;

#[cfg(feature = "distributed")]
pub(crate) fn df_exec_err(msg: impl Into<String>) -> datafusion::error::DataFusionError {
    datafusion::error::DataFusionError::Execution(msg.into())
}

#[cfg(feature = "distributed")]
pub(crate) fn block_on_lance<T, E, F>(future: F) -> datafusion::error::Result<T>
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
#[derive(Debug, Default)]
pub(crate) struct LanceTableFactory;

#[cfg(feature = "distributed")]
#[async_trait]
impl TableProviderFactory for LanceTableFactory {
    async fn create(
        &self,
        _state: &dyn Session,
        cmd: &CreateExternalTable,
    ) -> datafusion::error::Result<Arc<dyn TableProvider>> {
        let uri = cmd.location.to_string();
        let dataset = Dataset::open(&uri)
            .await
            .map_err(|e| df_exec_err(format!("failed to open lance dataset '{uri}': {e}")))?;
        Ok(Arc::new(LanceTableProvider::new(
            Arc::new(dataset),
            false,
            false,
        )))
    }
}

#[cfg(feature = "distributed")]
pub(crate) fn build_distributed_session_state(
    config: SessionConfig,
    runtime: Arc<RuntimeEnv>,
) -> datafusion::common::Result<SessionState> {
    let mut state = SessionStateBuilder::new()
        .with_default_features()
        .with_config(config)
        .with_runtime_env(runtime)
        .with_scalar_functions(ballista_scalar_functions())
        .with_aggregate_functions(ballista_aggregate_functions())
        .with_window_functions(ballista_window_functions())
        .build();
    state
        .table_factories_mut()
        .insert("LANCE".to_string(), Arc::new(LanceTableFactory));
    Ok(state)
}
