# 第 11 章 异步 TUI：tokio 与 Ratatui 协作

如果你的 TUI 要做下面任何一件事：

- 调一个网络 API（HTTP、WebSocket、gRPC）
- 周期性轮询数据（系统进程、日志尾随、消息队列）
- 同时读取多个 IO 源（stdin、watch dir、subprocess output）
- 流式输出（Server-Sent Events、token-by-token AI 响应）

——那么你就需要异步。这一章我们把 `tokio` 引入到 TUI 主循环里。

## 11.1 一个先决问题：crossterm 的事件读是同步的

`crossterm::event::read()` 是阻塞的同步函数。它在 stdin 上读字节，能在异步运行时里直接调吗？

**不要直接 `event::read()` 在 async 里调**——那样会阻塞 tokio 的 worker 线程。我们有两种正确做法：

1. **用 `crossterm` 的 `event-stream` feature**：把事件做成 `Stream<Item=Result<Event>>`。这是首选。
2. **用一个独立的标准线程读事件**，通过 `mpsc::Sender` 推到 tokio 任务里。

下面先讲 1。

## 11.2 启用 event-stream

```toml
# Cargo.toml
[dependencies]
ratatui   = "0.29"
crossterm = { version = "0.28", features = ["event-stream"] }
tokio     = { version = "1.40", features = ["full"] }
futures   = "0.3"
```

```rust
use crossterm::event::EventStream;
use futures::StreamExt;

let mut events = EventStream::new();
while let Some(Ok(event)) = events.next().await {
    // event 是 crossterm::event::Event
}
```

`EventStream` 在内部用一个 thread + channel 把同步 read 转成异步 stream。

## 11.3 异步主循环骨架

把"键盘事件"、"tick 定时器"、"业务消息"三种来源用 `tokio::select!` 合并：

```rust
use tokio::sync::mpsc;
use tokio::time::{interval, Duration};
use crossterm::event::{Event, EventStream, KeyCode, KeyEventKind};
use futures::StreamExt;
use ratatui::prelude::*;

#[derive(Debug, Clone)]
pub enum Action {
    Tick,
    Render,
    Quit,
    Key(crossterm::event::KeyEvent),
    Resize(u16, u16),
    DataReceived(String),
}

#[tokio::main]
async fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;
    install_panic_hook();

    let mut terminal = init_terminal()?;
    let result = run(&mut terminal).await;
    restore_terminal()?;
    result.map_err(Into::into)
}

async fn run<B: Backend>(terminal: &mut Terminal<B>) -> color_eyre::Result<()> {
    let (action_tx, mut action_rx) = mpsc::unbounded_channel::<Action>();

    // 1. crossterm 事件 -> Action
    let _input_task = {
        let tx = action_tx.clone();
        tokio::spawn(async move {
            let mut events = EventStream::new();
            while let Some(Ok(ev)) = events.next().await {
                let action = match ev {
                    Event::Key(k) if k.kind == KeyEventKind::Press => Action::Key(k),
                    Event::Resize(w, h) => Action::Resize(w, h),
                    _ => continue,
                };
                if tx.send(action).is_err() { break; }
            }
        })
    };

    // 2. tick 定时器
    let _tick_task = {
        let tx = action_tx.clone();
        tokio::spawn(async move {
            let mut tick = interval(Duration::from_millis(250));
            loop {
                tick.tick().await;
                if tx.send(Action::Tick).is_err() { break; }
            }
        })
    };

    // 3. 用一个 Render 自循环（每帧画完触发下一次）
    action_tx.send(Action::Render)?;

    // ---- 主循环 ----
    let mut state = AppState::default();
    while let Some(action) = action_rx.recv().await {
        match action {
            Action::Quit => break,
            Action::Tick => state.on_tick(),
            Action::Key(k) => {
                if let Some(next) = state.handle_key(k) {
                    action_tx.send(next)?;
                }
            }
            Action::Resize(_, _) => { /* draw 自然处理 */ }
            Action::DataReceived(payload) => state.merge_payload(payload),
            Action::Render => {
                terminal.draw(|f| state.view(f))?;
                action_tx.send(Action::Render)?; // 链式: 让下一次 tick 渲染
            }
        }
    }
    Ok(())
}
```

你可以根据需要决定**渲染节奏**：

- 上面把 `Render` 作为消息链——每次画完就再排一次，但被 `recv().await` 自然限制。实际你可能希望更精细的节流（例如最多 60 fps）。
- 一种更稳的做法是把 tick 和 render 合并，每个 tick 强制重绘一次。

> 📌 **建议**：如果应用画面更新依赖外部数据，可以让"数据到达"也产生 `Render` action；用户按键也产生；其它情况靠 tick。

## 11.4 把 reqwest 接进来

我们做一个最小的网络示例：按 `r` 异步请求一个 JSON，结果显示在屏幕上。

```toml
[dependencies]
reqwest = { version = "0.12", features = ["json"] }
serde   = { version = "1", features = ["derive"] }
```

```rust
#[derive(serde::Deserialize)]
struct Joke { setup: String, punchline: String }

async fn fetch_joke(tx: mpsc::UnboundedSender<Action>) {
    let result = reqwest::get("https://official-joke-api.appspot.com/random_joke")
        .await
        .and_then(|r| r.error_for_status())
        .map(|r| r.json::<Joke>());

    let payload = match result {
        Ok(fut) => match fut.await {
            Ok(j)  => format!("{}\n--- {}", j.setup, j.punchline),
            Err(e) => format!("解析失败: {e}"),
        },
        Err(e) => format!("网络失败: {e}"),
    };
    let _ = tx.send(Action::DataReceived(payload));
}
```

在 `handle_key` 中，按 `r` 时：

```rust
KeyCode::Char('r') => {
    let tx = self.action_tx.clone();
    tokio::spawn(fetch_joke(tx));
    None
}
```

注意：

- 我们**不在键盘处理函数里 `.await`**——网络请求是 `tokio::spawn` 的独立任务，主循环立刻返回继续响应别的事件。
- 网络结果走的是统一的消息通道（`Action::DataReceived`）。这正是第 10 章 Cmd 模式的实际形态。

## 11.5 流式响应：用 Stream 喂主循环

调用 SSE / OpenAI / Anthropic 这种返回流式 token 的 API 时：

```rust
async fn stream_response(tx: mpsc::UnboundedSender<Action>) -> color_eyre::Result<()> {
    use futures::StreamExt;

    let mut stream = reqwest::Client::new()
        .get("https://example.com/stream")
        .send()
        .await?
        .bytes_stream();

    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        let text = String::from_utf8_lossy(&chunk).to_string();
        let _ = tx.send(Action::TokenChunk(text));
    }
    let _ = tx.send(Action::StreamEnd);
    Ok(())
}
```

- 每收到一段就发一个 `TokenChunk` action。
- 主循环把它追加到 model 的"当前回复缓冲区"。
- view 渲染时显示完整内容；用户能"看见 token 一个个流出来"。

第 16 章 Claude 客户端会写一个完整的版本。

## 11.6 取消（cancellation）

异步任务最容易出问题的就是"任务还没完，但用户已经不需要了"。Tokio 的标准做法是 [`tokio_util::sync::CancellationToken`](https://docs.rs/tokio-util/latest/tokio_util/sync/struct.CancellationToken.html)：

```rust
use tokio_util::sync::CancellationToken;

let cancel = CancellationToken::new();
let token = cancel.clone();
tokio::spawn(async move {
    tokio::select! {
        _ = token.cancelled() => { /* 被取消 */ }
        result = long_running() => { /* 正常完成 */ }
    }
});

// 用户按 Esc 时:
cancel.cancel();
```

或者保留 `JoinHandle` 调 `.abort()`，但 `CancellationToken` 更优雅、可被多个 await 点感知。

## 11.7 共享状态：`Arc<Mutex<...>>` vs Actor 模式

**新手最常见的反模式**：把 App 状态包成 `Arc<Mutex<AppState>>`，让所有任务都直接 lock 一下改它。

不要这么做。它会把你拽回多线程的所有问题（死锁、丢更新、可见性）。坚持**单线程主循环 + 通过消息更新 model** 的模式：

- 主循环独占地持有 `model`。
- 异步任务只负责"做某件事，做完发个 Action"。
- 任何"看上去要共享状态"的需求都改写成 Action。

这就是经典的 actor 模型，也是 Elm Architecture 在异步 Rust 里的自然形态。

## 11.8 Channel 选型

| Channel                                 | 适用场景                                  |
| --------------------------------------- | ----------------------------------------- |
| `tokio::sync::mpsc::unbounded_channel`   | 多生产者一消费者，无背压（最常见）         |
| `tokio::sync::mpsc::channel(N)`         | 同上但有界，背压控流                       |
| `tokio::sync::broadcast`                | 一对多广播（多页签都要听同一事件）         |
| `tokio::sync::watch`                    | "最新值"语义，订阅者只关心当前值           |
| `tokio::sync::oneshot`                  | 一次性结果（"请求-响应"配对）              |

TUI 主循环最常用的是 `mpsc::unbounded_channel::<Action>()`。

## 11.9 别忘了：日志要写文件

异步引入更多东西并发，调试需求陡增。把 `tracing` 写到文件而不是 stdout（否则会破坏画面）。配置见附录 B。

## 11.10 本章小结

- 用 crossterm 的 `EventStream` 把事件变成 async stream。
- 用 `tokio::sync::mpsc::UnboundedSender<Action>` 作为统一的消息通道。
- 主循环 = `while let Some(action) = action_rx.recv().await`。
- 后台任务（网络、流、定时器）独立 `tokio::spawn`，结果通过 channel 回到主循环。
- 用 `CancellationToken` 取消、用 channel 通信，不要共享可变状态。

## 练习

1. 把上面的 fetch_joke 改造成"按 r 取消上次请求并发起新请求"。提示：保留一个 `Option<CancellationToken>` 在 model 里。
2. 写一个"心跳监视器"：每秒发一个 HEAD 请求，若 5 秒内全部成功则状态条显示绿色 OK，否则红色 FAIL。
3. 阅读 [ratatui-async-template](https://github.com/ratatui-org/ratatui-async-template)，对照本章代码理解它如何用同样的思路构建生产级骨架。
