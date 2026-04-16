Title:        GaussInfraMVP 系统设计文档  
Author:       GaussInfra Team / AI Copilot  
Status:       Draft  
Created:      2026-04-16  
Last Updated: 2026-04-16  
Reviewers:    Framework、Storage、Distributed Execution 负责人

# 1. 摘要（TL;DR）

GaussInfraMVP 是基于 Lance（存储）、DataFusion（本地查询）、Ballista（分布式执行）的源码级集成。  
当前版本已经具备 ingest、standalone 标量/向量查询，以及 feature-gated 的分布式 SQL 执行能力。  
本设计的目标是先建立稳定、可扩展的集成骨架，再逐步演进为面向生产的地理/向量分析基础设施。  
下一阶段重点是可靠性加固、可观测性补齐，以及 catalog/metadata 等服务化边界建设。  
如果不继续推进设计治理，后续功能扩展会显著放大调试成本和集成复杂度。

# 2. 背景与动机

当前状态：

- 已有可运行 Rust workspace，`crates/framework` 作为集成胶水层。
- 上游组件通过 `deps/` 子模块接入。
- standalone 与 distributed 两条链路已有冒烟测试。

动机：

- 验证 Lance + DataFusion + Ballista 的互操作性，并保持可控代码边界。
- 建立清晰模块职责（storage/query/distributed runtime），降低后续改动风险。
- 为下一阶段能力（catalog、元数据治理、生产运维）打基础。

# 3. 目标与非目标

| Goals（目标） | Non-Goals（非目标） |
|---|---|
| 保持模块边界清晰、可维护 | 在 MVP 阶段构建完整生产控制面 |
| 同时支持 standalone 与 distributed 执行路径 | 在 MVP 阶段一次性解决多租户安全隔离 |
| 保持与上游扩展 codec/serde 路径兼容 | 深度替换上游引擎内部实现 |
| 提供可复现的增量开发与调试路径 | 立即交付完整性能压测体系 |

# 4. 方案设计

## 4.1 高层架构

```mermaid
flowchart LR
    U["用户 / 脚本"] --> CLI["framework CLI"]
    CLI --> F["gaussinfra-framework"]

    F --> ST["storage.rs"]
    F --> Q["query.rs"]
    F --> C["cluster.rs"]
    F --> S["distributed_serde.rs"]

    ST --> L["Lance Dataset"]
    Q --> DF["DataFusion"]
    C --> B["Ballista Scheduler/Executor"]
    S --> B

    subgraph Future["下一阶段规划层"]
        CAT["Catalog Service"]
        META["Metadata/Governance"]
        OBS["Observability Stack"]
    end

    F -. 集成 .-> CAT
    F -. 集成 .-> META
    F -. 集成 .-> OBS
```

## 4.2 核心组件

- `main.rs`：命令分发与流程编排。
- `storage.rs`：Lance 数据读写边界。
- `query.rs`：本地 SQL/向量查询与分布式 SQL 客户端门面。
- `cluster.rs`：分布式进程启动与物理计划 serde 组合。
- `distributed_serde.rs`：Lance table provider 的逻辑层序列化/反序列化桥接。

## 4.3 关键工作流

```mermaid
sequenceDiagram
    participant User as 用户
    participant CLI as main.rs
    participant Framework as query/cluster/storage
    participant Engines as Lance/DataFusion/Ballista

    User->>CLI: ingest / standalone / scheduler / executor / distributed-query
    CLI->>Framework: 调用对应模块 API
    Framework->>Engines: 执行存储/查询/分布式任务
    Engines-->>Framework: 返回结果或错误
    Framework-->>CLI: 返回 batches/status
    CLI-->>User: 输出执行结果
```

## 4.4 配置与特性开关

- `distributed` Cargo feature 控制 Ballista 相关依赖和代码路径。
- 运行参数由 CLI 提供（`--data-path`、`--bind`、`--scheduler`、`--sql` 等）。

# 5. 备选方案对比

| 维度 | 方案 A（已选）：Rust 胶水层 + distributed feature gate | 方案 B：Python 编排上游引擎 | 方案 C：优先 C++ 深度集成 |
|---|---|---|---|
| 复杂度 | 中等，可控 | 初期低，后期类型与维护压力大 | 前期高 |
| 性能 | 潜力高，边界开销低 | 中等，跨边界开销明显 | 潜力高 |
| 成本 | 中等 | 初期低、长期中等 | 高 |
| 可维护性 | 较强（模块边界清晰） | 功能增长后可维护性弱 | 强但迭代速度慢 |

选择理由：

- 保持性能与类型安全。
- 与后续系统级基础设施演进方向一致。
- 可以在不换语言栈的前提下持续增量加固。

# 6. 横切关注点

- 安全：
  - 当前无完整 auth/authz，默认开发/可信环境模型。
- 性能：
  - 已打通 SQL + 向量路径，尚未形成生产级性能门禁。
- 可扩展性：
  - 分布式链路已具备，但暂无自动扩缩容与调度器 HA。
- 可靠性：
  - 已有冒烟测试，尚未覆盖系统化故障注入。
- 可观测性：
  - 目前以基础日志为主，缺少统一 metrics/traces 面板。
- 向后兼容性：
  - 尽量保持 CLI 和 serde 接口稳定。
- 成本：
  - 本地开发成本低，生产成本模型待补齐。

# 7. 实施计划

| 阶段 | 里程碑 | 内容 | 预估工作量 |
|---|---|---|---|
| Phase 1 | MVP 稳定化 | 完成文档体系、补齐冒烟测试、收敛边界 | 1-2 周 |
| Phase 2 | 可靠性与运维 | 指标/链路/日志规范、错误分层、runbook | 2-4 周 |
| Phase 3 | Catalog 集成 | 建立 catalog 服务边界与元数据 API | 3-6 周 |
| Phase 4 | 生产化路径 | 安全、多租户、部署模型 | 6 周以上 |

测试策略：

- 模块级单测（可覆盖处尽量补齐）。
- standalone/distributed 冒烟测试持续回归。
- serde 兼容性回归测试。

发布与回滚：

- 通过 feature gate 与命令路径逐步放量。
- 出现风险时优先回滚新增命令分支与 codec/serde 接线。

# 8. 风险与缓解

| 风险 | 可能性 | 影响 | 缓解策略 |
|---|---|---|---|
| 上游依赖 API 漂移 | 中 | 高 | 版本钉住 + 封装层隔离 |
| 扩展后 serde 不兼容 | 中 | 高 | 保留 Lance 外表链路回归测试 |
| 单 crate 集成复杂度持续上升 | 高 | 中 | 强化模块边界并逐步服务化拆分 |
| 可观测性不足导致故障定位慢 | 中 | 中 | 下一阶段补齐 metrics/log/tracing 规范 |

# 9. 当前能力快照

- 已实现：
  - Lance 数据写入与读取。
  - 基于 DataFusion 的 standalone SQL 查询。
  - 基于 Lance scanner 的 standalone 向量检索。
  - Ballista scheduler/executor 启动（feature-gated）。
  - 远程 distributed SQL 提交与结果获取。
  - 逻辑层与物理层扩展 serde 接线。
  - standalone/distributed 冒烟测试。
- 未实现：
  - catalog service 集成。
  - 生产级可观测性基线。
  - 安全加固与多租户策略。
  - 高可用部署与运维自动化。

# 10. 优先级 TODO（Backlog）

P0：

- 明确 catalog 接口与职责边界。
- 补齐 scheduler/executor/query 的 metrics/tracing 框架。
- 扩展 distributed 异常路径测试。

P1：

- 增加 schema 演进与元数据治理接入点。
- 建立面向工作负载的 benchmark 套件。
- 在 CLI 之外补充配置文件机制。

P2：

- 多节点 staging 部署模板。
- 对上游变更做自动兼容性检查。

# 11. 开放问题

- catalog 优先做进程内库还是独立服务？
- 生产阶段优先保障的 SLO（查询延迟/任务完成时间）指标如何定义？
- serde 消息演进要做到什么级别的兼容承诺？
