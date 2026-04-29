# 第 4 章 环境搭建与第一个 Ratatui 程序

本章我们终于要写第一个 Ratatui 程序了。读完这一章你将拥有：

- 一个能正确启动 / 退出的 Ratatui 项目骨架。
- 一个**能按方向键移动光标位置、按 q 退出的计数器小程序**。
- 一套你可以放心抄到所有后续项目的"安全启动 / 退出"模板。

## 4.1 准备工作

### 4.1.1 安装 Rust

如果你还没装 Rust：

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

确认一下版本（建议 1.75 或更高）：

```bash
rustc --version
cargo --version
```

### 4.1.2 创建项目

```bash
cargo new hello_ratatui
cd hello_ratatui
```

打开 `Cargo.toml`，加上依赖：

```toml
[package]
name = "hello_ratatui"
version = "0.1.0"
edition = "2021"

[dependencies]
ratatui   = "0.29"
crossterm = "0.28"
color-eyre = "0.6"   # 让 panic / 错误更友好
```

`color-eyre` 不是必须的，但加上去几乎没有成本，并且能在 TUI 崩溃时给出整洁的错误报告，强烈推荐。

## 4.2 第一个程序：Hello Ratatui

我们先写最最最小的版本，再一步步加功能。

### 4.2.1 启动 / 退出脚手架

```rust
// src/main.rs
use std::io::{self, stdout};

use crossterm::{
    event::{self, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{prelude::*, widgets::*};

fn main() -> io::Result<()> {
    // 1. 准备终端
    enable_raw_mode()?;
    execute!(stdout(), EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout()))?;

    // 2. 进入应用主循环
    let result = run_app(&mut terminal);

    // 3. 还原终端
    disable_raw_mode()?;
    execute!(stdout(), LeaveAlternateScreen)?;

    result
}

fn run_app<B: Backend>(terminal: &mut Terminal<B>) -> io::Result<()> {
    loop {
        // 绘制一帧
        terminal.draw(|frame| {
            let area = frame.area();
            let block = Block::bordered().title(" Hello, Ratatui! ");
            let para = Paragraph::new("按 q 退出").block(block);
            frame.render_widget(para, area);
        })?;

        // 处理输入
        if let Event::Key(key) = event::read()? {
            if key.code == KeyCode::Char('q') {
                return Ok(());
            }
        }
    }
}
```

`cargo run`，你会看到一个有边框、标题为" Hello, Ratatui! "、内容是"按 q 退出"的全屏窗口。按 `q` 干净退出。

### 4.2.2 对每一行做一次解剖

```rust
enable_raw_mode()?;
```

把终端切到原始模式，按键不再回显、不缓冲（参见第 2 章）。

```rust
execute!(stdout(), EnterAlternateScreen)?;
```

进入备用屏。`execute!` 是 crossterm 提供的宏，等价于先 `queue!` 再 `flush`，发送一组命令到 stdout。

```rust
let mut terminal = Terminal::new(CrosstermBackend::new(stdout()))?;
```

这一行包含了 Ratatui 的核心数据结构：

- `CrosstermBackend` 是 Ratatui 提供的、基于 crossterm 的后端实现，负责具体的写入。
- `Terminal` 是 Ratatui 的核心句柄，内部持有**两份 buffer**（"上一帧"和"当前帧"），渲染时只把变化的格子写到终端，避免闪烁。

```rust
terminal.draw(|frame| { ... })?;
```

`draw` 接收一个闭包，闭包的参数 `frame` 就是"当前帧"。我们在闭包里调用 `frame.render_widget(...)` 描述这一帧的内容。退出闭包后 Ratatui 会做差异比较并写入终端。

```rust
let block = Block::bordered().title(" Hello, Ratatui! ");
let para = Paragraph::new("按 q 退出").block(block);
frame.render_widget(para, area);
```

- `Block` 是一个"装饰性容器"，提供边框和标题。
- `Paragraph` 是一个文本 widget，可以装一个 `Block` 作为外框。
- `render_widget(widget, area)` 让 widget 在指定区域里画出来。`area` 这里是整块屏幕。

### 4.2.3 必须强调的安全退出

上面代码有一个**严重隐患**：如果 `run_app` 中间 panic，`disable_raw_mode` 永远不会被调用，用户的终端就处于"按键不回显 + 备用屏"的奇怪状态。生产代码里我们要保证**无论如何都能恢复终端**。

### 4.2.4 用 RAII + panic hook 做兜底

```rust
use std::{io::{self, stdout}, panic};

use crossterm::{
    event::{self, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{prelude::*, widgets::*};

fn init_terminal() -> io::Result<Terminal<CrosstermBackend<io::Stdout>>> {
    enable_raw_mode()?;
    execute!(stdout(), EnterAlternateScreen)?;
    Terminal::new(CrosstermBackend::new(stdout()))
}

fn restore_terminal() -> io::Result<()> {
    disable_raw_mode()?;
    execute!(stdout(), LeaveAlternateScreen)?;
    Ok(())
}

fn install_panic_hook() {
    let original_hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let _ = restore_terminal();
        original_hook(info);
    }));
}

fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;
    install_panic_hook();

    let mut terminal = init_terminal()?;
    let result = run_app(&mut terminal);
    restore_terminal()?;
    result.map_err(Into::into)
}

fn run_app<B: Backend>(terminal: &mut Terminal<B>) -> io::Result<()> {
    loop {
        terminal.draw(ui)?;
        if let Event::Key(key) = event::read()? {
            if key.code == KeyCode::Char('q') {
                return Ok(());
            }
        }
    }
}

fn ui(frame: &mut Frame) {
    let block = Block::bordered().title(" Hello, Ratatui! ");
    let para = Paragraph::new("按 q 退出").block(block);
    frame.render_widget(para, frame.area());
}
```

主要变化：

- 我们**包装了** `init_terminal` / `restore_terminal`。
- `install_panic_hook` 在 panic 时先恢复终端、再调用默认 hook（这样错误堆栈才看得见）。
- 主函数返回 `color_eyre::Result`，崩溃时输出彩色堆栈。

> ⚠️ **如果你只记一件事**：每写一个 TUI 项目，第一件事就是**复制这套启动 / 退出脚手架**。把它当作样板代码。

## 4.3 把它变成一个有交互的小程序

让我们扩展为一个**带计数器和光标位置**的 demo：

```rust
use std::{io::{self, stdout}, panic};

use crossterm::{
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{prelude::*, widgets::*};

#[derive(Default)]
struct App {
    counter: i32,
    cursor: (u16, u16),
    should_quit: bool,
}

impl App {
    fn handle_key(&mut self, key: KeyEvent) {
        // 只处理"按下"事件，避免 Windows 上一次按键产生 "Press" + "Release" 两个事件
        if key.kind != KeyEventKind::Press {
            return;
        }
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => self.should_quit = true,
            KeyCode::Char('+') | KeyCode::Char('=') => self.counter += 1,
            KeyCode::Char('-') => self.counter -= 1,
            KeyCode::Up    => self.cursor.1 = self.cursor.1.saturating_sub(1),
            KeyCode::Down  => self.cursor.1 = self.cursor.1.saturating_add(1),
            KeyCode::Left  => self.cursor.0 = self.cursor.0.saturating_sub(1),
            KeyCode::Right => self.cursor.0 = self.cursor.0.saturating_add(1),
            _ => {}
        }
    }

    fn ui(&self, frame: &mut Frame) {
        let area = frame.area();

        // 顶部一段说明
        let help = Paragraph::new(
            "  +/- 增减计数器  |  方向键移动光标  |  q 退出"
        )
        .style(Style::new().fg(Color::Gray))
        .block(Block::bordered().title(" 帮助 "));

        // 中间显示状态
        let status = Paragraph::new(format!(
            "计数器 = {}\n光标 = ({}, {})",
            self.counter, self.cursor.0, self.cursor.1
        ))
        .style(Style::new().fg(Color::Cyan))
        .block(Block::bordered().title(" 状态 "));

        let layout = Layout::vertical([
            Constraint::Length(3),
            Constraint::Min(0),
        ])
        .split(area);

        frame.render_widget(help, layout[0]);
        frame.render_widget(status, layout[1]);

        // 在状态区里画一个 '@' 表示光标
        // saturating_add 防止越界
        let inner = layout[1].inner(Margin::new(1, 1));
        let x = inner.x.saturating_add(self.cursor.0).min(inner.right().saturating_sub(1));
        let y = inner.y.saturating_add(self.cursor.1).min(inner.bottom().saturating_sub(1));
        frame.buffer_mut()[(x, y)].set_symbol("@").set_fg(Color::Yellow);
    }
}

fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;
    install_panic_hook();

    let mut terminal = init_terminal()?;
    let mut app = App::default();
    let result = run(&mut terminal, &mut app);
    restore_terminal()?;
    result.map_err(Into::into)
}

fn run<B: Backend>(terminal: &mut Terminal<B>, app: &mut App) -> io::Result<()> {
    while !app.should_quit {
        terminal.draw(|f| app.ui(f))?;
        if let Event::Key(key) = event::read()? {
            app.handle_key(key);
        }
    }
    Ok(())
}

// init_terminal / restore_terminal / install_panic_hook 同上
# fn init_terminal() -> io::Result<Terminal<CrosstermBackend<io::Stdout>>> { unimplemented!() }
# fn restore_terminal() -> io::Result<()> { unimplemented!() }
# fn install_panic_hook() {}
```

跑起来后，你应该能看到一个上下分块的 TUI：上面是帮助说明，下面是一个带光标 `@` 的状态区，可以用方向键移动 `@`，用 `+`/`-` 修改计数器。这是我们第一次接触 Ratatui 的：

- **结构体作为应用状态（App）**——这是后续所有项目的基础形态。
- **Layout + Constraint**——把屏幕分成多块，下一章会专门讲。
- **frame.buffer_mut()**——直接操纵当前帧的字符 buffer，可以做精细的逐 cell 渲染。

## 4.4 帧率与 CPU 占用

上面的写法有一个微小问题：`event::read()` 是阻塞的。如果你后面要在屏幕上显示"实时时钟"，没人按键它就不会重绘。一个更通用的主循环长这样：

```rust
use std::time::{Duration, Instant};

const TICK_RATE: Duration = Duration::from_millis(250);

fn run<B: Backend>(terminal: &mut Terminal<B>, app: &mut App) -> io::Result<()> {
    let mut last_tick = Instant::now();
    while !app.should_quit {
        terminal.draw(|f| app.ui(f))?;

        let timeout = TICK_RATE.saturating_sub(last_tick.elapsed());
        if event::poll(timeout)? {
            if let Event::Key(key) = event::read()? {
                app.handle_key(key);
            }
        }
        if last_tick.elapsed() >= TICK_RATE {
            // 这里可以做"周期性更新"的工作，例如刷新进程列表
            last_tick = Instant::now();
        }
    }
    Ok(())
}
```

`event::poll(timeout)` 会等到有事件 **或者** 超时才返回，之后我们就可以重绘。这相当于把"显示频率"和"事件响应"解耦——**事件来得快**就立刻重绘，**没事件**也至多 250ms 重绘一次。

异步章节会用 `tokio` channel 把这个模型再升级一次。

## 4.5 跑通 = 你已经迈过最高的门槛

如果你这一章的代码能跑、能交互、能干净退出，那么恭喜——你已经掌握了 Ratatui 应用的**基本骨架**。后续所有章节都是在这个骨架上"加内容"。

## 4.6 本章小结

- Ratatui 应用的标配启动顺序：`enable_raw_mode` → `EnterAlternateScreen` → 创建 `Terminal`。
- 主循环：`terminal.draw(|f| app.ui(f))` + 事件处理 + 退出标志。
- 永远要装 panic hook 兜底，否则崩溃时终端会变得很奇怪。
- 用 `event::poll(timeout)` + tick 机制可以让画面周期性刷新。

## 练习

1. 在示例的"帮助"块上加一个第三行，提示"按 r 重置计数器"。然后实现 `r` 键将 `counter` 重置为 0。
2. 把 `enable_raw_mode/EnterAlternateScreen/LeaveAlternateScreen` 包到一个 `Tui` 结构体里，给它实现 `Drop`，让它析构时自动恢复终端。比较一下这种写法和函数式写法的优劣。
3. 让 `@` 光标的颜色每次按下空格时在 `Yellow / Magenta / Green` 中切换。
