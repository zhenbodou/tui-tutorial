# 前言

## 这本书是写给谁的？

这本书面向**完全没有 TUI（Terminal User Interface，终端用户界面）开发经验**的 Rust 开发者。如果你符合下面任何一种情况，本书都将适合你：

- 你写过一些 Rust 程序，但终端里只用过 `println!`，从未做过"会动的终端界面"。
- 你在 GitHub 上看到过 [bottom](https://github.com/ClementTsang/bottom)、[gitui](https://github.com/extrawurst/gitui)、[helix](https://github.com/helix-editor/helix) 这种酷炫的终端应用，想知道它们是怎么做出来的。
- 你是 GUI 或 Web 开发者，希望了解 TUI 的状态管理与渲染模型，扩展自己的工具箱。

阅读本书前，建议你已经掌握 Rust 的基础语法（所有权、生命周期、`Result`、`Iterator`、trait），并且能独立使用 `cargo` 创建和运行项目。如果你正在学习 Rust，我推荐先读完《Rust 程序设计语言》（the Rust Book）的前 11 章，再回到这里。

## 这本书会讲什么？

我们将以社区目前最活跃的 TUI 库——**Ratatui**（前身是 tui-rs）——为主线，配合 **Crossterm**（终端后端）、**Tokio**（异步运行时）、**color-eyre**（错误处理）、**tracing**（结构化日志）等业界常用 crate，由浅入深地介绍：

1. **基础篇**：先弄清楚"终端到底是什么"——TTY、ANSI 转义序列、原始模式（raw mode）、备用屏幕缓冲区（alternate screen），这些是所有 TUI 框架的基石。
2. **核心概念**：Ratatui 的不可变 / 立即模式（immediate-mode）渲染范式、Widget、Layout、Style、事件循环。
3. **进阶篇**：状态管理（受 Elm Architecture 启发的 MVU 模式）、异步与 TUI 的协作、自定义 Widget、单元测试与快照测试、性能调优。
4. **实战篇**：完整地、从零到部署地实现两个项目——**仿 htop 的任务管理器**，以及一个**Claude TUI 聊天客户端**（调用 Anthropic API）。
5. **附录**：常用 crate 速查、调试技巧、社区资源。

每一章都会附带**可运行的最小示例**，章末给出**练习题**和**进一步阅读**。所有代码均在 Rust 1.75+ 上验证。

## 关于版本

本书写作时，主要 crate 的版本是：

| Crate         | 版本    | 角色                       |
| ------------- | ------- | -------------------------- |
| `ratatui`     | 0.29.x  | 核心 TUI 渲染库            |
| `crossterm`   | 0.28.x  | 跨平台终端后端             |
| `tokio`       | 1.40+   | 异步运行时                 |
| `color-eyre`  | 0.6.x   | 友好的错误报告             |
| `tracing`     | 0.1.x   | 日志与诊断                 |
| `serde`       | 1.x     | 序列化                     |

Ratatui 的 API 在 0.x 阶段会偶尔有破坏性变更，遇到不一致时请优先以 [Ratatui 官方文档](https://ratatui.rs/)和 `Cargo.lock` 中的实际版本为准。

## 怎么读？

- 如果你是**新手**：按顺序从第 1 章读到第 14 章，然后挑一个实战项目跟做。
- 如果你**已经写过 TUI**：直接跳到核心概念（第 5–9 章）熟悉 Ratatui 的特殊之处，然后看进阶篇。
- 如果你**只想做项目**：把第 4 章的 hello world 跑起来，然后直接进入第 15 / 16 章，遇到不懂的概念再回查前面章节。

每一章的代码都可以独立 `cargo run`。建议你跟着敲一遍，而不是只读——TUI 程序的体感一定要亲自跑起来才能体会。

## 致谢与反馈

本书内容基于 Ratatui 官方文档、社区教程，以及作者构建多个 TUI 工具的实际经验。如有错误或建议，欢迎在 GitHub 反馈。

那么，我们开始吧。
