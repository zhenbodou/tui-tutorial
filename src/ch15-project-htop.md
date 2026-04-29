# 第 15 章 实战项目一：仿 htop 的任务管理器

> 📁 **完整可编译源码**：`projects/mini-top/`
>
> ```bash
> cd projects
> cargo run -p mini-top
> ```
>
> 本章正文里的代码片段就是从该目录抽取出来的。如果你想直接读代码、跑起来、再回头看叙述，
> 也是完全可以的。

终于到第一个实战项目了！我们要做的是一个简化版 htop / btop——一个能实时显示系统进程、CPU、内存信息的 TUI。本章会**完整地从零到能跑**走一遍，带你把前面 14 章的知识拼起来。

> 项目代号：**`mini-top`**
>
> 项目大致界面如下：
>
> ```text
> ┌ MiniTop ────────────────────────────────────────────────────┐
> │ CPU  ▆▆▆▆▆▆▂▁▁▁▂▂▃▆▆▆ 31%   Mem ▇▇▇▇▇▇▇▇▇▆▆▆▆▆ 64% (10.3G)  │
> ├────────────────────────────────────────────────────────────┤
> │   PID    USER     %CPU   %MEM  COMMAND                      │
> │ ▶ 12345  alice    18.3   5.4   firefox                       │
> │   12399  alice    12.1   2.1   code                          │
> │   12012  root      4.3   0.6   systemd                       │
> │ ...                                                          │
> ├────────────────────────────────────────────────────────────┤
> │ ↑↓ 选中  k 杀进程  / 搜索  s 排序  q 退出                     │
> └────────────────────────────────────────────────────────────┘
> ```

## 15.1 项目结构

```text
mini-top/
├── Cargo.toml
└── src/
    ├── main.rs
    ├── tui.rs
    ├── app.rs
    ├── theme.rs
    ├── widgets/
    │   ├── mod.rs
    │   ├── header.rs        // 顶部 CPU / Mem 概览
    │   └── proc_table.rs    // 进程表
    └── system.rs            // 调用 sysinfo 抓数据
```

## 15.2 Cargo.toml

```toml
[package]
name = "mini-top"
version = "0.1.0"
edition = "2021"

[dependencies]
ratatui      = "0.29"
crossterm    = { version = "0.28", features = ["event-stream"] }
tokio        = { version = "1.40", features = ["full"] }
futures      = "0.3"
color-eyre   = "0.6"
sysinfo      = "0.33"
unicode-width = "0.2"
tracing      = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
tracing-appender = "0.2"
```

## 15.3 system.rs：抓取系统信息

我们用 [`sysinfo`](https://crates.io/crates/sysinfo)——跨平台的系统信息查询库：

```rust
// src/system.rs
use sysinfo::{ProcessesToUpdate, System};
use std::time::Instant;

pub struct ProcInfo {
    pub pid:    u32,
    pub user:   String,
    pub cpu:    f32,
    pub mem:    u64,    // bytes
    pub mem_percent: f32,
    pub command: String,
}

pub struct Sample {
    pub cpu_global: f32,            // 0..100
    pub mem_used:   u64,
    pub mem_total:  u64,
    pub processes:  Vec<ProcInfo>,
    pub captured_at: Instant,
}

pub struct Sampler {
    sys: System,
}

impl Sampler {
    pub fn new() -> Self {
        let mut sys = System::new_all();
        sys.refresh_all();
        Self { sys }
    }

    pub fn sample(&mut self) -> Sample {
        self.sys.refresh_cpu_all();
        self.sys.refresh_memory();
        self.sys.refresh_processes(ProcessesToUpdate::All, true);

        let cpu_global = self.sys.global_cpu_usage();
        let mem_total  = self.sys.total_memory();
        let mem_used   = self.sys.used_memory();

        let mut procs: Vec<ProcInfo> = self.sys.processes().iter().map(|(pid, p)| {
            let mem = p.memory();
            ProcInfo {
                pid: pid.as_u32(),
                user: p.user_id().map(|u| u.to_string()).unwrap_or_default(),
                cpu: p.cpu_usage(),
                mem,
                mem_percent: if mem_total > 0 { mem as f32 / mem_total as f32 * 100.0 } else { 0.0 },
                command: p.name().to_string_lossy().to_string(),
            }
        }).collect();

        // 默认按 CPU 倒序
        procs.sort_by(|a, b| b.cpu.partial_cmp(&a.cpu).unwrap_or(std::cmp::Ordering::Equal));

        Sample {
            cpu_global, mem_total, mem_used, processes: procs, captured_at: Instant::now(),
        }
    }
}
```

**sysinfo 关键点**：

- `refresh_cpu_all` / `refresh_memory` / `refresh_processes` 必须分别调用，没有"refresh everything"宏方法。
- `global_cpu_usage()` 是系统总 CPU 利用率（百分比）。
- `Process::cpu_usage()` 单位是 % 但**会超过 100%**——多核进程能 200% / 400% / ...
- `Process::memory()` 单位是 bytes（旧版本是 KB，注意你 lock 的版本）。

## 15.4 theme.rs

```rust
// src/theme.rs
use ratatui::style::{Color, Style};

pub struct Theme {
    pub fg:      Color,
    pub bg:      Color,
    pub border:  Color,
    pub accent:  Color,
    pub ok:      Color,
    pub warn:    Color,
    pub bad:     Color,
}

impl Theme {
    pub const fn dark() -> Self {
        Self {
            fg: Color::Reset, bg: Color::Reset,
            border: Color::DarkGray,
            accent: Color::Cyan,
            ok: Color::Green, warn: Color::Yellow, bad: Color::Red,
        }
    }
    pub fn block(&self) -> Style { Style::default().fg(self.border) }
    pub fn title(&self) -> Style { Style::default().fg(self.accent).add_modifier(ratatui::style::Modifier::BOLD) }
    pub fn selected(&self) -> Style { Style::default().bg(self.accent).fg(Color::Black) }
    pub fn cpu_color(&self, p: f32) -> Color {
        if p < 50.0 { self.ok } else if p < 80.0 { self.warn } else { self.bad }
    }
}
```

## 15.5 widgets/header.rs：CPU + Mem 概览

```rust
// src/widgets/header.rs
use ratatui::{prelude::*, widgets::*};
use std::collections::VecDeque;

pub struct HeaderState {
    pub cpu_history: VecDeque<u64>,  // 0..=100
    pub mem_history: VecDeque<u64>,
    pub max_points: usize,
}

impl HeaderState {
    pub fn new(max_points: usize) -> Self {
        Self {
            cpu_history: VecDeque::with_capacity(max_points),
            mem_history: VecDeque::with_capacity(max_points),
            max_points,
        }
    }
    pub fn push(&mut self, cpu: f32, mem: f32) {
        if self.cpu_history.len() >= self.max_points { self.cpu_history.pop_front(); }
        if self.mem_history.len() >= self.max_points { self.mem_history.pop_front(); }
        self.cpu_history.push_back(cpu.clamp(0.0, 100.0) as u64);
        self.mem_history.push_back(mem.clamp(0.0, 100.0) as u64);
    }
}

pub fn render(
    frame: &mut Frame, area: Rect,
    state: &HeaderState,
    cpu: f32, mem_used: u64, mem_total: u64,
    theme: &crate::theme::Theme,
) {
    let block = Block::bordered().title(Line::from(" MiniTop ").style(theme.title()))
        .style(theme.block());
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [cpu_area, mem_area] = Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)])
        .areas(inner);

    // CPU
    let cpu_label = format!(" CPU {:>5.1}% ", cpu);
    let [spark, label] = Layout::horizontal([Constraint::Min(0), Constraint::Length(cpu_label.len() as u16)])
        .areas(cpu_area);
    let data: Vec<u64> = state.cpu_history.iter().copied().collect();
    let sparkline = Sparkline::default()
        .data(&data)
        .style(Style::default().fg(theme.cpu_color(cpu)))
        .max(100);
    frame.render_widget(sparkline, spark);
    frame.render_widget(Paragraph::new(cpu_label).alignment(Alignment::Right), label);

    // Mem
    let mem_pct = if mem_total > 0 { mem_used as f32 / mem_total as f32 * 100.0 } else { 0.0 };
    let mem_label = format!(" Mem {:>5.1}% ({:.1}G) ", mem_pct, mem_used as f64 / 1024.0 / 1024.0 / 1024.0);
    let [mspark, mlabel] = Layout::horizontal([Constraint::Min(0), Constraint::Length(mem_label.len() as u16)])
        .areas(mem_area);
    let mdata: Vec<u64> = state.mem_history.iter().copied().collect();
    let msl = Sparkline::default()
        .data(&mdata)
        .style(Style::default().fg(theme.cpu_color(mem_pct)))
        .max(100);
    frame.render_widget(msl, mspark);
    frame.render_widget(Paragraph::new(mem_label).alignment(Alignment::Right), mlabel);
}
```

## 15.6 widgets/proc_table.rs：进程表

```rust
// src/widgets/proc_table.rs
use ratatui::{prelude::*, widgets::*};
use crate::system::ProcInfo;
use crate::theme::Theme;

#[derive(Default)]
pub struct ProcTableState {
    pub state: TableState,
    pub filter: String,
}

pub fn render(
    frame: &mut Frame, area: Rect,
    procs: &[ProcInfo], st: &mut ProcTableState, theme: &Theme,
) {
    let header = Row::new(vec!["PID", "USER", "%CPU", "%MEM", "COMMAND"])
        .style(theme.title())
        .bottom_margin(0);

    let rows = procs.iter().filter(|p| {
        st.filter.is_empty() || p.command.contains(&st.filter)
    }).map(|p| {
        let cpu_str = format!("{:>5.1}", p.cpu);
        let mem_str = format!("{:>5.1}", p.mem_percent);
        Row::new(vec![
            Cell::from(p.pid.to_string()),
            Cell::from(p.user.clone()),
            Cell::from(cpu_str).style(Style::default().fg(theme.cpu_color(p.cpu))),
            Cell::from(mem_str),
            Cell::from(p.command.clone()),
        ])
    });

    let widths = [
        Constraint::Length(7),
        Constraint::Length(10),
        Constraint::Length(6),
        Constraint::Length(6),
        Constraint::Min(0),
    ];

    let title = if st.filter.is_empty() {
        " 进程 ".to_string()
    } else {
        format!(" 进程 (filter: {}) ", st.filter)
    };

    let table = Table::new(rows, widths)
        .header(header)
        .block(Block::bordered().title(Line::from(title).style(theme.title())).style(theme.block()))
        .row_highlight_style(theme.selected())
        .highlight_symbol("▶ ");

    frame.render_stateful_widget(table, area, &mut st.state);
}
```

## 15.7 app.rs：状态机与事件流

```rust
// src/app.rs
use std::time::Duration;

use crossterm::event::{Event, EventStream, KeyCode, KeyEvent, KeyEventKind};
use futures::StreamExt;
use ratatui::prelude::*;
use tokio::sync::mpsc;
use tokio::time::interval;

use crate::system::{Sampler, Sample};
use crate::theme::Theme;
use crate::widgets::{header::{self, HeaderState}, proc_table::{self, ProcTableState}};

#[derive(Debug)]
pub enum Action {
    Tick,
    Sample(Sample),
    Key(KeyEvent),
    Quit,
}

#[derive(Default, Clone, Copy)]
enum Mode { #[default] Browse, Search }

pub struct App {
    pub theme: Theme,
    pub header: HeaderState,
    pub proc_table: ProcTableState,
    pub last_sample: Option<Sample>,
    pub mode: Mode,
    pub quit: bool,
}

impl App {
    pub fn new() -> Self {
        Self {
            theme: Theme::dark(),
            header: HeaderState::new(80),
            proc_table: ProcTableState::default(),
            last_sample: None,
            mode: Mode::Browse,
            quit: false,
        }
    }

    pub fn handle_action(&mut self, action: Action) {
        match action {
            Action::Quit => self.quit = true,
            Action::Tick => {}
            Action::Sample(s) => {
                let mem_pct = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 * 100.0 } else { 0.0 };
                self.header.push(s.cpu_global, mem_pct);
                self.last_sample = Some(s);

                // 维持 selected 不越界
                if let Some(sample) = &self.last_sample {
                    let len = sample.processes.len();
                    if let Some(sel) = self.proc_table.state.selected() {
                        if sel >= len { self.proc_table.state.select(if len == 0 { None } else { Some(len - 1) }); }
                    } else if len > 0 {
                        self.proc_table.state.select(Some(0));
                    }
                }
            }
            Action::Key(k) => self.handle_key(k),
        }
    }

    fn handle_key(&mut self, k: KeyEvent) {
        if k.kind != KeyEventKind::Press { return; }
        match (self.mode, k.code) {
            (Mode::Search, KeyCode::Esc | KeyCode::Enter) => self.mode = Mode::Browse,
            (Mode::Search, KeyCode::Backspace) => { self.proc_table.filter.pop(); }
            (Mode::Search, KeyCode::Char(c))   => self.proc_table.filter.push(c),

            (Mode::Browse, KeyCode::Char('q')) | (Mode::Browse, KeyCode::Esc) => self.quit = true,
            (Mode::Browse, KeyCode::Char('/')) => { self.mode = Mode::Search; self.proc_table.filter.clear(); }
            (Mode::Browse, KeyCode::Down)      => self.move_selection(1),
            (Mode::Browse, KeyCode::Up)        => self.move_selection(-1),
            (Mode::Browse, KeyCode::Char('k')) => self.kill_selected(),
            _ => {}
        }
    }

    fn visible_procs_len(&self) -> usize {
        match &self.last_sample {
            Some(s) if self.proc_table.filter.is_empty() => s.processes.len(),
            Some(s) => s.processes.iter().filter(|p| p.command.contains(&self.proc_table.filter)).count(),
            None => 0,
        }
    }

    fn move_selection(&mut self, delta: isize) {
        let len = self.visible_procs_len();
        if len == 0 { return; }
        let i = self.proc_table.state.selected().unwrap_or(0) as isize;
        let mut new = i + delta;
        if new < 0 { new = 0; }
        if new >= len as isize { new = (len as isize) - 1; }
        self.proc_table.state.select(Some(new as usize));
    }

    fn kill_selected(&mut self) {
        // 出于教学目的不真的杀进程；只打日志
        if let (Some(sample), Some(idx)) = (&self.last_sample, self.proc_table.state.selected()) {
            let visible: Vec<&crate::system::ProcInfo> = sample.processes.iter()
                .filter(|p| self.proc_table.filter.is_empty() || p.command.contains(&self.proc_table.filter))
                .collect();
            if let Some(p) = visible.get(idx) {
                tracing::info!(pid = p.pid, command = %p.command, "(demo) would kill process");
            }
        }
    }

    pub fn view(&mut self, frame: &mut Frame) {
        use Constraint::*;
        let [hdr, body, status] = Layout::vertical([Length(3), Min(0), Length(1)])
            .areas(frame.area());

        if let Some(sample) = &self.last_sample {
            header::render(frame, hdr, &self.header, sample.cpu_global, sample.mem_used, sample.mem_total, &self.theme);
            proc_table::render(frame, body, &sample.processes, &mut self.proc_table, &self.theme);
        } else {
            frame.render_widget(
                ratatui::widgets::Paragraph::new("正在采样…").alignment(Alignment::Center),
                hdr,
            );
        }

        let status_line = match self.mode {
            Mode::Browse => " ↑↓ 选中 | k 模拟 kill | / 搜索 | q 退出 ",
            Mode::Search => " 输入过滤词，Enter/Esc 退出搜索 ",
        };
        frame.render_widget(
            ratatui::widgets::Paragraph::new(status_line).style(Style::default().add_modifier(ratatui::style::Modifier::DIM)),
            status,
        );
    }
}

pub async fn run<B: Backend>(terminal: &mut Terminal<B>) -> color_eyre::Result<()> {
    let (tx, mut rx) = mpsc::unbounded_channel::<Action>();

    // 1. 键盘事件
    {
        let tx = tx.clone();
        tokio::spawn(async move {
            let mut events = EventStream::new();
            while let Some(Ok(ev)) = events.next().await {
                match ev {
                    Event::Key(k) => { let _ = tx.send(Action::Key(k)); }
                    _ => {}
                }
            }
        });
    }

    // 2. tick
    {
        let tx = tx.clone();
        tokio::spawn(async move {
            let mut t = interval(Duration::from_millis(250));
            loop { t.tick().await; if tx.send(Action::Tick).is_err() { break; } }
        });
    }

    // 3. system sampler（独立 OS 线程；sysinfo 调用是阻塞 syscall）
    {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut sampler = Sampler::new();
            loop {
                let sample = sampler.sample();
                if tx.send(Action::Sample(sample)).is_err() { break; }
                std::thread::sleep(Duration::from_millis(1000));
            }
        });
    }

    let mut app = App::new();
    while let Some(action) = rx.recv().await {
        app.handle_action(action);
        terminal.draw(|f| app.view(f))?;
        if app.quit { break; }
    }
    Ok(())
}
```

## 15.8 main.rs + tui.rs

```rust
// src/tui.rs
use std::io::{self, stdout};
use crossterm::{execute, terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen}};
use ratatui::{prelude::*, backend::CrosstermBackend};

pub fn init() -> io::Result<Terminal<CrosstermBackend<io::Stdout>>> {
    enable_raw_mode()?;
    execute!(stdout(), EnterAlternateScreen)?;
    Terminal::new(CrosstermBackend::new(stdout()))
}

pub fn restore() -> io::Result<()> {
    execute!(stdout(), LeaveAlternateScreen)?;
    disable_raw_mode()
}

pub fn install_panic_hook() {
    let original = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = restore();
        original(info);
    }));
}
```

```rust
// src/main.rs
mod app;
mod system;
mod theme;
mod tui;
mod widgets {
    pub mod header;
    pub mod proc_table;
}

#[tokio::main]
async fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;

    // 日志写文件，避免污染画面
    let file_appender = tracing_appender::rolling::never(".", "mini-top.log");
    let (writer, _guard) = tracing_appender::non_blocking(file_appender);
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(writer)
        .init();

    tui::install_panic_hook();
    let mut terminal = tui::init()?;
    let result = app::run(&mut terminal).await;
    tui::restore()?;
    result
}
```

## 15.9 跑起来

```bash
cd mini-top
cargo run
```

你会看到：

- 顶部一条 CPU + Memory 的 Sparkline（颜色按使用率渐变绿→黄→红）。
- 中间一张实时刷新的进程表（按 CPU 排序）。
- 底部状态栏显示快捷键。
- ↑/↓ 选中进程，按 `/` 进入搜索模式按字面量过滤命令名，按 `q` 退出。
- 按 `k` 模拟"kill"（仅打日志，不真的发信号——课后练习里会让你实现真实 kill）。

## 15.10 我们用到了哪些章节

| 章节                 | 这个项目里的应用                                  |
| -------------------- | ------------------------------------------------- |
| 第 4 章 启动 / 退出   | `tui::init / restore / install_panic_hook`        |
| 第 5 章 架构          | `Frame::area`、`render_widget` / `render_stateful_widget` |
| 第 6 章 Widgets       | Sparkline、Table、Paragraph、Block                |
| 第 7 章 Layout        | 顶 / 中 / 底三段、Header 内左右二分                |
| 第 8 章 主题          | `Theme::cpu_color` / `selected` / `title`         |
| 第 9 章 事件          | crossterm + 浏览/搜索两种 Mode                    |
| 第 10 章 MVU          | `Action` 枚举 + `handle_action`                  |
| 第 11 章 异步         | tokio + EventStream + 独立线程跑 sysinfo         |
| 第 12 章 自定义       | `header::render` 这种"功能函数"也是组件思路        |
| 第 14 章 性能         | sysinfo 阻塞放独立线程，其他通过消息进入主循环    |

## 15.11 课后挑战

1. **真正的 kill**：根据平台用 `nix::sys::signal::kill`（Unix）或 Windows 的 `OpenProcess + TerminateProcess` 实现。注意权限不足时给出友好错误。
2. **多种排序**：按 `s` 在 CPU / Mem / PID 之间循环切换排序键。
3. **图表区**：增加一个 Tab，显示历史 CPU / Mem 的折线图（用第 6 章 `Chart`）。
4. **配置文件**：用 serde + TOML 让用户自定义主题与刷新间隔，从 `~/.config/mini-top/config.toml` 加载。
5. **快照测试**：把 sample 数据做成 fixture，渲染快照确认 view 不会因 widget 库小升级而坏。

下一章我们做更"现代"的项目——一个调用 Anthropic API 的 Claude TUI 聊天客户端。
