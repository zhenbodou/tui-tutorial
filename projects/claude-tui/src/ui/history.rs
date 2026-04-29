//! 上半屏：会话历史 + 当前流式回复。

use ratatui::{
    layout::Rect,
    style::{Color, Stylize},
    text::Line,
    widgets::{Block, Paragraph, Wrap},
    Frame,
};

use crate::chat::{Message, Role};

pub enum Status<'a> {
    Idle,
    Streaming,
    Error(&'a str),
}

pub struct HistoryView<'a> {
    pub messages: &'a [Message],
    pub assistant_buffer: &'a str,
    pub status: Status<'a>,
    pub model: &'a str,
}

impl<'a> HistoryView<'a> {
    pub fn render(self, frame: &mut Frame, area: Rect) {
        let mut text: Vec<Line> = Vec::with_capacity(self.messages.len() * 4 + 8);

        for m in self.messages {
            text.push(role_header(&m.role));
            for line in m.content.lines() {
                text.push(Line::from(format!("  {}", line)));
            }
            text.push(Line::from(""));
        }

        if !self.assistant_buffer.is_empty() || matches!(self.status, Status::Streaming) {
            text.push(role_header(&Role::Assistant));
            for line in self.assistant_buffer.lines() {
                text.push(Line::from(format!("  {}", line)));
            }
            if matches!(self.status, Status::Streaming) {
                text.push(Line::from("  ▏(streaming)".dim()));
            }
            text.push(Line::from(""));
        }

        if let Status::Error(e) = self.status {
            text.push(Line::from(format!("[error] {}", e)).red());
        }

        // 让画面"始终贴底"——把多余行滚出去
        let total_lines = text.len() as u16;
        let visible = area.height.saturating_sub(2); // 上下边框
        let scroll = total_lines.saturating_sub(visible);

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

fn role_header(role: &Role) -> Line<'static> {
    match role {
        Role::User => Line::from("USER:".bold().fg(Color::Cyan)),
        Role::Assistant => Line::from("ASSISTANT:".bold().fg(Color::Magenta)),
    }
}
