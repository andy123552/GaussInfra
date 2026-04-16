use anyhow::{Context, Result};
use arrow_array::{RecordBatch, RecordBatchIterator};
use datafusion::datasource::TableProvider;
use lance::{datafusion::LanceTableProvider, dataset::WriteParams, Dataset};
use std::sync::Arc;

pub async fn open_dataset(path: &str) -> Result<Arc<Dataset>> {
    let dataset = Dataset::open(path)
        .await
        .with_context(|| format!("failed to open lance dataset at '{path}'"))?;
    Ok(Arc::new(dataset))
}

pub async fn write_batches(path: &str, batches: Vec<RecordBatch>) -> Result<Arc<Dataset>> {
    if batches.is_empty() {
        anyhow::bail!("no record batches to write");
    }

    let schema = batches[0].schema();
    let reader = RecordBatchIterator::new(batches.into_iter().map(Ok), schema);
    let dataset = Dataset::write(reader, path, Some(WriteParams::default()))
        .await
        .with_context(|| format!("failed to write lance dataset at '{path}'"))?;
    Ok(Arc::new(dataset))
}

pub fn table_provider(dataset: Arc<Dataset>) -> Arc<dyn TableProvider> {
    Arc::new(LanceTableProvider::new(dataset, false, false))
}
