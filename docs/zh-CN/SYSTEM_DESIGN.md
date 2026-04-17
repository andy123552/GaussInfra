标题：GaussInfra 系统设计
作者：GaussInfra Team / AI Copilot
状态：Draft
创建：2026-04-16
更新：2026-04-17

# 1. 概要

GaussInfra 是围绕 Lance、DataFusion、Ballista 的源码级集成项目。

当前实现已经支持：

- 将 demo 数据写入 Lance 数据集
- 本地 SQL 查询
- 本地向量检索
- 通过 `distributed` feature 启用分布式 SQL
- 单机和分布式冒烟测试

目标是在不掩盖上游引擎边界的前提下，建立一个可持续演进的集成骨架。

# 2. 背景与动机

当前状态：

- Rust workspace 已建立
- `crates/framework` 是当前第一方集成 crate
- 上游依赖通过 `deps/` 子模块引入
- 已有单机与分布式的集成冒烟测试

动机：

- 验证 Lance、DataFusion、Ballista 三者的互操作路径
- 保持存储、查询、分布式运行时边界清晰
- 为后续 catalog、metadata governance、observability 留出演进空间

# 3. 目标与非目标

| 目标 | 非目标 |
|---|---|
| 保持模块边界清晰、可维护 | 现在就完成完整生产控制平面 |
| 同时支持单机与分布式执行 | 现在就彻底解决多租户隔离 |
| 保持与上游扩展 codec 路径兼容 | 替换上游引擎内部实现 |
| 提供可复现的测试和调试路径 | 立刻交付完整 benchmark 套件 |

# 4. 设计方案

## 4.1 高层架构

```mermaid
flowchart LR
    U["User / Script"] --> CLI["framework CLI"]
    CLI --> F["gaussinfra-framework"]

    F --> ST["storage.rs"]
    F --> Q["query.rs"]
    F --> C["cluster.rs"]
    F --> S["distributed_serde.rs"]

    ST --> L["Lance Dataset"]
    Q --> DF["DataFusion"]
    C --> B["Ballista Scheduler/Executor"]
    S --> B
```

## 4.2 关键组件

- `main.rs`：CLI 模式分发与调度
- `storage.rs`：Lance 读写边界和 table provider 转换
- `query.rs`：本地 SQL、向量检索、分布式 SQL 客户端
- `cluster.rs`：scheduler/executor 启动和物理计划 serde 组合
- `distributed_serde.rs`：逻辑层和 table-provider 层的 serde 桥接

## 4.3 核心流程

1. 用户通过 CLI 进入 `ingest`、`standalone`、`scheduler`、`executor` 或 `distributed-query`。
2. `main.rs` 将请求分发到 `storage`、`query`、`cluster`。
3. 模块分别调用 Lance、DataFusion、Ballista。
4. 执行结果以批处理或状态形式返回给 CLI。

## 4.4 配置与 Feature

- `distributed` Cargo feature 控制 Ballista 依赖和分布式路径
- 运行参数通过 CLI 指定，如 `--data-path`、`--bind`、`--scheduler`、`--sql`

# 5. 横切关注点

- 安全：当前主要面向开发和可信环境
- 性能：已有 SQL 和向量路径，但尚无 benchmark gate
- 可扩展性：已有分布式路径，但没有 autoscaling 和 HA
- 可靠性：已有 smoke tests，但故障注入不足
- 可观测性：只有基础日志，没有标准化 metrics/tracing

# 6. 风险与缓解

| 风险 | 可能性 | 影响 | 缓解 |
|---|---|---|---|
| 上游 API 漂移 | 中 | 高 | 固定版本并隔离包装层 |
| 分布式 serde 不兼容 | 中 | 高 | 保留 Lance 外表分布式冒烟测试 |
| 单 crate 集成复杂度持续增长 | 高 | 中 | 严格维护模块边界，必要时再拆分 |
| 可观测性不足影响调试效率 | 中 | 中 | 下一阶段补 metrics、日志规范和 runbook |

# 7. 当前能力快照

- 已实现：
  - Lance 数据写入
  - DataFusion 本地 SQL 查询
  - Lance 本地向量检索
  - Ballista scheduler/executor 启动
  - 分布式 SQL 提交
  - 逻辑和物理 serde 集成路径
  - 单机和分布式冒烟测试
- 尚未实现：
  - catalog service 集成
  - 生产级 observability 基线
  - 安全加固和多租户策略
  - HA 部署和运维自动化

# 8. 开放问题

- catalog 更适合先做进程内库还是独立服务
- serde 消息演进需要多强的兼容性保证
- 单机路径与分布式路径能共享多少测试资产
