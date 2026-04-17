# 快速开始

这份文档聚焦环境准备、运行命令、测试方式和常见排障。

## 1. 前置条件

- 推荐在 Linux 或 WSL2 中运行
- 已安装 Rust toolchain 和 Cargo
- 仓库位于 `/home/zjh/Projects/GaussInfra`
- `deps/` 下的子模块已初始化

## 2. 构建与检查

```bash
cd /home/zjh/Projects/GaussInfra
cargo fmt
cargo check -p gaussinfra-framework
cargo check -p gaussinfra-framework --features distributed
```

## 3. 单机流程

### 3.1 写入 demo 数据

```bash
cargo run -p gaussinfra-framework -- ingest --data-path ./data --num-rows 10000
```

### 3.2 执行单机查询

```bash
cargo run -p gaussinfra-framework -- standalone --data-path ./data
```

如需指定 SQL：

```bash
cargo run -p gaussinfra-framework -- standalone --data-path ./data --sql "SELECT COUNT(*) FROM data"
```

## 4. 分布式流程

需要打开多个终端。

### 终端 1：启动 scheduler

```bash
cd /home/zjh/Projects/GaussInfra
cargo run -p gaussinfra-framework --features distributed -- scheduler --bind 0.0.0.0:50050
```

### 终端 2：启动 executor 1

```bash
cd /home/zjh/Projects/GaussInfra
cargo run -p gaussinfra-framework --features distributed -- executor --scheduler 127.0.0.1:50050 --bind 127.0.0.1:50051 --data-path ./data/executor1
```

### 终端 3：启动 executor 2

```bash
cd /home/zjh/Projects/GaussInfra
cargo run -p gaussinfra-framework --features distributed -- executor --scheduler 127.0.0.1:50050 --bind 127.0.0.1:50053 --data-path ./data/executor2
```

### 终端 4：提交分布式查询

```bash
cd /home/zjh/Projects/GaussInfra
cargo run -p gaussinfra-framework --features distributed -- distributed-query --scheduler 127.0.0.1:50050 --sql "SELECT 1 AS ok"
```

## 5. 提交真实 SQL 脚本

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

## 6. 测试

```bash
cd /home/zjh/Projects/GaussInfra
cargo test -p gaussinfra-framework
cargo test -p gaussinfra-framework --features distributed
```

只跑本地冒烟测试时：

```bash
cargo test -p gaussinfra-framework smoke_ingest_and_query
```

## 7. 目录行为

- `target/`：Cargo 构建产物和缓存
- `data/`：用户运行时数据目录和 executor 工作目录
- 集成测试：使用临时目录，结束后自动清理

## 8. 常见问题

- 分布式命令提示 feature 缺失：
  - 重新加上 `--features distributed`
- 端口绑定失败：
  - 更换 `--bind` 使用的端口
- Lance 数据集打开失败：
  - 确认路径在当前环境中真实存在
- Windows 和 WSL 路径混用：
  - 这个仓库优先在 WSL 内执行命令
