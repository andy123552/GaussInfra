# GaussInfra MVP

Source-level integration MVP based on Lance + DataFusion + Ballista.

## Layout

- `deps/` submodules for upstream components
- `crates/framework/` glue-layer crate for ingest and query paths
- `tests/` and `crates/framework/tests/` integration smoke tests

## Current status

- Step 1-2 completed: workspace + submodules + version pinning
- Step 4-6 baseline completed: ingest + standalone scalar/vector query code path
- Distributed mode available behind `distributed` feature:
  - scheduler startup
  - configurable executor startup (`--bind`)
  - remote SQL submission (`distributed-query`)

## Commands (inside WSL)

```bash
cd /home/zjh/Projects/GaussInfraMVP
cargo run -p gaussinfra-framework -- ingest --data-path ./data --num-rows 10000
cargo run -p gaussinfra-framework -- standalone --data-path ./data

# distributed mode (feature gated)
# terminal 1
cargo run -p gaussinfra-framework --features distributed -- scheduler --bind 0.0.0.0:50050
# terminal 2
cargo run -p gaussinfra-framework --features distributed -- executor --scheduler 127.0.0.1:50050 --bind 127.0.0.1:50051 --data-path ./data/executor1
# terminal 3 (optional second executor on same host)
cargo run -p gaussinfra-framework --features distributed -- executor --scheduler 127.0.0.1:50050 --bind 127.0.0.1:50053 --data-path ./data/executor2
# terminal 4
cargo run -p gaussinfra-framework --features distributed -- distributed-query --scheduler 127.0.0.1:50050 --sql "SELECT 1 AS ok"

# real-table example (run in WSL to avoid shell quoting issues)
cat > /tmp/create_demo.sql <<'SQL'
CREATE EXTERNAL TABLE demo (id INT, category VARCHAR, value INT)
STORED AS CSV
LOCATION '/tmp/gi_demo.csv'
OPTIONS ('has_header' 'true')
SQL
cat > /tmp/query_demo.sql <<'SQL'
SELECT COUNT(*) AS cnt FROM demo WHERE category = 'building'
SQL
cargo run -p gaussinfra-framework --features distributed -- distributed-query \
  --scheduler 127.0.0.1:50050 \
  --prepare-sql-file /tmp/create_demo.sql \
  --sql-file /tmp/query_demo.sql

# query Lance dataset in distributed mode
cat > /tmp/create_lance.sql <<'SQL'
CREATE EXTERNAL TABLE lance_demo STORED AS LANCE LOCATION '/tmp/demo.lance'
SQL
cat > /tmp/query_lance.sql <<'SQL'
SELECT COUNT(*) AS cnt FROM lance_demo WHERE category = 'building'
SQL
cargo run -p gaussinfra-framework --features distributed -- distributed-query \
  --scheduler 127.0.0.1:50050 \
  --prepare-sql-file /tmp/create_lance.sql \
  --sql-file /tmp/query_lance.sql
```
