# QUICKSTART (EN)

This document focuses on setup, runnable commands, testing, and quick troubleshooting.

## 1. Prerequisites

- OS: Linux/WSL2 recommended
- Rust toolchain with Cargo (`rustup`, `cargo`)
- Repository cloned at `/home/zjh/Projects/GaussInfraMVP`
- Submodules initialized (`deps/lance`, `deps/ballista`)

## 2. Build and Check

```bash
cd /home/zjh/Projects/GaussInfraMVP
cargo fmt
cargo check -p gaussinfra-framework
cargo check -p gaussinfra-framework --features distributed
```

## 3. Standalone Flow

### 3.1 Ingest demo data

```bash
cargo run -p gaussinfra-framework -- ingest --data-path ./data --num-rows 10000
```

### 3.2 Run standalone query

```bash
cargo run -p gaussinfra-framework -- standalone --data-path ./data
```

Optional SQL override:

```bash
cargo run -p gaussinfra-framework -- standalone --data-path ./data --sql "SELECT COUNT(*) FROM data"
```

## 4. Distributed Flow

Open multiple terminals.

### Terminal 1: scheduler

```bash
cd /home/zjh/Projects/GaussInfraMVP
cargo run -p gaussinfra-framework --features distributed -- scheduler --bind 0.0.0.0:50050
```

### Terminal 2: executor 1

```bash
cd /home/zjh/Projects/GaussInfraMVP
cargo run -p gaussinfra-framework --features distributed -- executor --scheduler 127.0.0.1:50050 --bind 127.0.0.1:50051 --data-path ./data/executor1
```

### Terminal 3: executor 2 (optional)

```bash
cd /home/zjh/Projects/GaussInfraMVP
cargo run -p gaussinfra-framework --features distributed -- executor --scheduler 127.0.0.1:50050 --bind 127.0.0.1:50053 --data-path ./data/executor2
```

### Terminal 4: distributed query

```bash
cd /home/zjh/Projects/GaussInfraMVP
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
cd /home/zjh/Projects/GaussInfraMVP
cargo test -p gaussinfra-framework
cargo test -p gaussinfra-framework --features distributed
```

If you only need local smoke:

```bash
cargo test -p gaussinfra-framework smoke_ingest_and_query
```

## 7. Directory Behavior

- `target/`: Cargo build artifacts and cache; can be deleted and regenerated.
- `data/`: user runtime dataset/work dirs; not auto-cleaned.
- Integration tests: create temp dirs and auto-clean them.

## 8. Common Issues

- Distributed command says feature missing:
  - Re-run with `--features distributed`.
- Port bind error:
  - Change `--bind` values to unused ports.
- Lance table open failed:
  - Confirm path exists and is reachable in current environment (WSL path vs Windows path).
