# 第 12 章 自定义 Widget 与 StatefulWidget

Ratatui 内置的 widget 已经够用，但你迟早会想做"自己的组件"。本章给出三种常见模式：

1. **零状态 Widget**：实现 `Widget` trait。
2. **有状态 Widget**：实现 `StatefulWidget`，状态外置。
3. **复合组件**：一个 struct 持有多个内置 widget + 自己的 state。

## 12.1 模式一：零状态 Widget

回顾 trait 定义：

```rust
pub trait Widget {
    fn render(self, area: Rect, buf: &mut Buffer);
}
```

它消耗 `self`，所以 widget 是一次性的"描述对象"。

例：实现一个"显示百分比的圆环"——用 Unicode 字符 `▁▂▃▄▅▆▇█` 做填充：

```rust
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
    text::Line,
    widgets::{Block, Widget},
};

pub struct PercentBar {
    label: String,
    ratio: f32,            // 0.0 ~ 1.0
    color: Color,
    block: Option<Block<'static>>,
}

impl PercentBar {
    pub fn new(label: impl Into<String>, ratio: f32) -> Self {
        Self { label: label.into(), ratio: ratio.clamp(0.0, 1.0), color: Color::Cyan, block: None }
    }
    pub fn color(mut self, c: Color) -> Self { self.color = c; self }
    pub fn block(mut self, b: Block<'static>) -> Self { self.block = Some(b); self }
}

impl Widget for PercentBar {
    fn render(self, area: Rect, buf: &mut Buffer) {
        // 1. 先画 block
        let inner = match self.block {
            Some(b) => { let i = b.inner(area); b.render(area, buf); i }
            None    => area,
        };
        if inner.width == 0 || inner.height == 0 { return; }

        // 2. 计算填充宽度（支持小数 cell）
        let total_eighths = (inner.width as f32 * 8.0 * self.ratio).round() as u16;
        let full_cells    = total_eighths / 8;
        let remainder     = total_eighths % 8;

        let blocks = [' ', '▏','▎','▍','▌','▋','▊','▉','█'];
        for x in 0..inner.width {
            let symbol = if x < full_cells {
                blocks[8]
            } else if x == full_cells {
                blocks[remainder as usize]
            } else {
                blocks[0]
            };
            buf[(inner.x + x, inner.y)]
                .set_char(symbol)
                .set_fg(self.color);
        }

        // 3. 标签居中显示
        let text  = format!(" {} {:.0}% ", self.label, self.ratio * 100.0);
        let start = inner.x + (inner.width.saturating_sub(text.len() as u16)) / 2;
        buf.set_string(start, inner.y, text, Style::default().bg(Color::Reset).fg(Color::White));
    }
}
```

使用：

```rust
frame.render_widget(
    PercentBar::new("CPU", 0.42).color(Color::Green)
        .block(Block::bordered().title(" 进度 ")),
    area,
);
```

注意几个关键设计：

- **builder 模式**链式 API，符合 Ratatui 风格。
- 渲染前先 `block.inner(area)` 拿到内容区，再 `block.render(area, buf)` 把边框画上。
- 只读 `self`，对外不暴露内部细节。

## 12.2 模式二：StatefulWidget

```rust
pub trait StatefulWidget {
    type State;
    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State);
}
```

状态由调用方持有并通过 `&mut state` 传入——`List`、`Table` 都是这样。

例：一个**滚动公告板**（marquee）。我们让消息从右往左循环滚动：

```rust
use ratatui::{buffer::Buffer, layout::Rect, style::Color, widgets::StatefulWidget};

pub struct Marquee<'a> {
    text: &'a str,
    color: Color,
}

impl<'a> Marquee<'a> {
    pub fn new(text: &'a str) -> Self { Self { text, color: Color::Yellow } }
    pub fn color(mut self, c: Color) -> Self { self.color = c; self }
}

#[derive(Default, Clone)]
pub struct MarqueeState {
    pub offset: usize, // 当前已经滚过的字符数
}

impl<'a> StatefulWidget for Marquee<'a> {
    type State = MarqueeState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut MarqueeState) {
        if area.width == 0 || area.height == 0 { return; }

        // 把字符串变成 char Vec，避免按字节切（多字节字符会碎）
        let chars: Vec<char> = self.text.chars().collect();
        if chars.is_empty() { return; }

        let n = chars.len();
        for i in 0..(area.width as usize) {
            let ch = chars[(i + state.offset) % n];
            buf[(area.x + i as u16, area.y)]
                .set_char(ch)
                .set_fg(self.color);
        }
        // 自更新 offset。注意：在 render 里改 state 是允许的——它就是 &mut。
        state.offset = (state.offset + 1) % n;
    }
}
```

使用：

```rust
let mut marquee_state = MarqueeState::default();

terminal.draw(|f| {
    f.render_stateful_widget(
        Marquee::new("Hello, this is a scrolling marquee!  "),
        Rect { x: 0, y: 0, width: f.area().width, height: 1 },
        &mut marquee_state,
    );
})?;
```

每次重绘，公告就向左滚一格。这是 stateful widget 在 TUI 里非常自然的用法。

## 12.3 模式三：复合组件（Component）

很多时候我们要做的不是"一个画法的 widget"，而是"一个完整的 UI 块——里面有自己的几个内置 widget、有自己的状态、有自己的事件处理"。比如一个"带边框、可滚动、可搜索的日志面板"。

我们用第 10 章提到的 `Component` trait 风格：

```rust
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use ratatui::{prelude::*, widgets::*};

pub struct LogPanel {
    title: String,
    lines: Vec<String>,
    offset: usize,
    filter: String,
    in_search: bool,
}

impl LogPanel {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            lines: Vec::new(),
            offset: 0,
            filter: String::new(),
            in_search: false,
        }
    }

    pub fn push(&mut self, line: impl Into<String>) {
        self.lines.push(line.into());
        // 总是滚到底部
        self.offset = self.visible_lines().len().saturating_sub(1);
    }

    fn visible_lines(&self) -> Vec<&String> {
        if self.filter.is_empty() {
            self.lines.iter().collect()
        } else {
            self.lines.iter().filter(|l| l.contains(&self.filter)).collect()
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.kind != KeyEventKind::Press { return; }
        if self.in_search {
            match key.code {
                KeyCode::Esc | KeyCode::Enter => self.in_search = false,
                KeyCode::Backspace => { self.filter.pop(); }
                KeyCode::Char(c)   => self.filter.push(c),
                _ => {}
            }
        } else {
            match key.code {
                KeyCode::Up   => self.offset = self.offset.saturating_sub(1),
                KeyCode::Down => self.offset = self.offset.saturating_add(1),
                KeyCode::Char('/') => { self.in_search = true; self.filter.clear(); }
                _ => {}
            }
        }
    }

    pub fn render(&self, frame: &mut Frame, area: Rect) {
        let block = Block::bordered().title(format!(" {} ", self.title));
        let inner = block.inner(area);
        frame.render_widget(block, area);

        // 顶部一行显示当前 filter 状态
        let header = Paragraph::new(if self.in_search {
            Line::from(vec!["搜索: ".dim(), self.filter.clone().yellow()])
        } else if !self.filter.is_empty() {
            Line::from(vec!["过滤: ".dim(), self.filter.clone().green()])
        } else {
            Line::from("按 / 进入搜索".dim())
        });
        let [hdr, body] = Layout::vertical([Constraint::Length(1), Constraint::Min(0)])
            .areas(inner);
        frame.render_widget(header, hdr);

        // 主体：从 offset 开始截一段
        let visible = self.visible_lines();
        let end = (self.offset + body.height as usize).min(visible.len());
        let slice: Vec<Line> = visible[self.offset..end]
            .iter()
            .map(|s| Line::from(s.as_str()))
            .collect();
        frame.render_widget(Paragraph::new(slice), body);
    }
}
```

使用：

```rust
let mut log = LogPanel::new("应用日志");
log.push("启动…");
log.push("加载配置完成");

terminal.draw(|f| log.render(f, f.area()))?;

// 在主循环里把事件转给它：
log.handle_key(key);
```

这种"组件"式封装是中等规模 TUI 的脊梁——一个个独立的小框可以拼成大型应用。

## 12.4 一些 widget 设计的小诀窍

- **builder 链式 API**：每个 setter 拿 `self` 返回 `Self`，让用户能写 `.title(...).style(...).color(...)`。
- **可选 block**：让你的 widget 可装可不装边框，与 Ratatui 内置风格一致。
- **不要在 render 里读外部资源**：render 应当是同步、纯计算。所有 IO / 网络都该在外面做完了再传进来。
- **善用 `buf.set_string` / `buf[(x,y)]` 索引**：相当于直接绘制，比构造 `Paragraph` 更轻。
- **多字节字符要小心**：用 `unicode-width` 计算视觉宽度，避免错位。

```rust
use unicode_width::UnicodeWidthStr;
let w = "你好".width(); // 4
```

## 12.5 共享 state 的 widget：用 `&` 而不是 `self`

有时一个 widget 要被多次渲染（例如左右两栏都用它），消耗 self 不便。可以让 widget 借用：

```rust
impl<'a> Widget for &'a PercentBar { ... }
```

或者实现 `WidgetRef`（Ratatui 0.26+）：

```rust
pub trait WidgetRef {
    fn render_ref(&self, area: Rect, buf: &mut Buffer);
}
```

这样 `frame.render_widget_ref(&bar, ...)` 就能多次渲染同一个 widget 实例。

## 12.6 测试自定义 Widget

`TestBackend` 让我们能在内存里渲染并断言结果。下一章会专门讲，这里给一个 sneak peek：

```rust
#[test]
fn percent_bar_full() {
    let backend = TestBackend::new(20, 1);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|f| {
        f.render_widget(PercentBar::new("X", 1.0), Rect::new(0, 0, 20, 1));
    }).unwrap();

    let buffer = terminal.backend().buffer();
    // 全填满时第 0 个 cell 应当是 '█'
    assert_eq!(buffer[(0, 0)].symbol(), "█");
}
```

## 12.7 本章小结

- `Widget::render(self, area, buf)`：一次性描述对象。
- `StatefulWidget` 让状态外置，与 ListState / TableState 同模式。
- 复合组件（Component）= 多个内置 widget + 内部 state + 事件处理函数。
- 公开 API 用 builder 模式，借用 / 多次渲染用 `WidgetRef`。
- 用 `TestBackend` 验证自定义 widget 的输出。

## 练习

1. 给 `PercentBar` 增加一个 `colors_by_threshold(low: Color, mid: Color, high: Color, low_at: f32, high_at: f32)` 方法，按 ratio 自动选色。
2. 改造 `Marquee`，让它每帧滚动距离可配置（`step: usize`）。
3. 给 `LogPanel` 增加"双击行号高亮该行"功能，要求新增的鼠标处理放到 `handle_event(&Event)` 而不是 `handle_key`。
