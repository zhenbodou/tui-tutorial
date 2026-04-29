# 第 9 章 事件处理：键盘、鼠标与窗口尺寸

TUI 程序的"灵魂"是事件循环。这一章我们把 crossterm 的 `Event` 翻一遍，并讨论几个常见陷阱。

## 9.1 Event 枚举一览

```rust
pub enum Event {
    FocusGained,
    FocusLost,
    Key(KeyEvent),
    Mouse(MouseEvent),
    Paste(String),
    Resize(u16, u16),
}
```

来自 `crossterm::event`。常用：

- `Key(KeyEvent)` —— 用户按键。
- `Resize(width, height)` —— 终端尺寸变化。
- `Mouse(MouseEvent)` —— 鼠标点击 / 滚动（需要先开启）。
- `Paste(String)` —— 终端"括号粘贴模式"下的整段粘贴（需要先开启）。
- `FocusGained / FocusLost` —— 焦点变化（终端模拟器支持时）。

## 9.2 KeyEvent 解剖

```rust
pub struct KeyEvent {
    pub code:      KeyCode,
    pub modifiers: KeyModifiers,
    pub kind:      KeyEventKind,  // Press / Release / Repeat
    pub state:     KeyEventState,
}
```

### 9.2.1 KeyCode

最常用的几个：

- `KeyCode::Char(c)`：普通字符
- `KeyCode::Enter`、`Tab`、`BackTab`、`Backspace`、`Esc`
- `KeyCode::Up / Down / Left / Right`
- `KeyCode::PageUp / PageDown / Home / End`
- `KeyCode::F(u8)`：F1–F12
- `KeyCode::Delete / Insert`

### 9.2.2 KeyModifiers

Ctrl / Alt / Shift 是位标志：

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

match (key.code, key.modifiers) {
    (KeyCode::Char('c'), KeyModifiers::CONTROL) => app.quit(),
    (KeyCode::Char('q'), _)                     => app.quit(),
    _ => {}
}
```

⚠️ 注意大小写：当用户按下 `Shift+a` 时，KeyCode 已经是 `Char('A')`，`modifiers` 还是 `SHIFT`。所以匹配 `'A'` 通常不需要再判断 SHIFT。

### 9.2.3 KeyEventKind

```rust
pub enum KeyEventKind {
    Press, Repeat, Release,
}
```

**Windows 上，crossterm 默认会同时上报 `Press` 和 `Release`，导致你的事件处理被触发两次。**所以建议在事件入口统一过滤：

```rust
if key.kind != KeyEventKind::Press {
    return;
}
```

## 9.3 鼠标事件

要拿鼠标事件，先在初始化时开启：

```rust
use crossterm::event::{EnableMouseCapture, DisableMouseCapture};

execute!(stdout(), EnableMouseCapture)?;
// 退出时
execute!(stdout(), DisableMouseCapture)?;
```

事件结构：

```rust
pub struct MouseEvent {
    pub kind:      MouseEventKind,
    pub column:    u16,
    pub row:       u16,
    pub modifiers: KeyModifiers,
}

pub enum MouseEventKind {
    Down(MouseButton),
    Up(MouseButton),
    Drag(MouseButton),
    Moved,
    ScrollUp, ScrollDown,
    ScrollLeft, ScrollRight,
}
```

注意：

- 启用鼠标捕获后**用户复制选区会变得困难**——大多数终端模拟器需要按住 `Option/Alt/Shift` 才能选中。这是用户体验上的取舍，按需开启。
- 列、行从 0 开始计数。

## 9.4 粘贴事件（bracketed paste）

```rust
use crossterm::event::{EnableBracketedPaste, DisableBracketedPaste};

execute!(stdout(), EnableBracketedPaste)?;
```

之后用户粘贴一大段文字时会得到一次 `Event::Paste(String)`，而不是几百个 `Char` 事件。对实现文本框、聊天输入是必备的。

## 9.5 主循环模式

### 9.5.1 阻塞读取（最简单）

```rust
loop {
    terminal.draw(|f| app.ui(f))?;
    if let Event::Key(k) = event::read()? {
        app.handle_key(k);
    }
    if app.should_quit { break; }
}
```

- 优点：简单。
- 缺点：没事件就不刷新画面。不适合需要"周期更新"的应用。

### 9.5.2 poll + tick（推荐）

```rust
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_millis(100);

let mut last_tick = Instant::now();
loop {
    terminal.draw(|f| app.ui(f))?;
    let timeout = TICK.saturating_sub(last_tick.elapsed());
    if event::poll(timeout)? {
        match event::read()? {
            Event::Key(k)      => app.handle_key(k),
            Event::Mouse(m)    => app.handle_mouse(m),
            Event::Resize(_,_) => {} // 下次 draw 自然处理
            Event::Paste(s)    => app.handle_paste(s),
            _ => {}
        }
    }
    if last_tick.elapsed() >= TICK {
        app.on_tick();
        last_tick = Instant::now();
    }
    if app.should_quit { break; }
}
```

- 没事件 → 100ms 后醒来，调 `on_tick()` 做更新。
- 有事件 → 立即响应。

这是同步 TUI 的事实标准模板。

### 9.5.3 异步 channel（高级）

后面第 11 章会详细讲。这里先有个印象：一个独立线程负责把 crossterm 事件投递到 mpsc channel，主循环 select 这个 channel + 一个 tick channel + 任意数量的"业务事件" channel。

## 9.6 设计输入处理：状态机思维

随着应用变复杂，"什么键做什么"不能只靠一连串 `match`。我会推荐这样：

1. **按"模式"分发**：浏览模式（normal）、输入模式（insert）、命令模式（command）。
2. 每个模式有自己的 `handle_key`：

```rust
enum Mode { Normal, Insert, Command }

impl App {
    fn handle_key(&mut self, key: KeyEvent) {
        if key.kind != KeyEventKind::Press { return; }
        match self.mode {
            Mode::Normal  => self.handle_key_normal(key),
            Mode::Insert  => self.handle_key_insert(key),
            Mode::Command => self.handle_key_command(key),
        }
    }
}
```

vim、helix、nvim 都用类似模式。它让"按键意义随上下文改变"变得清晰。

## 9.7 文本输入怎么做？

自己处理 `KeyCode::Char`、`Backspace`、方向键、Home/End、`Ctrl+W` 删除单词……是体力活。社区有现成 crate：

- [`tui-input`](https://crates.io/crates/tui-input)：单行文本输入框，API 紧凑。
- [`tui-textarea`](https://crates.io/crates/tui-textarea)：多行文本编辑器，支持复制粘贴、撤销重做。

简单使用 `tui-input` 的样子：

```rust
use tui_input::backend::crossterm::EventHandler;
use tui_input::Input;

let mut input = Input::default();

// 把 KeyEvent 直接喂给它
input.handle_event(&Event::Key(key));

// 渲染：
let para = Paragraph::new(input.value())
    .block(Block::bordered().title(" 输入 "));
frame.render_widget(para, area);

// 让光标显示在文本末尾的正确位置
let scroll = input.visual_scroll(area.width as usize - 2); // 减 2 是边框宽度
frame.set_cursor_position((
    area.x + 1 + (input.visual_cursor() as u16).saturating_sub(scroll as u16),
    area.y + 1,
));
```

第 16 章实战（Claude TUI 客户端）会大量用到 `tui-textarea`。

## 9.8 跨平台坑

- **Windows + cmd.exe**：crossterm 在新版本 Windows Terminal 里行为基本和 Unix 一致，但在老 cmd 里 KeyEventKind 可能只有 Press。
- **macOS Terminal**：默认不会发 Alt 修饰键——把 Alt 当成 ESC 前缀。建议使用 iTerm2 或 Alacritty，并在终端设置里开启"Use Option as Meta key"。
- **SSH 远程**：注意 TERM 环境变量。`TERM=xterm-256color` 是常见值。如果用户的 TERM 设错（如 `dumb`），24-bit 颜色可能不显示。

## 9.9 调试事件

打印事件最简单的方法是写到文件（不能直接 println，否则破坏 TUI 画面）：

```rust
use std::fs::OpenOptions;
use std::io::Write;

fn debug_log(msg: impl AsRef<str>) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open("tui.log") {
        let _ = writeln!(f, "{}", msg.as_ref());
    }
}

// 在事件循环里：
debug_log(format!("event = {:?}", ev));
```

然后开第二个终端 `tail -f tui.log`。或者用 `tracing` + `tracing-appender`，附录 B 会讲。

## 9.10 本章小结

- crossterm 的 `Event` 覆盖键盘、鼠标、粘贴、resize、焦点。
- 主循环用 `poll(timeout) + tick` 模式既能响应快又能定时刷新。
- Windows 上一定要过滤 `KeyEventKind != Press`。
- 鼠标和粘贴事件要先 `Enable...Capture` / `EnableBracketedPaste`。
- 输入框直接用 `tui-input` / `tui-textarea` 不要重新发明轮子。

## 练习

1. 把一个 List demo 改成支持鼠标滚轮上下滚动选中项。
2. 实现"两次按下 q 才退出"的逻辑：第一次按 q 时显示提示"再按一次退出"，1.5 秒内再按一次才真正退出。
3. 阅读 `tui-textarea` 的文档，写一个最小的"多行文本编辑器"，按 Ctrl+S 把内容保存到文件。
