# 第 3 章 Rust TUI 生态与 crate 选型

## 3.1 总览：一张图看懂 Rust TUI 工具链

```text
                ┌─────────────────────────────┐
                │       高层 TUI 框架          │
                ├─────────────────────────────┤
                │  ratatui   |   cursive       │
                │  (immediate)| (retained mode)│
                └──────┬───────────────┬───────┘
                       │               │
                ┌──────▼─────┐   ┌─────▼──────┐
                │  crossterm │   │  termion   │  ← 终端后端
                │  termwiz   │   │  ncurses   │
                └──────┬─────┘   └─────┬──────┘
                       └──────┬────────┘
                              │
                     ┌────────▼─────────┐
                     │  stdin / stdout  │
                     │  + ANSI / vt100  │
                     └──────────────────┘
```

按"层"来看，Rust TUI 生态可以分成两类 crate：

- **后端层（terminal backend）**：直接和终端打交道，处理 raw mode、事件、转义序列。代表：`crossterm`、`termion`、`termwiz`、`pancurses`/`ncurses`。
- **框架层（TUI framework）**：在后端之上提供 widget、布局、样式、状态等抽象。代表：`ratatui`、`cursive`、`tui-realm`。

下面我们逐个看一遍主要选项。

## 3.2 后端：crossterm 为什么是首选

### 3.2.1 crossterm

- **跨平台一等公民**：原生支持 Windows / macOS / Linux，不需要 cygwin、不依赖 ncurses。
- **API 现代**：返回 `io::Result`、提供 `execute!`/`queue!` 宏批量发送命令。
- **事件统一**：键盘、鼠标、resize 都通过 `crossterm::event::Event` 枚举表达。
- **被 Ratatui 默认采用**：和 Ratatui 配合时几乎"零摩擦"。

简单使用示例：

```rust
use crossterm::{
    event::{self, Event, KeyCode},
    terminal::{enable_raw_mode, disable_raw_mode},
};
use std::time::Duration;

fn main() -> std::io::Result<()> {
    enable_raw_mode()?;
    loop {
        if event::poll(Duration::from_millis(250))? {
            if let Event::Key(key) = event::read()? {
                if key.code == KeyCode::Char('q') {
                    break;
                }
            }
        }
    }
    disable_raw_mode()?;
    Ok(())
}
```

`event::poll(timeout)` 是关键工具：它在指定时间内等事件，没事件就返回 `false`。这让我们可以**周期性醒来重绘**而不阻塞主循环——后续异步章节会继续讨论。

### 3.2.2 termion

- 只支持 Unix（不支持 Windows）。
- 设计简洁、API 优雅、文档好读，但社区活跃度不如 crossterm。
- 现代项目除非有特殊需求，一般直接选 crossterm。

### 3.2.3 termwiz

- 由 Wezterm 终端的作者编写，功能最全（图像协议、解析器、像素事件…）。
- 复杂度也最高，学习曲线陡。
- 适合**编写终端模拟器本身**，做应用层 TUI 杀鸡用牛刀。

### 3.2.4 ncurses 系（ncurses-rs / pancurses）

- 调用 C 语言的 ncurses。
- Windows 下需要 PDCurses。
- 写起来"很 C"，与 Rust 风格不太契合。除非有维护遗留代码，否则不推荐。

> 📌 **结论**：本书统一使用 **crossterm**。

## 3.3 框架：ratatui vs cursive

Rust TUI 框架主要是两条路线，对应 GUI 世界的"立即模式 vs 保留模式"。

### 3.3.1 立即模式（immediate mode）：Ratatui

立即模式的灵感来自游戏 UI（dear-imgui）：

- **每一帧都从头描述整个界面**——没有"组件树"长期存活，没有"添加 / 删除节点"。
- **应用自己持有状态**，每一帧把状态变成像素（这里是字符）。
- 优点：心智模型简单，不存在"UI 状态和应用状态不同步"的 bug。
- 代价：每一帧都要执行渲染逻辑，但 TUI 的画面通常很小，性能完全不是问题。

Ratatui 长这样：

```rust
terminal.draw(|frame| {
    let area = frame.area();
    frame.render_widget(
        Paragraph::new("Counter: ".to_string() + &state.count.to_string())
            .block(Block::bordered().title("Demo")),
        area,
    );
})?;
```

注意 `Paragraph::new(...)` 是**每一帧都重新构造**的——它本质上是一个描述"这一帧要画什么"的临时对象，不是一个长期持有的组件。

### 3.3.2 保留模式（retained mode）：Cursive

Cursive 风格更像传统 GUI 框架：

```rust
let mut siv = cursive::default();
siv.add_layer(Dialog::around(TextView::new("Hello"))
    .button("Quit", |s| s.quit()));
siv.run();
```

你"创建一棵 view 树"，然后框架管事件分发和重绘。优点是事件驱动模型更熟悉、容易绑定回调；缺点是状态管理容易混乱（回调里的可变借用、多层 Rc<RefCell> 嵌套等问题）。

### 3.3.3 怎么选？

| 需求                               | 推荐         |
| ---------------------------------- | ------------ |
| 想做面向开发者的工具（编辑器、监视器、Git UI...） | **Ratatui** |
| 已经熟悉 GTK / Qt 那种事件驱动写法 | Cursive      |
| 需要异步、复杂状态管理             | **Ratatui** + tokio |
| 简单弹窗 / 表单 / 配置向导         | Cursive      |

社区的明显趋势是 **Ratatui**——主流的 Rust 终端工具如 `gitui`、`bottom`、`yazi`、`atuin` 都在用它。本书也以 Ratatui 为主线。

## 3.4 辅助工具 crate

除了核心的 ratatui + crossterm，写 TUI 经常会搭配：

| Crate              | 作用                                                |
| ------------------ | --------------------------------------------------- |
| `tokio`            | 异步运行时；网络、定时器、channel                  |
| `tokio-util`       | `CancellationToken`、`StreamExt` 等扩展             |
| `futures`          | `Future` / `Stream` trait                           |
| `color-eyre`       | 漂亮的 panic / Result 错误展示                     |
| `tracing`          | 结构化日志                                          |
| `tracing-subscriber` + `tracing-appender` | 日志输出到文件，避免污染 TUI 画面 |
| `serde` + `serde_json` / `toml`     | 配置文件、API 数据结构          |
| `reqwest`          | HTTP 客户端                                         |
| `clap`             | 命令行参数解析（TUI 程序通常也需要 `--config` 这种参数）|
| `directories` / `dirs` | 跨平台找配置目录                                |
| `chrono` 或 `time` | 时间处理                                            |
| `unicode-width`    | 计算"用户感知"的字符宽度（中文、emoji 等）          |
| `tui-input` / `tui-textarea` | 文本输入控件                              |

后续章节会按需介绍它们。本章先建立"工具箱"印象。

## 3.5 一个版本兼容性提示

Ratatui 仍在 0.x 阶段，每个小版本都可能有 API 变更。本书选定的版本号（在前言中列出）经过统一验证。**如果你直接 `cargo add ratatui` 装到最新版**：

- 先看 Ratatui 的 [CHANGELOG](https://github.com/ratatui/ratatui/blob/main/CHANGELOG.md)。
- 大部分变更只是重命名（如 `tui::Frame` → `ratatui::Frame`、`size()` → `area()`、`render_widget` 参数顺序等），适配很快。
- 例子里用到的 widget API（`Block`、`Paragraph`、`List`、`Layout`、`Constraint`）几个版本下来基本稳定。

## 3.6 本章小结

- Rust TUI 生态分成"后端"和"框架"两层。
- 后端首选 `crossterm`，框架首选 `ratatui`。
- Ratatui 是**立即模式**：每一帧从头描述界面，状态归你管。
- 真实项目里还会用到 tokio、tracing、color-eyre 等周边 crate。

下一章我们就把这条工具链跑起来——写第一个真正的 Ratatui 程序。

## 练习

1. 阅读 [Ratatui 官网](https://ratatui.rs/) 首页的 demo 代码，**不动手写**，只是浏览，建立一下"它长什么样"的直觉。
2. 在 GitHub 上找三个用 Ratatui 写的开源项目，分别是哪种类型（监视器 / 编辑器 / 客户端 / 游戏？）。
3. 比较 `crossterm`、`termion`、`termwiz` 在 GitHub 上的 star 数和最近一次提交时间，理解为什么我们选 crossterm。
