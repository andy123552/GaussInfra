use anyhow::Result;
use clap::{Parser, Subcommand};
use gaussinfra_framework::{
    build_test_batches, cluster, count_rows, query, random_query_vector, storage,
};
#[cfg(feature = "distributed")]
use std::fs;
use tracing::info;
use tracing_subscriber::EnvFilter;

#[derive(Parser, Debug)]
#[command(author, version, about)]
struct Cli {
    #[command(subcommand)]
    mode: Mode,
}

#[derive(Subcommand, Debug)]
enum Mode {
    /// Single-node mode: DataFusion + Lance direct query.
    Standalone {
        #[arg(long)]
        data_path: String,
        #[arg(
            long,
            default_value = "SELECT * FROM data WHERE category = 'building' LIMIT 10"
        )]
        sql: String,
        #[arg(long, default_value_t = 10)]
        k: usize,
    },
    /// Start Ballista scheduler.
    Scheduler {
        #[arg(long, default_value = "0.0.0.0:50050")]
        bind: String,
        /// Register Lance table in scheduler session as name=path.
        #[arg(long = "lance-table")]
        lance_tables: Vec<String>,
    },
    /// Start Ballista executor.
    Executor {
        #[arg(long)]
        scheduler: String,
        #[arg(long, default_value = "127.0.0.1:50051")]
        bind: String,
        #[arg(long)]
        data_path: String,
    },
    /// Submit SQL to Ballista scheduler and fetch results.
    #[cfg(feature = "distributed")]
    DistributedQuery {
        #[arg(long)]
        scheduler: String,
        #[arg(long, default_value = "SELECT 1 AS ok")]
        sql: String,
        #[arg(long, conflicts_with = "sql")]
        sql_file: Option<String>,
        #[arg(long = "prepare-sql-file")]
        prepare_sql_files: Vec<String>,
    },
    /// Generate and ingest test data.
    Ingest {
        #[arg(long)]
        data_path: String,
        #[arg(long, default_value_t = 10_000)]
        num_rows: usize,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    init_tracing();
    let cli = Cli::parse();

    match cli.mode {
        Mode::Ingest {
            data_path,
            num_rows,
        } => {
            let batches = build_test_batches(num_rows, 1024)?;
            let rows = count_rows(&batches);
            let _dataset = storage::write_batches(&data_path, batches).await?;
            info!(rows, data_path = %data_path, "ingest complete");
        }
        Mode::Standalone { data_path, sql, k } => {
            let dataset = storage::open_dataset(&data_path).await?;
            let provider = storage::table_provider(dataset.clone());
            let ctx = query::create_session(vec![("data", provider)])?;

            let scalar_batches = query::sql_query(&ctx, &sql).await?;
            info!(rows = count_rows(&scalar_batches), sql = %sql, "scalar query complete");

            let vector = random_query_vector();
            let vector_batches = query::vector_search(
                dataset.as_ref(),
                "embedding",
                &vector,
                k,
                Some("category = 'building'"),
            )
            .await?;
            info!(
                rows = count_rows(&vector_batches),
                k, "vector query complete"
            );
        }
        Mode::Scheduler { bind, lance_tables } => {
            cluster::start_scheduler(&bind, &lance_tables).await?;
        }
        Mode::Executor {
            scheduler,
            bind,
            data_path,
        } => {
            cluster::start_executor(&scheduler, &bind, &data_path).await?;
        }
        #[cfg(feature = "distributed")]
        Mode::DistributedQuery {
            scheduler,
            sql,
            sql_file,
            prepare_sql_files,
        } => {
            let final_sql = if let Some(path) = sql_file {
                fs::read_to_string(&path)?
            } else {
                sql
            };

            let batches = if prepare_sql_files.is_empty() {
                query::distributed_sql_query(&scheduler, &final_sql).await?
            } else {
                let mut statements = Vec::with_capacity(prepare_sql_files.len() + 1);
                for path in prepare_sql_files {
                    statements.push(fs::read_to_string(path)?);
                }
                statements.push(final_sql);
                query::distributed_sql_script(&scheduler, &statements).await?
            };
            info!(
                rows = count_rows(&batches),
                scheduler = %scheduler,
                "distributed query complete"
            );
        }
    }

    Ok(())
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();
}
