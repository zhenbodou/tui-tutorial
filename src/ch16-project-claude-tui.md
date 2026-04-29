# 第 16 章 实战项目二：Claude TUI 聊天客户端

> 📁 **完整可编译源码**：`projects/claude-tui/`
>
> ```bash
> export ANTHROPIC_API_KEY=sk-ant-...
> cd projects
> cargo run -p claude-tui
> ```
>
> 本章正文里的代码片段就是从该目录抽取出来的；为了独立编译我们没有引入 `eventsource-stream`，
> 而是直接用 `async-stream` 手写了 SSE 解析。两种思路在本章 §16.5 都有讨论。

第二个实战项目我们做一个**终端里的 AI 聊天客户端**——命名为 `claude-tui`。它会调用 Anthropic 的 Claude API（你也可以替换成任何 OpenAI 兼容的 endpoint），支持：

- 多轮对话历史滚动
- 多行文本输入（用 `tui-textarea`）
- 流式（streaming）响应：模型边输出边显示，token-by-token 出现
- 中途按 Esc 取消生成
- 错误提示与状态条
- 配置文件：API key、模型、system prompt

> 项目代号：**`claude-tui`**
>
> 大致界面：
>
> ```text
> ┌ Claude TUI ──────────────────────────────────── Sonnet 4.6 ┐
> │                                                            │
> │  USER:                                                     │
> │   how do I read a file in rust?                            │
> │                                                            │
> │  ASSISTANT:                                                │
> │   Use std::fs::read_to_string ...                          │
> │   ▏(streaming)                                             │
> │                                                            │
> ├────────────────────────────────────────────────────────────┤
> │ > │                                                        │
> │   │  shift-enter 换行 | enter 发送 | esc 取消              │
> └────────────────────────────────────────────────────────────┘
> ```

## 16.1 准备 API 凭据

> ⚠️ 本章涉及网络 API。我们假设你有 Anthropic 的 API key（可以在 https://console.anthropic.com 申请）。也可以接 OpenAI、Ollama 等任意兼容 endpoint，只需替换 16.6 中的 HTTP 客户端。

把 API key 放到环境变量 `ANTHROPIC_API_KEY`，或写进配置文件 `~/.config/claude-tui/config.toml`。**绝不要把它硬编码进代码或提交到仓库**。

## 16.2 项目结构

```text
claude-tui/
├── Cargo.toml
└── src/
    ├── main.rs
    ├── tui.rs            // 启动 / 退出 / panic hook
    ├── app.rs            // App + 主循环
    ├── action.rs         // Action 枚举
    ├── chat.rs           // Anthropic 客户端 + 消息类型
    ├── config.rs         // 配置加载
    └── ui/
        ├── mod.rs
        ├── history.rs    // 对话历史 widget
        └── input.rs      // 输入框
```

## 16.3 Cargo.toml

```toml
[package]
name = "claude-tui"
version = "0.1.0"
edition = "2021"

[dependencies]
ratatui   = "0.29"
crossterm = { version = "0.28", features = ["event-stream"] }
tokio     = { version = "1.40", features = ["full"] }
tokio-util = { version = "0.7", features = ["rt"] }
futures   = "0.3"
color-eyre = "0.6"
reqwest   = { version = "0.12", features = ["json", "stream", "rustls-tls"] }
serde     = { version = "1", features = ["derive"] }
serde_json = "1"
toml      = "0.8"
directories = "5"
tui-textarea = "0.7"
unicode-width = "0.2"
tracing   = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
tracing-appender = "0.2"
chrono    = { version = "0.4", features = ["serde"] }
```

## 16.4 配置加载：config.rs

```rust
// src/config.rs
use std::path::PathBuf;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Config {
    pub api_key: Option<String>,
    pub model:   Option<String>,
    pub system:  Option<String>,
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,
}

fn default_max_tokens() -> u32 { 4096 }

impl Config {
    pub fn load() -> color_eyre::Result<Self> {
        // 1. 默认值
        let mut cfg = Config {
            api_key: std::env::var("ANTHROPIC_API_KEY").ok(),
            model:   None,
            system:  None,
            max_tokens: default_max_tokens(),
        };

        // 2. ~/.config/claude-tui/config.toml 覆盖
        if let Some(path) = config_path() {
            if path.exists() {
                let content = std::fs::read_to_string(&path)?;
                let from_file: Config = toml::from_str(&content)?;
                if from_file.api_key.is_some() { cfg.api_key = from_file.api_key; }
                if from_file.model.is_some()   { cfg.model   = from_file.model;   }
                if from_file.system.is_some()  { cfg.system  = from_file.system;  }
                cfg.max_tokens = from_file.max_tokens;
            }
        }
        Ok(cfg)
    }

    pub fn api_key(&self) -> color_eyre::Result<&str> {
        self.api_key.as_deref().ok_or_else(|| color_eyre::eyre::eyre!(
            "未找到 API key。请设置环境变量 ANTHROPIC_API_KEY 或在 config.toml 中配置 api_key"
        ))
    }
    pub fn model(&self) -> &str { self.model.as_deref().unwrap_or("claude-sonnet-4-6") }
}

fn config_path() -> Option<PathBuf> {
    directories::ProjectDirs::from("dev", "codecow", "claude-tui")
        .map(|d| d.config_dir().join("config.toml"))
}
```

## 16.5 消息模型：chat.rs

```rust
// src/chat.rs
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role { User, Assistant }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    pub content: String,
}

impl Message {
    pub fn user(text: impl Into<String>) -> Self     { Self { role: Role::User,      content: text.into() } }
    pub fn assistant(text: impl Into<String>) -> Self { Self { role: Role::Assistant, content: text.into() } }
}
```

接下来是 Anthropic API 客户端。我们手写一个最小封装，避免拉一个完整 SDK：

```rust
// src/chat.rs (continued)
use futures::stream::{Stream, StreamExt};
use reqwest::Client;
use std::pin::Pin;

pub struct Anthropic {
    client: Client,
    api_key: String,
    model: String,
    max_tokens: u32,
    system: Option<String>,
}

impl Anthropic {
    pub fn new(api_key: String, model: String, max_tokens: u32, system: Option<String>) -> Self {
        Self { client: Client::new(), api_key, model, max_tokens, system }
    }

    /// 发起一次流式请求；返回的 Stream 每一项是 `Result<StreamEvent>`。
    pub async fn stream(
        &self,
        history: Vec<Message>,
    ) -> color_eyre::Result<Pin<Box<dyn Stream<Item = color_eyre::Result<StreamEvent>> + Send>>> {
        #[derive(Serialize)]
        struct Req<'a> {
            model: &'a str,
            max_tokens: u32,
            stream: bool,
            #[serde(skip_serializing_if = "Option::is_none")]
            system: Option<&'a str>,
            messages: &'a [Message],
        }

        let body = Req {
            model: &self.model,
            max_tokens: self.max_tokens,
            stream: true,
            system: self.system.as_deref(),
            messages: &history,
        };

        let resp = self.client
            .post("https://api.anthropic.com/v1/messages")
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("content-type", "application/json")
            .json(&body)
            .send()
            .await?
            .error_for_status()?;

        let bytes_stream = resp.bytes_stream();
        Ok(Box::pin(parse_sse(bytes_stream)))
    }
}

#[derive(Debug)]
pub enum StreamEvent {
    Delta(String),  // 一段文本
    End,            // 流结束
}
```

下面是 SSE 解析的核心。我们**不引入 `eventsource-stream` 这种额外 crate**，而是直接用 `async_stream::stream!` 宏手写——依赖更轻，而且能让你真正理解 SSE 协议：

```rust
/// 把字节流解析成 SSE 事件流。
/// SSE 协议：每个事件以 "\n\n" 结束，每行格式为 "field: value"。
/// 我们只关心 "data: ..." 行。
fn parse_sse<S>(mut bytes: S) -> impl Stream<Item = color_eyre::Result<StreamEvent>> + Send
where
    S: Stream<Item = reqwest::Result<bytes::Bytes>> + Send + Unpin + 'static,
{
    async_stream::stream! {
        let mut buf = String::new();
        while let Some(chunk) = bytes.next().await {
            let chunk = match chunk {
                Ok(b) => b,
                Err(e) => { yield Err(color_eyre::eyre::eyre!(e)); break; }
            };
            buf.push_str(&String::from_utf8_lossy(&chunk));

            // 一个完整 SSE event 以 "\n\n" 结束
            while let Some(idx) = buf.find("\n\n") {
                let event_text = buf[..idx].to_string();
                buf.drain(..=idx + 1);

                for line in event_text.lines() {
                    let Some(rest) = line.strip_prefix("data: ") else { continue };
                    let rest = rest.trim();
                    if rest.is_empty() || rest == "[DONE]" { continue; }

                    match serde_json::from_str::<RawEvent>(rest) {
                        Ok(re) => {
                            if let Some(out) = re.into_event() {
                                let is_end = matches!(out, StreamEvent::End);
                                yield Ok(out);
                                if is_end { return; }
                            }
                        }
                        Err(e) => {
                            yield Err(color_eyre::eyre::eyre!(
                                "解析 SSE JSON 失败: {e} | payload = {rest}"
                            ));
                        }
                    }
                }
            }
        }
    }
}

// Anthropic SSE 事件的 JSON 结构
#[derive(Deserialize)]
#[serde(tag = "type")]
enum RawEvent {
    #[serde(rename = "content_block_delta")]
    BlockDelta { delta: Delta },
    #[serde(rename = "message_stop")]
    MessageStop,
    // Anthropic 还会发 message_start / ping / content_block_start/stop 等，我们一概忽略
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum Delta {
    #[serde(rename = "text_delta")]
    Text { text: String },
    #[serde(other)]
    Other,
}

impl RawEvent {
    fn into_event(self) -> Option<StreamEvent> {
        match self {
            RawEvent::BlockDelta { delta: Delta::Text { text } } => Some(StreamEvent::Delta(text)),
            RawEvent::MessageStop => Some(StreamEvent::End),
            _ => None,
        }
    }
}
```

这段 SSE 解析的核心逻辑：

1. **字节流 → 字符串缓冲区**：网络传来的 chunk 可能在任意位置断开，所以我们先攒到 `buf` 里。
2. **按 `\n\n` 切分**：SSE 协议规定每个事件以双换行结束。
3. **解析 `data:` 行**：Anthropic 的流式响应中，`content_block_delta` 事件携带 `text_delta`，我们提取其中的 `text` 字段；`message_stop` 表示流结束。
4. **`#[serde(other)]`**：优雅地忽略我们不关心的事件类型（`ping`、`message_start` 等），不会因为未知字段报错。

> 💡 如果你更喜欢用现成库，可以引入 `eventsource-stream` crate，把 `resp.bytes_stream()` 转成 `EventStream`，代码会更短。但手写的好处是零额外依赖、且你真正理解了 SSE 协议。

## 16.6 Action 枚举：action.rs

```rust
// src/action.rs
use crossterm::event::KeyEvent;

#[derive(Debug)]
pub enum Action {
    Tick,
    Key(KeyEvent),
    Send(String),
    AssistantDelta(String),
    AssistantDone,
    AssistantError(String),
    Cancel,
    Quit,
}
```

## 16.7 UI 组件：ui/history.rs + ui/input.rs

### 16.7.1 history.rs

```rust
// src/ui/history.rs
use ratatui::{prelude::*, style::Stylize, widgets::*};
use crate::chat::{Message, Role};

pub struct HistoryView<'a> {
    pub messages: &'a [Message],
    pub assistant_buffer: &'a str,
    pub status: Status<'a>,
    pub model: &'a str,
}

pub enum Status<'a> {
    Idle,
    Streaming,
    Error(&'a str),
}

impl<'a> HistoryView<'a> {
    pub fn render(self, frame: &mut Frame, area: Rect) {
        let mut text = Vec::<Line>::new();

        for m in self.messages {
            let header = match m.role {
                Role::User      => Line::from("USER:".bold().fg(Color::Cyan)),
                Role::Assistant => Line::from("ASSISTANT:".bold().fg(Color::Magenta)),
            };
            text.push(header);
            for line in m.content.lines() {
                text.push(Line::from(format!("  {}", line)));
            }
            text.push(Line::from(""));
        }

        // 当前正在流式生成的回复
        if !self.assistant_buffer.is_empty() || matches!(self.status, Status::Streaming) {
            text.push(Line::from("ASSISTANT:".bold().fg(Color::Magenta)));
            for line in self.assistant_buffer.lines() {
                text.push(Line::from(format!("  {}", line)));
            }
            if matches!(self.status, Status::Streaming) {
                text.push(Line::from("  ▏(streaming)".dim()));
            }
            text.push(Line::from(""));
        }

        if let Status::Error(e) = self.status {
            text.push(Line::from(format!("[error] {}", e).red()));
        }

        let total_lines = text.len() as u16;
        let h = area.height.saturating_sub(2);
        let scroll = total_lines.saturating_sub(h);

        let title = Line::from(vec![
            " Claude TUI ".bold().fg(Color::Cyan),
            "  ".into(),
            self.model.into(),
            " ".into(),
        ]);
        let block = Block::bordered().title(title);
        let para = Paragraph::new(text)
            .block(block)
            .wrap(Wrap { trim: false })
            .scroll((scroll, 0));
        frame.render_widget(para, area);
    }
}
```

### 16.7.2 input.rs

```rust
// src/ui/input.rs
use ratatui::{prelude::*, widgets::*};
use tui_textarea::TextArea;

pub fn render(frame: &mut Frame, area: Rect, ta: &TextArea, hint: &str) {
    let block = Block::bordered().title(" Input ");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [edit, hint_area] = Layout::vertical([
        Constraint::Min(1),
        Constraint::Length(1),
    ]).areas(inner);

    frame.render_widget(ta, edit);
    frame.render_widget(
        Paragraph::new(hint).style(Style::default().add_modifier(Modifier::DIM)),
        hint_area,
    );
}
```

`TextArea` 自身就是 `Widget` —— 它封装好了多行编辑、光标位置、视觉滚动。你只要把 KeyEvent 喂给它的 `input(...)` 即可。

## 16.8 主循环：app.rs

```rust
// src/app.rs
use std::time::Duration;

use crossterm::event::{Event, EventStream, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use futures::StreamExt;
use ratatui::prelude::*;
use tokio::sync::mpsc;
use tokio::time::interval;
use tokio_util::sync::CancellationToken;
use tui_textarea::TextArea;

use crate::action::Action;
use crate::chat::{Anthropic, Message, Role, StreamEvent};
use crate::config::Config;
use crate::ui::{history::{HistoryView, Status}, input};

pub struct App {
    cfg: Config,
    api: Anthropic,
    history: Vec<Message>,
    streaming: Option<String>,            // 正在累积的 assistant 回复
    error: Option<String>,
    ta: TextArea<'static>,
    cancel: Option<CancellationToken>,
    quit: bool,
}

impl App {
    pub fn new(cfg: Config) -> color_eyre::Result<Self> {
        let api = Anthropic::new(
            cfg.api_key()?.to_string(),
            cfg.model().to_string(),
            cfg.max_tokens,
            cfg.system.clone(),
        );
        let mut ta = TextArea::default();
        ta.set_placeholder_text("和 Claude 说点什么…");

        Ok(Self {
            cfg, api,
            history: vec![],
            streaming: None, error: None,
            ta, cancel: None, quit: false,
        })
    }

    fn handle_key(&mut self, k: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        if k.kind != KeyEventKind::Press { return; }
        match (k.code, k.modifiers) {
            (KeyCode::Char('c'), KeyModifiers::CONTROL) => self.quit = true,
            (KeyCode::Esc, _) => {
                if let Some(token) = self.cancel.take() {
                    token.cancel();
                    let _ = tx.send(Action::AssistantError("已取消".into()));
                }
            }
            (KeyCode::Enter, KeyModifiers::SHIFT) => {
                self.ta.insert_newline();
            }
            (KeyCode::Enter, _) => {
                let text = self.ta.lines().join("\n").trim().to_string();
                if text.is_empty() || self.cancel.is_some() { return; }
                self.ta = TextArea::default();
                self.ta.set_placeholder_text("和 Claude 说点什么…");
                let _ = tx.send(Action::Send(text));
            }
            _ => {
                self.ta.input(k);
            }
        }
    }

    fn send(&mut self, text: String, tx: mpsc::UnboundedSender<Action>) {
        self.history.push(Message::user(text));
        self.streaming = Some(String::new());
        self.error = None;

        let token = CancellationToken::new();
        self.cancel = Some(token.clone());

        let api    = self.api.clone(); // 注：需要为 Anthropic 实现 Clone（克隆 reqwest::Client 是廉价的）
        let history = self.history.clone();

        tokio::spawn(async move {
            let result = async {
                let mut stream = api.stream(history).await?;
                while let Some(item) = tokio::select! {
                    _ = token.cancelled() => None,
                    next = stream.next() => next,
                } {
                    match item {
                        Ok(StreamEvent::Delta(t)) => { let _ = tx.send(Action::AssistantDelta(t)); }
                        Ok(StreamEvent::End)     => { let _ = tx.send(Action::AssistantDone); break; }
                        Err(e)                   => return Err(e),
                    }
                }
                Ok::<_, color_eyre::eyre::Report>(())
            }.await;

            if let Err(e) = result {
                let _ = tx.send(Action::AssistantError(e.to_string()));
            }
        });
    }

    fn handle_action(&mut self, act: Action, tx: &mpsc::UnboundedSender<Action>) {
        match act {
            Action::Quit => self.quit = true,
            Action::Tick => {}
            Action::Key(k) => self.handle_key(k, tx),
            Action::Send(text) => self.send(text, tx.clone()),
            Action::AssistantDelta(t) => {
                if let Some(buf) = self.streaming.as_mut() { buf.push_str(&t); }
            }
            Action::AssistantDone => {
                if let Some(buf) = self.streaming.take() {
                    self.history.push(Message::assistant(buf));
                }
                self.cancel = None;
            }
            Action::AssistantError(e) => {
                if let Some(buf) = self.streaming.take() {
                    if !buf.is_empty() { self.history.push(Message::assistant(buf)); }
                }
                self.error = Some(e);
                self.cancel = None;
            }
            Action::Cancel => {
                if let Some(t) = self.cancel.take() { t.cancel(); }
            }
        }
    }

    pub fn view(&mut self, frame: &mut Frame) {
        use Constraint::*;
        let [history_area, input_area] = Layout::vertical([Min(0), Length(7)]).areas(frame.area());

        let buf = self.streaming.as_deref().unwrap_or("");
        let status = if self.cancel.is_some() {
            Status::Streaming
        } else if let Some(e) = &self.error {
            Status::Error(e)
        } else {
            Status::Idle
        };
        HistoryView {
            messages: &self.history, assistant_buffer: buf,
            status, model: self.cfg.model(),
        }.render(frame, history_area);

        let hint = match (&self.cancel, &self.error) {
            (Some(_), _)  => "Esc 取消生成 | Ctrl-C 退出",
            (None, Some(_)) => "Enter 重新发送 | Ctrl-C 退出",
            _ => "Enter 发送 | Shift-Enter 换行 | Ctrl-C 退出",
        };
        input::render(frame, input_area, &self.ta, hint);
    }
}

pub async fn run<B: Backend>(terminal: &mut Terminal<B>, cfg: Config) -> color_eyre::Result<()> {
    let mut app = App::new(cfg)?;
    let (tx, mut rx) = mpsc::unbounded_channel::<Action>();

    {
        let tx = tx.clone();
        tokio::spawn(async move {
            let mut events = EventStream::new();
            while let Some(Ok(ev)) = events.next().await {
                if let Event::Key(k) = ev { let _ = tx.send(Action::Key(k)); }
            }
        });
    }
    {
        let tx = tx.clone();
        tokio::spawn(async move {
            let mut t = interval(Duration::from_millis(100));
            loop { t.tick().await; if tx.send(Action::Tick).is_err() { break; } }
        });
    }

    while let Some(action) = rx.recv().await {
        app.handle_action(action, &tx);
        terminal.draw(|f| app.view(f))?;
        if app.quit { break; }
    }
    Ok(())
}
```

> 让 `Anthropic` 可 `Clone`：手动派生
>
> ```rust
> #[derive(Clone)]
> pub struct Anthropic { ... }
> ```
>
> `reqwest::Client` 内部已有 `Arc`，clone 廉价。

## 16.9 main.rs

```rust
mod action;
mod app;
mod chat;
mod config;
mod tui;
mod ui {
    pub mod history;
    pub mod input;
}

#[tokio::main]
async fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;

    // 日志写文件
    let appender = tracing_appender::rolling::never(".", "claude-tui.log");
    let (writer, _guard) = tracing_appender::non_blocking(appender);
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(writer)
        .init();

    let cfg = config::Config::load()?;
    tui::install_panic_hook();
    let mut terminal = tui::init()?;
    let result = app::run(&mut terminal, cfg).await;
    tui::restore()?;
    result
}
```

`tui.rs` 与第 15 章相同（启用 raw mode + 备用屏 + panic hook），略。

## 16.10 跑起来

```bash
export ANTHROPIC_API_KEY=sk-ant-...
cd claude-tui
cargo run
```

应当出现：

- 顶部历史区是空的。
- 底部输入框，光标在闪。
- 输入"hello"，按 Enter，模型开始流式回复，`▏(streaming)` 提示。
- 流式期间按 Esc 中断；按 Ctrl-C 退出整个程序。

## 16.11 我们用到了哪些章节

| 章节            | 应用                                   |
| --------------- | -------------------------------------- |
| 第 4 章          | 启动 / panic hook 模板                 |
| 第 6 章          | Paragraph / Block / Wrap               |
| 第 7 章          | 上下两段 Layout                        |
| 第 8 章          | role 区分着色（cyan / magenta）        |
| 第 9 章          | Shift+Enter 换行 vs Enter 发送         |
| 第 10–11 章      | Action 枚举 + tokio 异步               |
| 第 11 章         | reqwest 流 + CancellationToken 取消    |
| 第 12 章         | HistoryView 复合组件                   |
| 第 14 章         | 用 `recv_many` 做 batch（建议作为练习）|

## 16.12 课后挑战

1. **Markdown 渲染**：用 `comrak` 或 `pulldown-cmark` 解析 Claude 的 Markdown 输出，把代码块用不同颜色显示。
2. **会话保存 / 恢复**：把 history 序列化为 JSON 落盘，启动时加载，支持 `--session foo.json`。
3. **多模型切换**：在 UI 上加一个右上角下拉框，按 `m` 切换 Sonnet / Opus / Haiku。
4. **多窗口 / 多对话**：用左侧 List 显示已有会话，按 `n` 新建、`Tab` 切换。
5. **接 OpenAI 兼容服务**：把 `Anthropic` 抽象成 `trait LLM`，再实现一个 `OpenAi` 版本，让用户通过配置选择。
6. **真·性能优化**：把 `AssistantDelta` 用第 14 章的 batch 方案（`recv_many`）合并，每帧只 redraw 一次，测量帧率改善。

完成这两个项目，你已经把 TUI 开发的全部核心知识用上了。下一步就是去实现自己脑子里那个一直想做的工具 — 现在你有能力做了。

下面附录里还有"常用 crate 速查"、"调试技巧"和"学习资源"，可以做参考资料随时查阅。
