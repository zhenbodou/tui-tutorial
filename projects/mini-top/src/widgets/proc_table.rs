//! 中央进程列表，是个 stateful Table（第 6 章 §6.4）。

use ratatui::{
    layout::{Constraint, Rect},
    style::Style,
    text::Line,
    widgets::{Block, Cell, Row, Table, TableState},
    Frame,
};

use crate::system::ProcInfo;
use crate::theme::Theme;

#[derive(Default)]
pub struct ProcTableState {
    pub state: TableState,
    pub filter: String,
}

pub fn render(
    frame: &mut Frame,
    area: Rect,
    procs: &[ProcInfo],
    st: &mut ProcTableState,
    theme: &Theme,
) {
    let header = Row::new(vec!["PID", "USER", "%CPU", "%MEM", "COMMAND"]).style(theme.title());

    // 应用 filter
    let rows = procs
        .iter()
        .filter(|p| st.filter.is_empty() || p.command.contains(&st.filter))
        .map(|p| {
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

    let title_text = if st.filter.is_empty() {
        " 进程 ".to_string()
    } else {
        format!(" 进程 (filter: {}) ", st.filter)
    };

    let table = Table::new(rows, widths)
        .header(header)
        .block(
            Block::bordered()
                .title(Line::from(title_text).style(theme.title()))
                .style(theme.block()),
        )
        .row_highlight_style(theme.selected())
        .highlight_symbol("▶ ");

    frame.render_stateful_widget(table, area, &mut st.state);
}
