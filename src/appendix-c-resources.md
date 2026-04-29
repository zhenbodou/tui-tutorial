# 附录 C 学习资源与社区

## C.1 官方文档

- **Ratatui 主站** ([ratatui.rs](https://ratatui.rs/))：教程、API、示例、模板都在这里。
- **Ratatui API 文档** (docs.rs/ratatui)：读 trait 与 widget 实现细节最权威的地方。
- **Crossterm GitHub** (github.com/crossterm-rs/crossterm)：事件系统、转义序列封装的源头。
- **tokio.rs / docs.rs/tokio**：异步运行时的官方教程与 API。

## C.2 推荐"读代码学 TUI"

把这些项目的源码 clone 下来，挑感兴趣的页面去翻。它们都是用 Ratatui 做的真实项目：

| 项目                 | 简介                                |
| -------------------- | ----------------------------------- |
| `gitui`              | Git TUI，复杂面板与对话框很多        |
| `bottom`（btm）      | 跨平台系统监视器，类比 htop          |
| `yazi`               | 文件管理器，支持图像预览             |
| `helix`              | 现代编辑器（不是 ratatui 但内部哲学相似） |
| `atuin`              | shell 历史搜索 TUI                   |
| `oha`                | HTTP 压测 TUI                        |
| `xplr`               | 极简文件管理器                       |
| `television`         | TUI fuzzy finder                     |
| `tachyonfx`          | 演示 TUI 动画与特效                   |

读代码时建议从两件事入手：

1. **找它的事件循环**——通常在 `app.rs` / `tui.rs`，看它怎么集成 crossterm 与 tokio。
2. **找它的渲染入口**——通常是 `view` / `draw` / `render` 函数，看它怎么布局。

## C.3 Awesome 列表

- [awesome-ratatui](https://github.com/ratatui/awesome-ratatui)：精选项目、教程、第三方 widget。
- [awesome-rust](https://github.com/rust-unofficial/awesome-rust)：包括 TUI 章节。

## C.4 视频 / 直播

- "Build a TUI in Rust" 系列教程（YouTube 多位作者）。
- 直播：Charm、Ratatui 团队不定期会有 live coding。

## C.5 模板项目

可以直接 fork 当起点：

- [`ratatui-async-template`](https://github.com/ratatui-org/ratatui-async-template)：tokio + Action 模式 + Component trait 的成熟脚手架。
- [`ratatui-template`](https://github.com/ratatui-org/templates)：多个变体（同步、异步、CLI 集成）。

## C.6 社区交流

- **Discord**：Ratatui 官方 Discord，问问题响应很快。
- **GitHub Discussions**：Ratatui repo 的 Discussions 区。
- **r/rust** / **r/commandline**：社区分享与 show off。
- **Mastodon / Bluesky / X 上 #ratatui hashtag**。

## C.7 进阶主题书单

- 《The Tao of tmux》：理解终端复用器与 TUI 的边界。
- 《The TTY demystified》（Linus Åkesson 经典文章）：TTY、伪终端、行 discipline 的原理介绍。
- 《Build Your Own Text Editor》（snaptoken）：用 C 实现 vim-like 编辑器，对终端控制最直接的入门。
- 《Designing Data-Intensive Applications》：当你 TUI 后端要处理大量数据 / 远程同步时，里面"流处理"章节非常有用。
- Tokio 官方教程：从头讲 async / await、select、channel。

## C.8 持续学习的建议

- **建一个 TUI 工具的"灵感库"**：每次看到酷炫的工具截图就记下来，思考"如果我做该怎么布局？"。
- **每月做一个小工具**：把"我老需要 ssh 远程操作 X"的痛点变成一个 100–500 行的 TUI。
- **分享出去**：发到 GitHub / r/rust，看别人怎么用，反馈是最快的学习。
- **看 ratatui 的 changelog**：每个新版本都会引入有意思的新 widget / feature。
- **不要等"完全准备好"再写**：TUI 项目通常很轻，可以一晚上做出 v0.1，慢慢迭代。

## C.9 你可以贡献的方向

如果你愿意为社区做点事：

- 给 Ratatui 提 issue / PR（文档改进、新 widget）。
- 为不常见的 widget 写一个 crate，发到 [awesome-ratatui](https://github.com/ratatui/awesome-ratatui)。
- 写一篇博客记录你做某个 TUI 的踩坑，发到 r/rust。
- 把现有命令行工具改造成 TUI（例如 `cargo`、`ffmpeg` 一些常用子命令）。

---

至此，整本书结束。希望它能让你从"在终端里 `println!`"走到"做出自己心目中的工具"。

终端是一个被低估的 UI 平台——它免安装、纯键盘、SSH 友好、资源极轻、和开发者文化天然契合。Rust 的安全、性能与生态又让它成为做 TUI 的**最优语言**之一。

去做点东西吧。当你做出来的工具被同事开始用、被别人 star、被改到他们工作流里——那种满足感，是 GUI 应用很难给到的。

Happy hacking！
