//! 顶部 CPU + Memory 概览：左右两段 Sparkline + 数字标签。

use std::collections::VecDeque;

use ratatui::{
    layout::{Alignment, Constraint, Layout, Rect},
    style::Style,
    text::Line,
    widgets::{Block, Paragraph, Sparkline},
    Frame,
};

use crate::theme::Theme;

pub struct HeaderState {
    pub cpu_history: VecDeque<u64>,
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
        if self.cpu_history.len() >= self.max_points {
            self.cpu_history.pop_front();
        }
        if self.mem_history.len() >= self.max_points {
            self.mem_history.pop_front();
        }
        self.cpu_history.push_back(cpu.clamp(0.0, 100.0) as u64);
        self.mem_history.push_back(mem.clamp(0.0, 100.0) as u64);
    }
}

pub fn render(
    frame: &mut Frame,
    area: Rect,
    state: &HeaderState,
    cpu: f32,
    mem_used: u64,
    mem_total: u64,
    theme: &Theme,
) {
    let block = Block::bordered()
        .title(Line::from(" MiniTop ").style(theme.title()))
        .style(theme.block());
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [cpu_area, mem_area] =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(inner);

    // ---- CPU ----
    let cpu_label = format!(" CPU {:>5.1}% ", cpu);
    let label_w = cpu_label.chars().count() as u16;
    let [spark, label] =
        Layout::horizontal([Constraint::Min(0), Constraint::Length(label_w)]).areas(cpu_area);

    let cpu_data: Vec<u64> = state.cpu_history.iter().copied().collect();
    let sparkline = Sparkline::default()
        .data(&cpu_data)
        .style(Style::default().fg(theme.cpu_color(cpu)))
        .max(100);
    frame.render_widget(sparkline, spark);
    frame.render_widget(
        Paragraph::new(cpu_label).alignment(Alignment::Right),
        label,
    );

    // ---- Memory ----
    let mem_pct = if mem_total > 0 {
        mem_used as f32 / mem_total as f32 * 100.0
    } else {
        0.0
    };
    let mem_gb = mem_used as f64 / 1024.0 / 1024.0 / 1024.0;
    let mem_label = format!(" Mem {:>5.1}% ({:.1}G) ", mem_pct, mem_gb);
    let mlabel_w = mem_label.chars().count() as u16;
    let [mspark, mlabel] =
        Layout::horizontal([Constraint::Min(0), Constraint::Length(mlabel_w)]).areas(mem_area);

    let mem_data: Vec<u64> = state.mem_history.iter().copied().collect();
    let mem_sl = Sparkline::default()
        .data(&mem_data)
        .style(Style::default().fg(theme.cpu_color(mem_pct)))
        .max(100);
    frame.render_widget(mem_sl, mspark);
    frame.render_widget(
        Paragraph::new(mem_label).alignment(Alignment::Right),
        mlabel,
    );
}
