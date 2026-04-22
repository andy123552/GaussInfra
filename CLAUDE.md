# GaussInfra 项目文档

## 项目概述

GaussInfra 是一个分布式分析集成项目，使用 Lance 做存储，DataFusion 做查询，Ballista 做分布式调度。

## 环境要求

- Linux/WSL2 或 macOS
- Rust 1.91+
- protoc (Protocol Buffers 编译器)

## 快速开始

### 1. 环境准备

确保 protoc 已安装：
```bash
# 如果没有安装，运行:
curl -LO https://github.com/protocolbuffers/protobuf/releases/download/v25.1/protoc-25.1-linux-x86_64.zip
python3 -c "import zipfile; zipfile.ZipFile('protoc-25.1-linux-x86_64.zip').extractall('~/.local')"
```

### 2. 编译项目

```bash
# 设置环境变量
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
export PROTOC="$HOME/.local/bin/protoc"

# 编译
cargo build -p gaussinfra-framework
```

### 3. 运行测试

```bash
# 使用测试脚本 (推荐)
bash scripts/test_gaussinfra.sh [选项]

# 选项:
#   build  - 仅编译
#   test   - 运行所有测试
#   smoke  - 运行冒烟测试
#   clean  - 清理构建
#   help   - 显示帮助

# 或直接使用 cargo:
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
export PROTOC="$HOME/.local/bin/protoc"

cargo test -p gaussinfra-framework
cargo test -p gaussinfra-framework smoke_ingest_and_query  # 快速测试
```

## 测试说明

### 测试文件位置
- `crates/framework/tests/integration_test.rs` - 集成测试

### 主要测试

1. **smoke_ingest_and_query** - 冒烟测试
   - 创建测试数据
   - 写入 Lance 数据集
   - 执行 SQL 查询
   - 执行向量搜索
   - 验证结果

## 依赖说明

本项目使用以下关键依赖版本：
- `lance = "0.21"` - Lance 存储
- `datafusion = "42"` - DataFusion 查询引擎
- `arrow = "53"` - Arrow 数据格式
- `lance-datafusion = "0.21"` - Lance-DataFusion 集成

**注意**: `Dataset` 类型已经实现了 `TableProvider` trait，可以直接作为 DataFusion 表使用。

## 常见问题

### 编译错误：找不到 protoc
```bash
# 安装 protoc
curl -LO https://github.com/protocolbuffers/protobuf/releases/download/v25.1/protoc-25.1-linux-x86_64.zip
python3 -c "import zipfile; zipfile.ZipFile('protoc-25.1-linux-x86_64.zip').extractall('~/.local')"
export PATH="$HOME/.local/bin:$PATH"
```

### Arrow 版本冲突
如果遇到 arrow 版本冲突问题，确保使用 datafusion 42（与 arrow 53 兼容）。

### LanceTableProvider 私有构造函数
`lance 0.21` 的 `LanceTableProvider::new` 是私有的。请使用 `Dataset` 直接作为 `TableProvider`，因为 `Dataset` 已经实现了 `TableProvider` trait。

## 下次修改代码后

修改代码后，运行以下命令验证：

```bash
# 1. 编译检查
bash scripts/test_gaussinfra.sh build

# 2. 运行冒烟测试
bash scripts/test_gaussinfra.sh smoke

# 3. 运行完整测试（如果冒烟测试通过）
bash scripts/test_gaussinfra.sh test
```
