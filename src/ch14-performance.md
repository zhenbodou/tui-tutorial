# 第 14 章 性能优化与最佳实践

终端界面"看起来"无足轻重——80×24 才 1920 个格子，能慢到哪去？然而一旦你做下面任何一种应用：

- 进程监视器（每秒刷新数千行）
- 日志尾随（每秒上千条新增）
- 流式 AI 响应（每秒几十次重绘）
- 全屏 markdown 预览（处理大文件）

你会迅速碰到帧率掉到个位数、CPU 飙到 100% 之类的问题。本章列出常见问题和应对手段。

## 14.1 衡量先于优化

不要靠"感觉"。先开个简单基准：

```rust
use std::time::Instant;
let t0 = Instant::now();
terminal.draw(|f| app.view(f))?;
let elapsed = t0.elapsed();
tracing::trace!(?elapsed, "draw");
```

或者用 criterion（上一章）。在性能问题面前，"测量数据 > 直觉"。

## 14.2 控制重绘频率

最常见的性能 bug 是：**每个事件都触发 full redraw**。鼠标移动、键盘 repeat、tick 都重绘 — 一秒内可能有上百次。解决：

### 14.2.1 节流（throttle）

```rust
const TARGET_FPS: u64 = 30;
let frame_budget = Duration::from_millis(1000 / TARGET_FPS);
let mut last_draw = Instant::now();

loop {
    handle_events(...);
    if last_draw.elapsed() >= frame_budget {
        terminal.draw(|f| app.view(f))?;
        last_draw = Instant::now();
    }
}
```

### 14.2.2 dirty flag

```rust
struct App {
    needs_redraw: bool,
    ...
}

// 任何改 model 的地方设为 true
self.needs_redraw = true;

// 主循环
if self.needs_redraw {
    terminal.draw(|f| self.view(f))?;
    self.needs_redraw = false;
}
```

dirty flag + 节流双管齐下最稳。

## 14.3 减少分配

每帧重新构造 widget 是 Ratatui 的范式，但**不是每帧都要新分配 Vec / String**。

### 14.3.1 缓存可派生数据

例：log 列表里如果你每帧都做 `lines.iter().filter(...).cloned().collect()`，浪费很大。

```rust
struct LogPanel {
    lines:    Vec<String>,
    filter:   String,
    cache:    Vec<usize>, // 缓存通过 filter 的下标
    cache_dirty: bool,
}

impl LogPanel {
    fn rebuild_cache_if_dirty(&mut self) {
        if !self.cache_dirty { return; }
        self.cache.clear();
        for (i, line) in self.lines.iter().enumerate() {
            if self.filter.is_empty() || line.contains(&self.filter) {
                self.cache.push(i);
            }
        }
        self.cache_dirty = false;
    }
}
```

### 14.3.2 用 `&str` 而不是 `String`

Ratatui 的文本类型大多接受 `Cow<'_, str>` 或 `&str`：

```rust
Paragraph::new(self.title.as_str()) // 不要 self.title.clone()
```

### 14.3.3 重用 Buffer

如果你做自定义渲染，避免每帧重建临时 buffer，重用一份 `Buffer`：

```rust
struct App { scratch: Buffer, ... }
```

但绝大多数应用根本到不了这个层级，先把上面两条做好。

## 14.4 List / Table 的滚动效率

当列表有 10 万行时，**不要每帧都 collect 全部 ListItem**。`List` 的渲染本来就只显示可见区域，但**构造 widget 的过程**还是会 O(N)。

技巧：

- 维护一个 `visible_window: Range<usize>`，渲染前只取这一段做 `ListItem`。
- 滚动到边缘时调整 window。
- 这种"虚拟列表"思路在大规模数据时差距巨大。

## 14.5 异步任务的 backpressure

按 `Action::DataReceived` 这种消息每秒可能上千条（流式输出一个 token 一条 action）。如果主循环每条都触发一次 `terminal.draw`，CPU 会爆掉。

应对：

- 用 **batch**：在主循环里 `recv_many` 把通道里所有等候的 action 都拿出来，一次性 update model，最后只 draw 一次。

```rust
let mut buf = Vec::with_capacity(64);
loop {
    let n = action_rx.recv_many(&mut buf, 64).await;
    if n == 0 { break; }
    for action in buf.drain(..) {
        update(&mut model, action);
    }
    terminal.draw(|f| view(&model, f))?;
}
```

- 或者引入"协调器" tick：流任务只更新 model 不触发 render，render 由独立的 60fps tick 触发。

## 14.6 Widget 选择上的性能差异

- `Paragraph` 内部对 wrap 做计算；遇大段文本时如果不需要换行，关掉 `.wrap(...)`。
- `List`/`Table` 在大量 row 时比 N 个 `Paragraph` 快得多。
- `Canvas` 的 Braille marker 渲染较重，在不需要"高分辨率"时用 Block / Dot marker 更轻。
- 自定义 widget 直接 `buf[(x,y)].set_char(...)` 比层层 widget 快。

## 14.7 终端写入开销

- 每次 `terminal.draw` 内部只写"变化的格子"——这是双缓冲的功劳。
- 但是**远程 SSH 时**，转义字节走网络，吞吐受限。这是为什么远程上 helix / nvim 会有延迟感。
- 缓解：节流；减小可见窗口；避免重度颜色变化（每个格子都换色会让 SGR 序列变长）。

## 14.8 Drop 大对象不要在 hot path

如果你的 App 持有几个大 Vec 或 HashMap，删除它们的成本可能超过帧预算。技巧：

- 把"清空"延后到 idle 时刻。
- 或者把待删数据丢给独立线程去 drop（`tokio::task::spawn_blocking(move || drop(big))`）。

## 14.9 一些工程上的最佳实践

- **不要把日志写到 stdout / stderr**——会污染 TUI 画面。永远输出到文件。
- **不要在事件循环里调用阻塞 IO**——用 `tokio::spawn` + 消息回流。
- **早期就装 panic hook**，否则 debug 时崩在终端里，看不到 backtrace。
- **每个长任务都要支持取消**——`CancellationToken` 或 `select!` + `Cmd::Cancel`。
- **配置文件改了热重载** 是高级感的细节，可用 `notify` crate 监视文件。
- **优先支持键盘**，鼠标是锦上添花，且会影响用户复制选区。
- **永远准备一个"帮助页面"**：用户进来不知道按啥，按 `?` 弹出。

## 14.10 一份"健康自检" checklist

写完一个 TUI 项目，对照这个表评估：

- [ ] 启动时干净进入 alt screen + raw mode；退出时干净恢复。
- [ ] panic 时终端能恢复；可以 ctrl-c 强退。
- [ ] resize 后画面不错位。
- [ ] 5 分钟空闲 CPU < 1%；活跃使用 CPU < 20%。
- [ ] 网络断开 / API 报错时有可见错误，不卡死。
- [ ] 长 list / 长文本不会让 fps 掉。
- [ ] 至少有"帮助"和"快捷键"两类提示。
- [ ] 所有快捷键在不同模式下没有冲突。
- [ ] 关键状态变更用 tracing 有日志。
- [ ] 至少有 update 函数 + 一两个组件的单元测试。

## 14.11 本章小结

- 优化前先测量：用 tracing / criterion 找瓶颈。
- 控制重绘：节流 + dirty flag。
- 减少每帧分配：借用、缓存、重用。
- 异步消息要做 backpressure（batch / 节流）。
- 工程实践：日志写文件、panic hook、取消、健康自检。

恭喜——你现在已经具备做生产级 TUI 的能力。下面进入实战篇，把所有知识串成两个完整项目。

## 练习

1. 给第 12 章的 `LogPanel` 实现"虚拟列表"：每帧只构造可见行 + 上下各 50 行的 ListItem。
2. 把示例聊天程序的"流式响应"实现为 batch + 节流，测试 fps 改善。
3. 写一个 health check：每秒打印当前 model 大小、上一帧渲染耗时到日志文件。
