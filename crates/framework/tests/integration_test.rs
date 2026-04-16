#[cfg(feature = "distributed")]
use arrow_array::{Int64Array, UInt64Array};
#[cfg(feature = "distributed")]
use gaussinfra_framework::cluster;
use gaussinfra_framework::{build_test_batches, count_rows, query, random_query_vector, storage};
#[cfg(feature = "distributed")]
use std::fs;
#[cfg(feature = "distributed")]
use std::time::{Duration, Instant};
#[cfg(feature = "distributed")]
use tokio::net::TcpStream;

#[tokio::test]
async fn smoke_ingest_and_query() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("demo.lance");
    let path = path.to_string_lossy().to_string();

    let batches = build_test_batches(512, 128)?;
    storage::write_batches(&path, batches).await?;

    let dataset = storage::open_dataset(&path).await?;
    let provider = storage::table_provider(dataset.clone());
    let ctx = query::create_session(vec![("data", provider)])?;

    let scalar = query::sql_query(
        &ctx,
        "SELECT * FROM data WHERE category = 'building' LIMIT 10",
    )
    .await?;
    assert!(count_rows(&scalar) <= 10);

    let query_vector = random_query_vector();
    let vector =
        query::vector_search(dataset.as_ref(), "embedding", &query_vector, 5, None).await?;
    assert!(count_rows(&vector) > 0);

    Ok(())
}

#[cfg(feature = "distributed")]
async fn wait_for_port(addr: &str, timeout: Duration) -> anyhow::Result<()> {
    let deadline = Instant::now() + timeout;
    loop {
        match TcpStream::connect(addr).await {
            Ok(stream) => {
                drop(stream);
                return Ok(());
            }
            Err(err) => {
                if Instant::now() >= deadline {
                    return Err(anyhow::anyhow!(
                        "timed out waiting for {addr} to accept TCP connections: {err}"
                    ));
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        }
    }
}

#[cfg(feature = "distributed")]
#[tokio::test]
async fn smoke_distributed_query() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let csv_path = dir.path().join("demo.csv");
    fs::write(
        &csv_path,
        "id,category,value\n1,building,10\n2,road,20\n3,building,30\n",
    )?;
    let csv_path = csv_path.to_string_lossy().replace('\'', "''");

    let data_path = dir.path().join("executor-data");
    let data_path = data_path.to_string_lossy().to_string();

    let scheduler = "127.0.0.1:50150";
    let executor = "127.0.0.1:50151";

    let scheduler_addr = scheduler.to_string();
    let scheduler_tables: Vec<String> = Vec::new();
    let scheduler_task =
        tokio::spawn(
            async move { cluster::start_scheduler(&scheduler_addr, &scheduler_tables).await },
        );
    wait_for_port(scheduler, Duration::from_secs(15)).await?;

    let scheduler_for_executor = scheduler.to_string();
    let executor_bind = executor.to_string();
    let executor_data_path = data_path.clone();
    let executor_task = tokio::spawn(async move {
        cluster::start_executor(&scheduler_for_executor, &executor_bind, &executor_data_path).await
    });
    wait_for_port(executor, Duration::from_secs(15)).await?;

    let create_sql = format!(
        "CREATE EXTERNAL TABLE demo (id INT, category VARCHAR, value INT) STORED AS CSV LOCATION '{csv_path}' OPTIONS ('has_header' 'true')"
    );

    let result = async {
        let batches = query::distributed_sql_script(
            scheduler,
            &[
                create_sql.as_str(),
                "SELECT COUNT(*) AS cnt FROM demo WHERE category = 'building'",
            ],
        )
        .await?;
        assert_eq!(count_rows(&batches), 1);
        Ok::<_, anyhow::Error>(())
    }
    .await;

    executor_task.abort();
    scheduler_task.abort();
    let _ = executor_task.await;
    let _ = scheduler_task.await;

    result
}

#[cfg(feature = "distributed")]
#[tokio::test]
async fn smoke_distributed_lance_table_query() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let lance_path = dir.path().join("demo.lance");
    let lance_path = lance_path.to_string_lossy().to_string();

    let batches = build_test_batches(512, 128)?;
    storage::write_batches(&lance_path, batches).await?;

    let data_path = dir.path().join("executor-data");
    let data_path = data_path.to_string_lossy().to_string();

    let scheduler = "127.0.0.1:50160";
    let executor = "127.0.0.1:50161";

    let scheduler_addr = scheduler.to_string();
    let scheduler_tables: Vec<String> = Vec::new();
    let scheduler_task =
        tokio::spawn(
            async move { cluster::start_scheduler(&scheduler_addr, &scheduler_tables).await },
        );
    wait_for_port(scheduler, Duration::from_secs(15)).await?;

    let scheduler_for_executor = scheduler.to_string();
    let executor_bind = executor.to_string();
    let executor_data_path = data_path.clone();
    let executor_task = tokio::spawn(async move {
        cluster::start_executor(&scheduler_for_executor, &executor_bind, &executor_data_path).await
    });
    wait_for_port(executor, Duration::from_secs(15)).await?;

    let lance_path = lance_path.replace('\'', "''");
    let create_sql = format!("CREATE EXTERNAL TABLE demo STORED AS LANCE LOCATION '{lance_path}'");

    let result = async {
        let batches = query::distributed_sql_script(
            scheduler,
            &[
                create_sql.as_str(),
                "SELECT COUNT(*) AS cnt FROM demo WHERE category = 'building'",
            ],
        )
        .await?;
        assert_eq!(count_rows(&batches), 1);
        let count = batches[0]
            .column(0)
            .as_any()
            .downcast_ref::<UInt64Array>()
            .map(|arr| arr.value(0))
            .or_else(|| {
                batches[0]
                    .column(0)
                    .as_any()
                    .downcast_ref::<Int64Array>()
                    .map(|arr| arr.value(0) as u64)
            })
            .unwrap_or_default();
        assert!(count > 0);
        Ok::<_, anyhow::Error>(())
    }
    .await;

    executor_task.abort();
    scheduler_task.abort();
    let _ = executor_task.await;
    let _ = scheduler_task.await;

    result
}
