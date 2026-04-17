# Quick Start

This guide focuses on setup, runnable commands, testing, and quick troubleshooting.

## 1. Prerequisites

- Linux or WSL2 recommended
- Rust toolchain with Cargo
- repository cloned at `/home/zjh/Projects/GaussInfra`
- submodules initialized under `deps/`

## 2. Build and Check

```bash
cd /home/zjh/Projects/GaussInfra
cargo fmt
cargo check -p gaussinfra-framework
cargo check -p gaussinfra-framework --features distributed
```

## 3. Standalone Flow

### 3.1 Ingest Demo Data

```bash
cargo run -p gaussinfra-framework -- ingest --data-path ./data --num-rows 10000
```

### 3.2 Run Standalone Query

```bash
cargo run -p gaussinfra-framework -- standalone --data-path ./data
```

Optional SQL override:

```bash
cargo run -p gaussinfra-framework -- standalone --data-path ./data --sql "SELECT COUNT(*) FROM data"
```

## 4. Distributed Flow

Open multiple terminals.

### Terminal 1: Scheduler

```bash
cd /home/zjh/Projects/GaussInfra
cargo run -p gaussinfra-framework --features distributed -- scheduler --bind 0.0.0.0:50050
```

### Terminal 2: Executor 1

```bash
cd /home/zjh/Projects/GaussInfra
cargo run -p gaussinfra-framework --features distributed -- executor --scheduler 127.0.0.1:50050 --bind 127.0.0.1:50051 --data-path ./data/executor1
```

### Terminal 3: Executor 2

```bash
cd /home/zjh/Projects/GaussInfra
cargo run -p gaussinfra-framework --features distributed -- executor --scheduler 127.0.0.1:50050 --bind 127.0.0.1:50053 --data-path ./data/executor2
```

### Terminal 4: Distributed Query

```bash
cd /home/zjh/Projects/GaussInfra
cargo run -p gaussinfra-framework --features distributed -- distributed-query --scheduler 127.0.0.1:50050 --sql "SELECT 1 AS ok"
```

## 5. Real SQL Script Submission

```bash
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
```

## 6. Tests

```bash
cd /home/zjh/Projects/GaussInfra
cargo test -p gaussinfra-framework
cargo test -p gaussinfra-framework --features distributed
```

If you only need local smoke:

```bash
cargo test -p gaussinfra-framework smoke_ingest_and_query
```

## 7. Directory Behavior

- `target/`: Cargo build artifacts and cache
- `data/`: user runtime dataset and executor work directories
- integration tests: create temp dirs and auto-clean them

## 8. Common Issues

- distributed command says feature missing:
  - rebuild with `--features distributed`
- port bind error:
  - change `--bind` values to unused ports
- Lance dataset open failed:
  - confirm the path exists in the current environment
- path mismatch between Windows and WSL:
  - prefer running the commands inside WSL for this repository
