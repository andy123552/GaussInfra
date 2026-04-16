# QUICKSTART（中文）

本文档聚焦环境准备、可运行命令、测试和快速排障。

## 1. 前置条件

- 系统：推荐 Linux / WSL2
- 已安装 Rust 工具链（`rustup`、`cargo`）
- 仓库路径：`/home/zjh/Projects/GaussInfraMVP`
- 已初始化子模块（`deps/lance`、`deps/ballista`）

## 2. 构建与检查

```bash
cd /home/zjh/Projects/GaussInfraMVP
cargo fmt
cargo check -p gaussinfra-framework
cargo check -p gaussinfra-framework --features distributed
```

## 3. Standalone 流程

### 3.1 生成并写入 demo 数据

```bash
cargo run -p gaussinfra-framework -- ingest --data-path ./data --num-rows 10000
```

### 3.2 执行 standalone 查询

```bash
cargo run -p gaussinfra-framework -- standalone --data-path ./data
```

可选 SQL 覆盖：

```bash
cargo run -p gaussinfra-framework -- standalone --data-path ./data --sql "SELECT COUNT(*) FROM data"
```

## 4. Distributed 流程

请打开多个终端。

### 终端 1：启动 scheduler

```bash
cd /home/zjh/Projects/GaussInfraMVP
cargo run -p gaussinfra-framework --features distributed -- scheduler --bind 0.0.0.0:50050
```

### 终端 2：启动 executor 1

```bash
cd /home/zjh/Projects/GaussInfraMVP
cargo run -p gaussinfra-framework --features distributed -- executor --scheduler 127.0.0.1:50050 --bind 127.0.0.1:50051 --data-path ./data/executor1
```

### 终端 3：启动 executor 2（可选）

```bash
cd /home/zjh/Projects/GaussInfraMVP
cargo run -p gaussinfra-framework --features distributed -- executor --scheduler 127.0.0.1:50050 --bind 127.0.0.1:50053 --data-path ./data/executor2
```

### 终端 4：提交分布式查询

```bash
cd /home/zjh/Projects/GaussInfraMVP
cargo run -p gaussinfra-framework --features distributed -- distributed-query --scheduler 127.0.0.1:50050 --sql "SELECT 1 AS ok"
```

## 5. 使用 SQL 文件提交脚本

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

## 6. 测试命令

```bash
cd /home/zjh/Projects/GaussInfraMVP
cargo test -p gaussinfra-framework
cargo test -p gaussinfra-framework --features distributed
```

只跑本地冒烟：

```bash
cargo test -p gaussinfra-framework smoke_ingest_and_query
```

## 7. 目录行为说明

- `target/`：Cargo 构建产物和缓存，可删除，会自动重建。
- `data/`：用户运行时数据目录，不会自动清理。
- 集成测试：使用临时目录，测试结束后自动清理。

## 8. 常见问题

- 报错提示缺少 distributed 功能：
  - 命令加上 `--features distributed`。
- 端口占用：
  - 调整 `--bind` 到未使用端口。
- Lance 表打开失败：
  - 核对路径是否存在，且当前环境可访问（WSL 路径和 Windows 路径不要混用）。
