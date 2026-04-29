//! 集中管理颜色，方便日后改色 / 多主题。
//! 对应第 8 章的 `Theme` 设计。

use ratatui::style::{Color, Modifier, Style};

pub struct Theme {
    pub fg: Color,
    pub border: Color,
    pub accent: Color,
    pub ok: Color,
    pub warn: Color,
    pub bad: Color,
    pub muted: Color,
}

impl Theme {
    pub const fn dark() -> Self {
        Self {
            fg: Color::Reset,
            border: Color::DarkGray,
            accent: Color::Cyan,
            ok: Color::Green,
            warn: Color::Yellow,
            bad: Color::Red,
            muted: Color::DarkGray,
        }
    }

    pub fn block(&self) -> Style {
        Style::default().fg(self.border)
    }

    pub fn title(&self) -> Style {
        Style::default()
            .fg(self.accent)
            .add_modifier(Modifier::BOLD)
    }

    pub fn selected(&self) -> Style {
        Style::default().bg(self.accent).fg(Color::Black)
    }

    pub fn hint(&self) -> Style {
        Style::default()
            .fg(self.muted)
            .add_modifier(Modifier::DIM)
    }

    /// 利用率越高颜色越警告
    pub fn cpu_color(&self, percent: f32) -> Color {
        if percent < 50.0 {
            self.ok
        } else if percent < 80.0 {
            self.warn
        } else {
            self.bad
        }
    }
}
