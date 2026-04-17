# GaussInfra 文档

这里是 GaussInfra 的中文文档根目录。

当前文档按语言优先组织。进入 `docs/zh-CN/` 后，可以直接找到中文入口、系统设计、开发者指南和快速开始，而不需要在同一层目录里通过文件后缀区分语言。

## 文档列表

| 页面 | 作用 |
|---|---|
| [`README.md`](README.md) | 中文导航入口和阅读顺序 |
| [`SYSTEM_DESIGN.md`](SYSTEM_DESIGN.md) | 系统目标、架构设计、模块边界、后续演进 |
| [`DEVELOPER_GUIDE.md`](DEVELOPER_GUIDE.md) | 代码结构、调用路径、扩展点、提交流程 |
| [`QUICK_START.md`](QUICK_START.md) | 环境准备、运行命令、测试方式、常见问题 |

## 推荐阅读顺序

1. 先看 [`SYSTEM_DESIGN.md`](SYSTEM_DESIGN.md) 建立架构上下文。
2. 修改代码前看 [`DEVELOPER_GUIDE.md`](DEVELOPER_GUIDE.md)。
3. 需要运行项目时看 [`QUICK_START.md`](QUICK_START.md)。

## 当前实现概览

- 工作区根目录：`/home/zjh/Projects/GaussInfra`
- 主 crate：`crates/framework`
- 单机路径：Lance + DataFusion
- 分布式路径：Ballista，受 Cargo feature `distributed` 控制
- 集成测试：`crates/framework/tests/integration_test.rs`

## 语言导航

- 中文入口：[`README.md`](README.md)
- English root: [`../en/README.md`](../en/README.md)
