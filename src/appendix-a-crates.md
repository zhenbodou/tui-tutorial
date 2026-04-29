# 附录 A 常用 crate 速查表

按使用场景分组。每个 crate 给出一句话用途、典型用法、注意事项。

## A.1 核心

### `ratatui`
渲染、widget、布局的 TUI 框架。
```rust
use ratatui::{prelude::*, widgets::*};
let para = Paragraph::new("hi").block(Block::bordered());
```
- 0.x，留意 changelog。

### `crossterm`
跨平台终端后端：raw mode、事件、转义序列。
```rust
crossterm::terminal::enable_raw_mode()?;
crossterm::execute!(stdout(), EnterAlternateScreen)?;
```
- 异步流要 `event-stream` feature。
- Windows + 老 cmd 上 KeyEventKind 行为略有差异。

## A.2 异步运行时与并发

### `tokio`
事实标准异步运行时。
```rust
#[tokio::main]
async fn main() { ... }
```
- 一般打开 `features = ["full"]`，发布前再做精简。

### `futures`
`Stream` / `Future` 抽象、组合子。
```rust
use futures::StreamExt;
while let Some(x) = stream.next().await { ... }
```

### `tokio-util`
`CancellationToken`、`StreamExt` 扩展、`mpsc::Sender::poll_send`。
```rust
let token = tokio_util::sync::CancellationToken::new();
tokio::select! { _ = token.cancelled() => ..., x = work() => ... };
```

### `async-stream`
用 `stream! { yield ... }` 宏写自定义 `Stream`。
```rust
let s = async_stream::stream! { for i in 0..3 { yield i; } };
```
- 在写自定义 SSE 流时非常顺手。

## A.3 错误处理与日志

### `color-eyre`
彩色、可读的 panic / Result 错误展示。
```rust
fn main() -> color_eyre::Result<()> { color_eyre::install()?; ... }
```

### `anyhow` / `eyre`
人体工程学的"通用错误类型"。color-eyre 是 eyre 的彩色版。

### `thiserror`
为库定义类型化错误：
```rust
#[derive(thiserror::Error, Debug)]
pub enum AppError {
    #[error("配置缺失: {0}")] MissingConfig(String),
    #[error(transparent)]     Io(#[from] std::io::Error),
}
```

### `tracing`
结构化日志。配 `tracing-subscriber` + `tracing-appender` 写文件。
```rust
tracing::info!(user = "alice", "登录");
```

### `tracing-subscriber`
`fmt::Subscriber` + `EnvFilter`：用 `RUST_LOG` 控制级别。

### `tracing-appender`
非阻塞文件 appender：`rolling::hourly("logs", "app.log")`。

## A.4 序列化与配置

### `serde` + `serde_json`
通用序列化框架。
```rust
#[derive(serde::Deserialize)]
struct Cfg { name: String }
```

### `toml`
TOML 解析（加 `serde` feature 与 derive 配合用）。

### `directories`
跨平台找配置 / 缓存 / 数据目录。
```rust
let dirs = directories::ProjectDirs::from("dev","codecow","app").unwrap();
let path = dirs.config_dir().join("config.toml");
```

### `figment`
分层配置（默认 + 文件 + 环境变量），适合复杂配置。

## A.5 输入与文本

### `tui-input`
单行文本输入控件。
```rust
let mut input = tui_input::Input::default();
input.handle_event(&Event::Key(key));
```

### `tui-textarea`
多行编辑器，支持复制粘贴、撤销重做。
```rust
let mut ta = tui_textarea::TextArea::default();
ta.input(key);
frame.render_widget(&ta, area);
```

### `unicode-width`
计算"视觉宽度"，正确处理中文 / emoji。
```rust
use unicode_width::UnicodeWidthStr;
"你好".width(); // 4
```

### `unicode-segmentation`
按字素簇 (grapheme) 切字符串，避免组合字符出问题。

## A.6 网络

### `reqwest`
HTTP 客户端，TUI 项目最常用。
```rust
let resp: serde_json::Value = reqwest::get(url).await?.json().await?;
```
- 流式响应用 `bytes_stream()`。

### `reqwest-eventsource` / `eventsource-stream`
SSE 帮手。

### `tokio-tungstenite`
WebSocket 客户端。

### `tonic`
gRPC，复杂项目才用。

## A.7 文件 / 系统信息

### `sysinfo`
进程、CPU、内存、磁盘等信息（第 15 章主角）。

### `notify`
跨平台文件监视，用于"配置文件改了热重载"。

### `nix`
Unix 系统调用 wrapper：`kill`、`fork`、`signal` 等。

### `which`
跨平台找可执行文件。

## A.8 并发数据结构

### `dashmap`
并发 HashMap。

### `parking_lot`
比标准库更快的 Mutex / RwLock。

### `arc-swap`
原子替换 `Arc<T>`，"读多写少"场景非常合适。

## A.9 命令行参数

### `clap`
最强大的 CLI 参数解析。
```rust
#[derive(clap::Parser)]
struct Cli { #[arg(long)] config: Option<PathBuf> }
```

### `argh` / `pico-args`
更轻量的替代品，编译更快。

## A.10 时间

### `chrono`
日期 / 时间计算，时区。

### `time`
更现代的替代品，编译略慢但更严谨。

### `humantime`
"3s30ms"这种人类可读时间。

## A.11 数据可视化扩展

### `tui-big-text`
ASCII 大字体（用于启动画面、倒计时）。

### `tui-popup`
弹窗封装。

### `tui-prompts`
表单 / 提示对话框集合。

### `throbber-widgets-tui`
loading 动画（旋转/进度图标）。

### `tui-realm`
更高层"组件框架"，类似 React 的"组件 + props + 消息"模型。

### `ratatui-image`
在终端里渲染图片（依赖支持图片协议的终端，如 Kitty / Ghostty）。

## A.12 测试

### `insta`
快照测试。

### `pretty_assertions`
彩色 diff 的 `assert_eq!`。

### `criterion`
Benchmark 库。

### `expectrl` / `rexpect`
PTY 自动化，端到端测 TUI。

## A.13 加密 / 哈希 / 编码（可选）

### `base64`
Base64 编解码。

### `sha2`
SHA-256 等。

### `ring` / `rustls`
TLS 实现，配合 reqwest 使用：`features = ["rustls-tls"]`。

## A.14 一句话选择指南

| 我想干什么…              | 用这个           |
| ------------------------ | ---------------- |
| 写 TUI 主体              | ratatui + crossterm |
| 异步                     | tokio + futures + tokio-util |
| 文本输入                 | tui-input / tui-textarea |
| 错误处理                 | color-eyre + thiserror |
| 日志                     | tracing + tracing-subscriber + tracing-appender |
| 配置                     | serde + toml + directories |
| 调网络                   | reqwest          |
| 系统信息                 | sysinfo          |
| 监视文件                 | notify           |
| 写命令行参数             | clap             |
| 测试 buffer              | TestBackend + insta |
| 端到端                   | expectrl         |
