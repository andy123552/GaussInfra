#[cfg(not(feature = "distributed"))]
use anyhow::bail;
#[cfg(feature = "distributed")]
use anyhow::Context;
use anyhow::Result;

#[cfg(feature = "distributed")]
use async_trait::async_trait;
#[cfg(feature = "distributed")]
use ballista_core::config::TaskSchedulingPolicy;
#[cfg(feature = "distributed")]
use ballista_core::extension::{
    ballista_aggregate_functions, ballista_scalar_functions, ballista_window_functions,
};
#[cfg(feature = "distributed")]
use ballista_core::serde::BallistaPhysicalExtensionCodec;
#[cfg(feature = "distributed")]
use ballista_executor::executor_process::{start_executor_process, ExecutorProcessConfig};
#[cfg(feature = "distributed")]
use ballista_scheduler::cluster::BallistaCluster;
#[cfg(feature = "distributed")]
use ballista_scheduler::config::SchedulerConfig;
#[cfg(feature = "distributed")]
use ballista_scheduler::scheduler_process;
#[cfg(feature = "distributed")]
use datafusion::catalog::{Session, TableProviderFactory};
#[cfg(feature = "distributed")]
use datafusion::datasource::TableProvider;
#[cfg(feature = "distributed")]
use datafusion::execution::context::{SessionState, TaskContext};
#[cfg(feature = "distributed")]
use datafusion::execution::runtime_env::{RuntimeEnv, RuntimeEnvBuilder};
#[cfg(feature = "distributed")]
use datafusion::execution::session_state::SessionStateBuilder;
#[cfg(feature = "distributed")]
use datafusion::logical_expr::CreateExternalTable;
#[cfg(feature = "distributed")]
use datafusion::physical_plan::ExecutionPlan;
#[cfg(feature = "distributed")]
use datafusion::prelude::SessionConfig;
#[cfg(feature = "distributed")]
use datafusion_proto::physical_plan::{ComposedPhysicalExtensionCodec, PhysicalExtensionCodec};
#[cfg(feature = "distributed")]
use futures::executor;
#[cfg(feature = "distributed")]
use lance::datafusion::LanceTableProvider;
#[cfg(feature = "distributed")]
use lance::io::exec::filtered_read::FilteredReadExec;
#[cfg(feature = "distributed")]
use lance::io::exec::filtered_read_proto::{
    filtered_read_exec_from_proto, filtered_read_exec_to_proto,
};
#[cfg(feature = "distributed")]
use lance::Dataset;
#[cfg(feature = "distributed")]
use lance_datafusion::pb::FilteredReadExecProto;
#[cfg(feature = "distributed")]
use prost::Message;
#[cfg(feature = "distributed")]
use std::net::SocketAddr;
#[cfg(feature = "distributed")]
use std::sync::Arc;

#[cfg(feature = "distributed")]
use crate::distributed_serde::lance_ballista_logical_serde;

#[cfg(feature = "distributed")]
fn split_host_port(addr: &str) -> Result<(String, u16)> {
    let (host, port) = addr
        .rsplit_once(':')
        .with_context(|| format!("invalid address '{addr}', expected host:port"))?;
    let port = port
        .parse::<u16>()
        .with_context(|| format!("invalid port in address '{addr}'"))?;
    Ok((host.to_string(), port))
}

#[cfg(feature = "distributed")]
fn df_exec_err(msg: impl Into<String>) -> datafusion::error::DataFusionError {
    datafusion::error::DataFusionError::Execution(msg.into())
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
fn build_session_state(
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

#[cfg(feature = "distributed")]
#[derive(Debug, Clone)]
struct LanceTableRegistration {
    name: String,
    path: String,
}

#[cfg(feature = "distributed")]
fn parse_lance_table_registration(raw: &str) -> Result<LanceTableRegistration> {
    let (name, path) = raw
        .split_once('=')
        .with_context(|| format!("invalid --lance-table '{raw}', expected name=path"))?;
    let name = name.trim();
    let path = path.trim();
    if name.is_empty() || path.is_empty() {
        anyhow::bail!("invalid --lance-table '{raw}', expected non-empty name and path");
    }
    Ok(LanceTableRegistration {
        name: name.to_string(),
        path: path.to_string(),
    })
}

#[cfg(feature = "distributed")]
fn parse_lance_table_registrations(raw: &[String]) -> Result<Vec<LanceTableRegistration>> {
    raw.iter()
        .map(String::as_str)
        .map(parse_lance_table_registration)
        .collect()
}

#[cfg(feature = "distributed")]
fn register_lance_tables_in_state(
    state: &SessionState,
    tables: &[LanceTableRegistration],
) -> datafusion::common::Result<()> {
    for table in tables {
        let dataset = block_on_lance(Dataset::open(&table.path))?;
        let provider: Arc<dyn TableProvider> =
            Arc::new(LanceTableProvider::new(Arc::new(dataset), false, false));
        let schema = state.schema_for_ref(table.name.as_str())?;
        let replaced = schema.register_table(table.name.clone(), provider)?;
        if replaced.is_some() {
            return Err(df_exec_err(format!(
                "lance table '{}' already exists in session schema",
                table.name
            )));
        }
    }
    Ok(())
}

#[cfg(feature = "distributed")]
fn scheduler_session_builder(
    tables: Arc<Vec<LanceTableRegistration>>,
) -> Arc<dyn Fn(SessionConfig) -> datafusion::common::Result<SessionState> + Send + Sync> {
    Arc::new(move |config: SessionConfig| {
        let runtime = Arc::new(RuntimeEnvBuilder::new().build()?);
        let state = build_session_state(config, runtime)?;
        register_lance_tables_in_state(&state, tables.as_ref())?;
        Ok(state)
    })
}

#[cfg(feature = "distributed")]
fn state_from_task_ctx(ctx: &TaskContext) -> datafusion::common::Result<SessionState> {
    build_session_state(ctx.session_config().clone(), ctx.runtime_env().clone())
}

#[cfg(feature = "distributed")]
fn block_on_lance<T, E, F>(future: F) -> datafusion::error::Result<T>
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
struct LanceFilteredReadPlanSerde;

#[cfg(feature = "distributed")]
impl PhysicalExtensionCodec for LanceFilteredReadPlanSerde {
    fn try_decode(
        &self,
        buf: &[u8],
        inputs: &[Arc<dyn ExecutionPlan>],
        ctx: &TaskContext,
    ) -> datafusion::error::Result<Arc<dyn ExecutionPlan>> {
        let proto = FilteredReadExecProto::decode(buf).map_err(|e| {
            df_exec_err(format!(
                "failed to decode Lance FilteredReadExec proto: {e}"
            ))
        })?;
        let state = state_from_task_ctx(ctx)?;
        let index_input = inputs.first().cloned();
        let exec = block_on_lance(filtered_read_exec_from_proto(
            proto,
            None,
            index_input,
            &state,
        ))?;
        Ok(Arc::new(exec))
    }

    fn try_encode(
        &self,
        node: Arc<dyn ExecutionPlan>,
        buf: &mut Vec<u8>,
    ) -> datafusion::error::Result<()> {
        let Some(exec) = node.as_any().downcast_ref::<FilteredReadExec>() else {
            return Err(df_exec_err(format!(
                "Lance serializer/deserializer does not support physical plan '{}'",
                node.name()
            )));
        };
        let runtime = Arc::new(RuntimeEnvBuilder::new().build()?);
        let state = build_session_state(SessionConfig::new(), runtime)?;
        let proto = block_on_lance(filtered_read_exec_to_proto(exec, &state))?;
        proto.encode(buf).map_err(|e| {
            df_exec_err(format!(
                "failed to encode Lance FilteredReadExec proto: {e}"
            ))
        })?;
        Ok(())
    }
}

#[cfg(feature = "distributed")]
fn composed_physical_plan_serde() -> Arc<dyn PhysicalExtensionCodec> {
    Arc::new(ComposedPhysicalExtensionCodec::new(vec![
        Arc::new(LanceFilteredReadPlanSerde),
        Arc::new(BallistaPhysicalExtensionCodec::default()),
    ]))
}

#[cfg(feature = "distributed")]
pub async fn start_scheduler(bind_addr: &str, lance_tables: &[String]) -> Result<()> {
    let (bind_host, bind_port) = split_host_port(bind_addr)?;
    let lance_tables = Arc::new(parse_lance_table_registrations(lance_tables)?);
    let mut config = SchedulerConfig::default()
        .with_hostname(bind_host.clone())
        .with_port(bind_port)
        .with_scheduler_policy(TaskSchedulingPolicy::PullStaged)
        .with_override_session_builder(scheduler_session_builder(lance_tables));
    config.bind_host = bind_host;
    config.override_logical_codec = Some(lance_ballista_logical_serde());
    config.override_physical_codec = Some(composed_physical_plan_serde());

    let cluster = BallistaCluster::new_from_config(&config)
        .await
        .context("failed to initialize ballista cluster state")?;

    let addr: SocketAddr = format!("{}:{}", config.bind_host, config.bind_port)
        .parse()
        .with_context(|| format!("invalid scheduler bind address '{bind_addr}'"))?;

    scheduler_process::start_server(cluster, addr, Arc::new(config))
        .await
        .context("ballista scheduler exited with error")
}

#[cfg(feature = "distributed")]
pub async fn start_executor(scheduler_addr: &str, bind_addr: &str, data_path: &str) -> Result<()> {
    let (bind_host, bind_port) = split_host_port(bind_addr)?;
    let grpc_port = bind_port
        .checked_add(1)
        .context("executor bind port must be <= 65534")?;
    let (scheduler_host, scheduler_port) = split_host_port(scheduler_addr)?;
    std::fs::create_dir_all(data_path)
        .with_context(|| format!("failed to create executor work dir '{data_path}'"))?;

    let config = ExecutorProcessConfig {
        bind_host,
        port: bind_port,
        grpc_port,
        scheduler_host,
        scheduler_port,
        work_dir: Some(data_path.to_string()),
        task_scheduling_policy: TaskSchedulingPolicy::PullStaged,
        override_physical_codec: Some(composed_physical_plan_serde()),
        ..Default::default()
    };

    start_executor_process(Arc::new(config))
        .await
        .context("ballista executor exited with error")
}

#[cfg(not(feature = "distributed"))]
pub async fn start_scheduler(bind_addr: &str, _lance_tables: &[String]) -> Result<()> {
    bail!(
        "distributed mode requires build feature 'distributed'; scheduler requested at {bind_addr}"
    )
}

#[cfg(not(feature = "distributed"))]
pub async fn start_executor(scheduler_addr: &str, bind_addr: &str, data_path: &str) -> Result<()> {
    bail!(
        "distributed mode requires build feature 'distributed'; executor requested with scheduler={scheduler_addr}, bind={bind_addr}, data_path={data_path}"
    )
}
