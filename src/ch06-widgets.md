# 第 6 章 Widget 体系详解

Ratatui 自带的 widget 不算多，但**互相组合**能覆盖几乎所有 TUI 场景。本章按"先骨架后内容"的顺序逐一介绍它们：

- 容器类：`Block`
- 文本类：`Paragraph`、`Text`、`Line`、`Span`
- 列表类：`List`、`Table`
- 进度类：`Gauge`、`LineGauge`、`Sparkline`
- 图表类：`BarChart`、`Chart`
- 其他：`Tabs`、`Clear`、`Canvas`

每一个我们都会给一段最小可运行示例。建议你跟着把它们粘进上一章的脚手架里跑一跑。

## 6.1 Block：所有 widget 的"画框"

`Block` 提供边框、标题、内边距，几乎所有"显得专业"的 TUI 都长成 Block 嵌套的样子。

```rust
use ratatui::{prelude::*, widgets::*};

fn ui(frame: &mut Frame) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(Line::from(vec![
            " ".into(),
            "Ratatui".cyan().bold(),
            " ".into(),
        ]))
        .title_alignment(Alignment::Center)
        .style(Style::new().bg(Color::Black));

    frame.render_widget(block, frame.area());
}
```

要点：

- `Borders::ALL`、`Borders::TOP | Borders::LEFT` 可以选择哪几边画边框。
- `BorderType::Rounded / Double / Thick / Plain` 改边框风格。
- `title` 接受 `Line`，所以可以**带样式**。
- 想要 padding，用 `Block::padding(Padding::uniform(1))`。
- 用 `block.inner(rect)` 获取去掉边框 / padding 后的"内容区"。

## 6.2 Paragraph、Text、Line、Span：多层级文本模型

Ratatui 的文本不是一个简单字符串，而是一个三层结构：

```text
Text   = Vec<Line>      // 多行文本
Line   = Vec<Span>      // 一行内多个不同样式的片段
Span   = (String, Style) // 同样式的一段
```

最常见组合：

```rust
let text = Text::from(vec![
    Line::from("普通一行"),
    Line::from(vec![
        "状态: ".into(),
        Span::styled("OK", Style::new().fg(Color::Green).bold()),
    ]),
    Line::from(Span::styled("错误信息", Style::new().fg(Color::Red))),
]);

let para = Paragraph::new(text)
    .block(Block::bordered().title(" 日志 "))
    .wrap(Wrap { trim: true });

frame.render_widget(para, area);
```

### 6.2.1 Paragraph 常用方法

- `.wrap(Wrap { trim: true })`：自动换行。
- `.scroll((y, x))`：手动滚动到 (y, x) 位置。
- `.alignment(Alignment::Center)`：水平对齐。
- `.style(...)`：默认样式。

### 6.2.2 拼字符串的便捷写法

`ratatui::style::Stylize` trait 让 `&str` / `String` 可以直接链式加样式：

```rust
use ratatui::style::Stylize;
let span = "ERROR".red().bold().on_white();
```

非常常用，建议加进 `prelude` 之后随手用。

## 6.3 List：可滚动、可选中

`List` 是 TUI 里出现频率最高的 widget。它的特别之处在于使用 `StatefulWidget`——**widget 是无状态的，但选中位置存在外部 state 里**。这样符合立即模式：状态归你管。

```rust
use ratatui::widgets::{List, ListItem, ListState};

struct App {
    items: Vec<String>,
    list_state: ListState,
}

impl App {
    fn ui(&mut self, frame: &mut Frame) {
        let items: Vec<ListItem> = self
            .items
            .iter()
            .map(|s| ListItem::new(s.clone()))
            .collect();

        let list = List::new(items)
            .block(Block::bordered().title(" 文件 "))
            .highlight_style(Style::new().fg(Color::Black).bg(Color::Cyan).bold())
            .highlight_symbol(">> ");

        frame.render_stateful_widget(list, frame.area(), &mut self.list_state);
    }

    fn next(&mut self) {
        let i = match self.list_state.selected() {
            Some(i) if i + 1 < self.items.len() => i + 1,
            _ => 0,
        };
        self.list_state.select(Some(i));
    }

    fn prev(&mut self) {
        let i = match self.list_state.selected() {
            Some(0) | None => self.items.len().saturating_sub(1),
            Some(i) => i - 1,
        };
        self.list_state.select(Some(i));
    }
}
```

注意：

- 用 `render_stateful_widget` 而不是 `render_widget`。
- `ListState` 内部记录了 `selected` 与 `offset`；offset 让 List 滚动。
- 上下键调用 `next` / `prev` 即可。

## 6.4 Table：表格

`Table` 也是 stateful widget：

```rust
use ratatui::widgets::{Cell, Row, Table, TableState};

let header = Row::new(vec!["ID", "名字", "状态"])
    .style(Style::new().bold())
    .bottom_margin(1);

let rows = users.iter().map(|u| {
    Row::new(vec![
        Cell::from(u.id.to_string()),
        Cell::from(u.name.clone()),
        Cell::from(if u.online { "ONLINE".green() } else { "OFFLINE".dim() }),
    ])
});

let widths = [
    Constraint::Length(4),
    Constraint::Min(8),
    Constraint::Length(8),
];

let table = Table::new(rows, widths)
    .header(header)
    .block(Block::bordered().title(" 用户 "))
    .row_highlight_style(Style::new().reversed())
    .highlight_symbol("→ ");

frame.render_stateful_widget(table, area, &mut self.table_state);
```

关键点：

- `widths: [Constraint; N]`，可以是 `Length`、`Percentage`、`Min`、`Max`。
- `row_highlight_style`：选中行的高亮（旧版本 API 叫 `highlight_style`，新版统一为 `row_highlight_style`，也支持 `column_highlight_style` 和 `cell_highlight_style`）。
- `Row` 可加 `bottom_margin` 在表头下隔一行。

## 6.5 Gauge / LineGauge：进度条

```rust
use ratatui::widgets::{Gauge, LineGauge};

let gauge = Gauge::default()
    .block(Block::bordered().title(" CPU "))
    .gauge_style(Style::new().fg(Color::Green))
    .ratio(0.42)              // 0.0 ~ 1.0
    .label(format!("{:.1}%", 42.0));

let line_gauge = LineGauge::default()
    .block(Block::bordered().title(" Mem "))
    .filled_style(Style::new().fg(Color::Yellow))
    .ratio(0.65);
```

- `Gauge` 是块状条，铺满整个区域。
- `LineGauge` 是单行进度条，节省纵向空间。

## 6.6 Sparkline：迷你折线 / 柱状图

```rust
use ratatui::widgets::Sparkline;

let data: Vec<u64> = vec![3, 5, 2, 8, 4, 7, 6];
let sl = Sparkline::default()
    .block(Block::bordered().title(" 网络 "))
    .data(&data)
    .style(Style::new().fg(Color::Magenta));
```

最适合放进进程监视器的"过去 N 秒 CPU 折线"那种地方。

## 6.7 BarChart / Chart：完整图表

```rust
use ratatui::widgets::{BarChart, Bar, BarGroup};

let bars = BarGroup::default().bars(&[
    Bar::default().value(8).label("Mon".into()),
    Bar::default().value(5).label("Tue".into()),
    Bar::default().value(9).label("Wed".into()),
]);

let chart = BarChart::default()
    .block(Block::bordered().title(" 提交数 "))
    .data(bars)
    .bar_width(5)
    .bar_gap(1)
    .bar_style(Style::new().fg(Color::Cyan))
    .value_style(Style::new().bold());
```

`Chart` 是更通用的图表（支持多条数据线、X/Y 轴标签），常用来画时间序列：

```rust
use ratatui::widgets::{Axis, Chart, Dataset, GraphType};
use ratatui::symbols;

let data1: Vec<(f64, f64)> = (0..20).map(|x| (x as f64, (x as f64).sin())).collect();

let datasets = vec![
    Dataset::default()
        .name("sin(x)")
        .marker(symbols::Marker::Braille)
        .graph_type(GraphType::Line)
        .style(Style::new().fg(Color::Cyan))
        .data(&data1),
];

let chart = Chart::new(datasets)
    .block(Block::bordered().title(" 函数图 "))
    .x_axis(Axis::default().title("X").bounds([0.0, 20.0]))
    .y_axis(Axis::default().title("Y").bounds([-1.5, 1.5]));
```

`symbols::Marker::Braille` 用 Unicode 点字符（⠁⠂⠄⠈⠐⠠⡀⢀）做高密度绘点，是 TUI 画"光滑曲线"的常用技巧。

## 6.8 Tabs：标签页

```rust
use ratatui::widgets::Tabs;

let titles = vec!["概览", "进程", "网络", "设置"];
let tabs = Tabs::new(titles)
    .block(Block::bordered().title(" Tabs "))
    .select(self.tab_index)
    .style(Style::default())
    .highlight_style(Style::new().bold().fg(Color::Yellow));

frame.render_widget(tabs, area);
```

`Tabs` 不是 stateful widget——你直接把"当前选中下标"作为参数 `select(...)` 传进去，状态留在你的 App 里。

## 6.9 Clear：擦除一块区域

`Clear` 是个特殊 widget：渲染时把 buffer 区域清空。常用于**弹窗**：先把弹窗下面的内容擦掉，再画弹窗。

```rust
let popup_area = centered_rect(60, 20, frame.area());
frame.render_widget(Clear, popup_area);
frame.render_widget(
    Paragraph::new("确定要退出吗？(y/n)")
        .block(Block::bordered().title(" 确认 ")),
    popup_area,
);
```

`centered_rect` 是社区里常用的小 helper，下一章会给出实现。

## 6.10 Canvas：自由绘图

`Canvas` 让你在一片区域里像在坐标纸上一样画点、线、形状，常用于地图、迷你游戏、雷达图。

```rust
use ratatui::widgets::canvas::{Canvas, Map, MapResolution, Line as CanvasLine};

let canvas = Canvas::default()
    .block(Block::bordered().title(" 世界 "))
    .x_bounds([-180.0, 180.0])
    .y_bounds([-90.0, 90.0])
    .paint(|ctx| {
        ctx.draw(&Map {
            resolution: MapResolution::High,
            color: Color::White,
        });
        ctx.draw(&CanvasLine {
            x1: -180.0, y1: 0.0,
            x2: 180.0,  y2: 0.0,
            color: Color::Red,
        });
        ctx.print(0.0, 0.0, "赤道".red());
    });
```

`Canvas` 的"分辨率"取决于符号——默认用 Braille 字符，每个终端 cell 能表示 2×4 个像素点。

## 6.11 选择 widget 的思维

写一个新页面时我习惯按这个顺序问自己：

1. **整个页面的骨架是怎样的？** → 用 `Layout` 切分；外层套 `Block`。
2. **每块要展示什么类型的数据？**
   - 一段说明文字 → `Paragraph`
   - 多项可选的列表 → `List`
   - 多列结构化数据 → `Table`
   - 进度 / 完成度 → `Gauge` / `LineGauge`
   - 时间序列趋势 → `Sparkline` / `Chart`
   - 分类对比 → `BarChart`
   - 多页签切换 → `Tabs`
3. **是否需要弹窗？** → `Clear` + 你想要的 widget。
4. **是否需要自定义？** → 实现 `Widget` 或 `StatefulWidget`（第 12 章）。

## 6.12 本章小结

- Widget 是描述"这一帧画什么"的临时对象。
- 文本类用 `Text/Line/Span/Paragraph` 三级结构，能精确控制每个片段样式。
- `List` / `Table` 是 stateful widget，状态归你管。
- 进度、图表、画布有专门的 widget 配套。
- 弹窗用 `Clear` 抹底，再画上层。

## 练习

1. 用 `Tabs` + 三个不同的 widget（如 List、BarChart、Paragraph）实现一个三页签的 demo，按 `Tab` / `Shift+Tab` 切换。
2. 把上一章的"光标 `@`"小程序改造成：屏幕左侧 `List` 显示 "Red / Green / Blue" 三种颜色，右侧 Canvas 显示一个对应颜色的圆。
3. 给 List 加一个空状态：当 `items` 为空时，渲染一段灰色文字"暂无数据"代替。
