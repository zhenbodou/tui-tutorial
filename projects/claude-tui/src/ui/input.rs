//! 下半屏：多行输入框 + 一行提示。

use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    widgets::{Block, Paragraph},
    Frame,
};
use tui_textarea::TextArea;

pub fn render(frame: &mut Frame, area: Rect, ta: &TextArea<'static>, hint: &str) {
    let block = Block::bordered().title(" Input ");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [edit, hint_area] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(inner);

    // tui-textarea 0.7 实现了 `impl Widget for &TextArea`
    frame.render_widget(ta, edit);

    frame.render_widget(
        Paragraph::new(hint).style(Style::default().add_modifier(Modifier::DIM)),
        hint_area,
    );
}
