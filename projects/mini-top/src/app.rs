//! 应用主循环 + 状态机。
//!
//! 组织方式严格按第 10 章 MVU + 第 11 章异步消息通道：
//!     键盘 / tick / sample 三股事件 → mpsc → handle_action → view。

use std::time::Duration;

use crossterm::event::{Event, EventStream, KeyCode, KeyEvent, KeyEventKind};
use futures::StreamExt;
use ratatui::{
    backend::Backend,
    layout::{Alignment, Constraint, Layout},
    style::{Modifier, Style},
    widgets::Paragraph,
    Frame, Terminal,
};
use tokio::sync::mpsc;
use tokio::time::interval;

use crate::system::{ProcInfo, Sample, Sampler};
use crate::theme::Theme;
use crate::widgets::{
    header::{self, HeaderState},
    proc_table::{self, ProcTableState},
};

#[derive(Debug)]
pub enum Action {
    Tick,
    Sample(Sample),
    Key(KeyEvent),
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    #[default]
    Browse,
    Search,
}

pub struct App {
    theme: Theme,
    header: HeaderState,
    proc_table: ProcTableState,
    last_sample: Option<Sample>,
    mode: Mode,
    quit: bool,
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
            Action::Tick => {}
            Action::Sample(s) => self.on_sample(s),
            Action::Key(k) => self.handle_key(k),
        }
    }

    fn on_sample(&mut self, s: Sample) {
        let mem_pct = if s.mem_total > 0 {
            s.mem_used as f32 / s.mem_total as f32 * 100.0
        } else {
            0.0
        };
        self.header.push(s.cpu_global, mem_pct);

        let visible_count = self.visible_proc_count_for(&s);
        self.last_sample = Some(s);

        // 维持 selected 不越界
        match self.proc_table.state.selected() {
            Some(sel) if sel >= visible_count => {
                if visible_count == 0 {
                    self.proc_table.state.select(None);
                } else {
                    self.proc_table.state.select(Some(visible_count - 1));
                }
            }
            None if visible_count > 0 => self.proc_table.state.select(Some(0)),
            _ => {}
        }
    }

    fn handle_key(&mut self, k: KeyEvent) {
        if k.kind != KeyEventKind::Press {
            return;
        }
        match (self.mode, k.code) {
            (Mode::Search, KeyCode::Esc) | (Mode::Search, KeyCode::Enter) => {
                self.mode = Mode::Browse;
            }
            (Mode::Search, KeyCode::Backspace) => {
                self.proc_table.filter.pop();
            }
            (Mode::Search, KeyCode::Char(c)) => {
                self.proc_table.filter.push(c);
            }

            (Mode::Browse, KeyCode::Char('q')) | (Mode::Browse, KeyCode::Esc) => {
                self.quit = true;
            }
            (Mode::Browse, KeyCode::Char('/')) => {
                self.mode = Mode::Search;
                self.proc_table.filter.clear();
            }
            (Mode::Browse, KeyCode::Down) | (Mode::Browse, KeyCode::Char('j')) => {
                self.move_selection(1);
            }
            (Mode::Browse, KeyCode::Up) | (Mode::Browse, KeyCode::Char('k')) => {
                self.move_selection(-1);
            }
            (Mode::Browse, KeyCode::Char('K')) => {
                self.kill_selected();
            }
            _ => {}
        }
    }

    fn visible_proc_count_for(&self, s: &Sample) -> usize {
        if self.proc_table.filter.is_empty() {
            s.processes.len()
        } else {
            s.processes
                .iter()
                .filter(|p| p.command.contains(&self.proc_table.filter))
                .count()
        }
    }

    fn move_selection(&mut self, delta: isize) {
        let len = self
            .last_sample
            .as_ref()
            .map(|s| self.visible_proc_count_for(s))
            .unwrap_or(0);
        if len == 0 {
            return;
        }
        let i = self.proc_table.state.selected().unwrap_or(0) as isize;
        let mut new = i + delta;
        if new < 0 {
            new = 0;
        }
        if new >= len as isize {
            new = (len as isize) - 1;
        }
        self.proc_table.state.select(Some(new as usize));
    }

    fn kill_selected(&mut self) {
        // 教学示例：仅记录日志。
        // 真正发信号请在 Unix 上用 nix::sys::signal::kill，Windows 上用 OpenProcess+TerminateProcess。
        let (sample, idx) = match (&self.last_sample, self.proc_table.state.selected()) {
            (Some(s), Some(i)) => (s, i),
            _ => return,
        };
        let visible: Vec<&ProcInfo> = sample
            .processes
            .iter()
            .filter(|p| {
                self.proc_table.filter.is_empty() || p.command.contains(&self.proc_table.filter)
            })
            .collect();
        if let Some(p) = visible.get(idx) {
            tracing::info!(pid = p.pid, command = %p.command, "(demo) would kill process");
        }
    }

    pub fn view(&mut self, frame: &mut Frame) {
        let [hdr, body, status] = Layout::vertical([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .areas(frame.area());

        if let Some(sample) = self.last_sample.clone() {
            // clone 一份避免和 self.proc_table 的 &mut 借用冲突
            header::render(
                frame,
                hdr,
                &self.header,
                sample.cpu_global,
                sample.mem_used,
                sample.mem_total,
                &self.theme,
            );
            proc_table::render(
                frame,
                body,
                &sample.processes,
                &mut self.proc_table,
                &self.theme,
            );
        } else {
            frame.render_widget(
                Paragraph::new("正在采样…").alignment(Alignment::Center),
                hdr,
            );
        }

        let status_line = match self.mode {
            Mode::Browse => " ↑↓/j k  选中 | K 模拟 kill | / 搜索 | q 退出 ",
            Mode::Search => " 输入过滤词，Enter/Esc 退出搜索 ",
        };
        frame.render_widget(
            Paragraph::new(status_line).style(Style::default().add_modifier(Modifier::DIM)),
            status,
        );
    }
}

pub async fn run<B: Backend>(terminal: &mut Terminal<B>) -> color_eyre::Result<()> {
    let (tx, mut rx) = mpsc::unbounded_channel::<Action>();

    // 1. 键盘 / resize 事件
    {
        let tx = tx.clone();
        tokio::spawn(async move {
            let mut events = EventStream::new();
            while let Some(Ok(ev)) = events.next().await {
                if let Event::Key(k) = ev {
                    if tx.send(Action::Key(k)).is_err() {
                        break;
                    }
                }
            }
        });
    }

    // 2. tick
    {
        let tx = tx.clone();
        tokio::spawn(async move {
            let mut t = interval(Duration::from_millis(250));
            loop {
                t.tick().await;
                if tx.send(Action::Tick).is_err() {
                    break;
                }
            }
        });
    }

    // 3. system sampler —— 阻塞 syscall 放独立 OS 线程
    {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut sampler = Sampler::new();
            loop {
                let sample = sampler.sample();
                if tx.send(Action::Sample(sample)).is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(1000));
            }
        });
    }

    let mut app = App::new();
    while let Some(action) = rx.recv().await {
        app.handle_action(action);
        terminal.draw(|f| app.view(f))?;
        if app.quit {
            break;
        }
    }
    Ok(())
}
