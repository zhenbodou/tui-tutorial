use std::{
    io::{self, stdout},
    panic,
};

use crossterm::{
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{prelude::*, widgets::*};

#[derive(Default)]
struct App {
    counter: i32,
    cursor: (u16, u16),
    should_quit: bool,
}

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
            KeyCode::Up => self.cursor.1 = self.cursor.1.saturating_sub(1),
            KeyCode::Down => self.cursor.1 = self.cursor.1.saturating_add(1),
            KeyCode::Left => self.cursor.0 = self.cursor.0.saturating_sub(1),
            KeyCode::Right => self.cursor.0 = self.cursor.0.saturating_add(1),
            _ => {}
        }
    }

    fn ui(&self, frame: &mut Frame) {
        let area = frame.area();

        // 顶部一段说明
        let help = Paragraph::new("  +/- 增减计数器  |  方向键移动光标  |  q 退出")
            .style(Style::new().fg(Color::Gray))
            .block(Block::bordered().title(" 帮助 "));

        // 中间显示状态
        let status = Paragraph::new(format!(
            "计数器 = {}\n光标 = ({}, {})",
            self.counter, self.cursor.0, self.cursor.1
        ))
        .style(Style::new().fg(Color::Cyan))
        .block(Block::bordered().title(" 状态 "));

        let layout = Layout::vertical([Constraint::Length(3), Constraint::Min(0)]).split(area);

        frame.render_widget(help, layout[0]);
        frame.render_widget(status, layout[1]);

        // 在状态区里画一个 '@' 表示光标
        // saturating_add 防止越界
        let inner = layout[1].inner(Margin::new(1, 1));
        let x = inner
            .x
            .saturating_add(self.cursor.0)
            .min(inner.right().saturating_sub(1));
        let y = inner
            .y
            .saturating_add(self.cursor.1)
            .min(inner.bottom().saturating_sub(1));
        frame.buffer_mut()[(x, y)]
            .set_symbol("@")
            .set_fg(Color::Yellow);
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

fn run<B: Backend>(terminal: &mut Terminal<B>, app: &mut App) -> color_eyre::Result<()>
where
    B::Error: Send + Sync + 'static,
{
    while !app.should_quit {
        terminal.draw(|f| app.ui(f))?;
        if let Event::Key(key) = event::read()? {
            app.handle_key(key);
        }
    }
    Ok(())
}

// init_terminal / restore_terminal / install_panic_hook 同上
