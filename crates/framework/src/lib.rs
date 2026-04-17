pub mod cluster;
#[cfg(feature = "distributed")]
pub(crate) mod distributed_runtime;
#[cfg(feature = "distributed")]
pub(crate) mod distributed_serde;
pub mod query;
pub mod storage;

use anyhow::Result;
use arrow_array::{
    ArrayRef, FixedSizeListArray, Float32Array, Float64Array, Int64Array, RecordBatch, StringArray,
};
use arrow_schema::{DataType, Field, Schema};
use rand::Rng;
use std::sync::Arc;

const EMBEDDING_DIM: usize = 128;
const CATEGORIES: [&str; 4] = ["building", "road", "park", "water"];

pub fn demo_schema() -> Arc<Schema> {
    Arc::new(Schema::new(vec![
        Field::new("id", DataType::Int64, false),
        Field::new("name", DataType::Utf8, false),
        Field::new("category", DataType::Utf8, false),
        Field::new("latitude", DataType::Float64, false),
        Field::new("longitude", DataType::Float64, false),
        Field::new(
            "embedding",
            DataType::FixedSizeList(
                Arc::new(Field::new("item", DataType::Float32, true)),
                EMBEDDING_DIM as i32,
            ),
            false,
        ),
    ]))
}

pub fn build_test_batches(num_rows: usize, batch_size: usize) -> Result<Vec<RecordBatch>> {
    let schema = demo_schema();
    let mut rng = rand::thread_rng();
    let mut all_batches = Vec::new();
    let mut start = 0usize;

    while start < num_rows {
        let rows = (num_rows - start).min(batch_size);

        let mut ids = Vec::with_capacity(rows);
        let mut names = Vec::with_capacity(rows);
        let mut categories = Vec::with_capacity(rows);
        let mut latitudes = Vec::with_capacity(rows);
        let mut longitudes = Vec::with_capacity(rows);
        let mut embeddings = Vec::with_capacity(rows * EMBEDDING_DIM);

        for i in 0..rows {
            let id = (start + i) as i64;
            ids.push(id);
            names.push(format!("poi_{id}"));
            categories.push(CATEGORIES[rng.gen_range(0..CATEGORIES.len())].to_string());
            latitudes.push(rng.gen_range(-80.0..80.0));
            longitudes.push(rng.gen_range(-170.0..170.0));

            for _ in 0..EMBEDDING_DIM {
                embeddings.push(rng.gen_range(-1.0f32..1.0f32));
            }
        }

        let embedding_values: ArrayRef = Arc::new(Float32Array::from(embeddings));
        let embedding_array = FixedSizeListArray::try_new(
            Arc::new(Field::new("item", DataType::Float32, true)),
            EMBEDDING_DIM as i32,
            embedding_values,
            None,
        )?;

        let batch = RecordBatch::try_new(
            schema.clone(),
            vec![
                Arc::new(Int64Array::from(ids)) as ArrayRef,
                Arc::new(StringArray::from(names)) as ArrayRef,
                Arc::new(StringArray::from(categories)) as ArrayRef,
                Arc::new(Float64Array::from(latitudes)) as ArrayRef,
                Arc::new(Float64Array::from(longitudes)) as ArrayRef,
                Arc::new(embedding_array) as ArrayRef,
            ],
        )?;

        all_batches.push(batch);
        start += rows;
    }

    Ok(all_batches)
}

pub fn count_rows(batches: &[RecordBatch]) -> usize {
    batches.iter().map(RecordBatch::num_rows).sum()
}

pub fn random_query_vector() -> Vec<f32> {
    let mut rng = rand::thread_rng();
    (0..EMBEDDING_DIM)
        .map(|_| rng.gen_range(-1.0f32..1.0f32))
        .collect()
}
