# 第 7 章 布局系统 Layout 与 Constraint

布局是 TUI 的"骨架"。一个好的 TUI 至少要做到：

- 改变窗口尺寸时不会错位。
- 重要内容**永远显示完整**，不重要的内容才被截断。
- 嵌套 widget 时不会互相遮挡。

Ratatui 提供了一个紧凑的 Layout API。理解它的核心就两个类型：`Layout` 和 `Constraint`。

## 7.1 Layout 的本质

`Layout` 把一个 `Rect`（区域）切分成 N 块小 `Rect`。它有三个轴向选择：

- `Layout::vertical([..])`：从上到下切。
- `Layout::horizontal([..])`：从左到右切。
- `Layout::default().direction(Direction::...)`：等价写法。

最常见的形态：

```rust
use ratatui::prelude::*;

let chunks = Layout::vertical([
    Constraint::Length(3),   // 顶部 3 行
    Constraint::Min(0),      // 中间撑满
    Constraint::Length(1),   // 底部 1 行
])
.split(frame.area());

frame.render_widget(top_bar,    chunks[0]);
frame.render_widget(main_area,  chunks[1]);
frame.render_widget(status_bar, chunks[2]);
```

`split(area)` 返回一个 `Rc<[Rect]>`，可以直接索引。

## 7.2 Constraint：所有约束的种类

`Constraint` 是"我希望这块的尺寸是多大"。它有这些变体：

| Constraint            | 含义                                                  |
| --------------------- | ----------------------------------------------------- |
| `Length(u16)`         | 固定 N 行 / N 列                                       |
| `Min(u16)`            | 至少 N，剩余空间会按 fill 因子分配                     |
| `Max(u16)`            | 至多 N                                                 |
| `Percentage(u16)`     | 占父区域的百分之多少（0–100）                          |
| `Ratio(u32, u32)`     | 比例分配，比 Percentage 更精确                         |
| `Fill(u16)`           | "撑满"，权重为 N，多个 Fill 之间按权重瓜分剩余空间    |

### 7.2.1 Length vs Min vs Fill

新手最常困惑的就是 `Length(0)` / `Min(0)` / `Fill(1)` 的差别：

- `Length(0)`：固定 0 行，几乎不会用。
- `Min(0)`：这一块最少 0 行；如果有剩余空间，会全部给它（如果没有别的 Min/Fill 抢）。
- `Fill(1)`：和别的 Fill 按比例分配剩余空间。

```rust
// 场景 1：左侧固定宽 30，右侧撑满
Layout::horizontal([Constraint::Length(30), Constraint::Min(0)])

// 场景 2：左中右按 1:2:1 比例分配
Layout::horizontal([
    Constraint::Fill(1),
    Constraint::Fill(2),
    Constraint::Fill(1),
])

// 场景 3：左侧最少 20，右侧最少 30
Layout::horizontal([Constraint::Min(20), Constraint::Min(30)])
```

### 7.2.2 Percentage vs Ratio

```rust
// 60% / 40%
Layout::horizontal([Constraint::Percentage(60), Constraint::Percentage(40)])

// 3:5 比例（避免百分比 60+40 != 100 的浮点小问题）
Layout::horizontal([Constraint::Ratio(3, 8), Constraint::Ratio(5, 8)])
```

百分比会在终端宽度小到无法整除时产生 1 行的偏差，对像素级精确度有要求时用 Ratio。

## 7.3 嵌套布局

实战中我们经常做"先纵切再横切"，用 `split` 的返回值再 split：

```rust
let outer = Layout::vertical([
    Constraint::Length(3),
    Constraint::Min(0),
    Constraint::Length(1),
])
.split(area);

let middle = Layout::horizontal([
    Constraint::Length(20),  // 左侧导航
    Constraint::Min(0),      // 主内容
    Constraint::Length(30),  // 右侧详情
])
.split(outer[1]);

frame.render_widget(top_bar,    outer[0]);
frame.render_widget(navigation, middle[0]);
frame.render_widget(content,    middle[1]);
frame.render_widget(detail,     middle[2]);
frame.render_widget(status_bar, outer[2]);
```

## 7.4 Margin / Spacing / Flex

Ratatui 0.26+ 引入了 `Flex` 控制对齐方式：

```rust
let layout = Layout::horizontal([
    Constraint::Length(20),
    Constraint::Length(20),
])
.flex(Flex::SpaceBetween);   // 两块之间塞满空隙
```

`Flex` 的可选值：

- `Start`（默认）：左对齐 / 顶对齐。
- `End`：右对齐 / 底对齐。
- `Center`：居中。
- `SpaceBetween`：两端对齐，中间均分空隙。
- `SpaceAround`：两端也留空隙。
- `Legacy`：和老版本兼容的行为。

`spacing(N)` 在每两块之间留 N 行 / 列。

## 7.5 居中弹窗 helper

弹窗是高频场景。下面这个 `centered_rect` helper 在 Ratatui 社区几乎是"祖传代码"：

```rust
use ratatui::layout::{Constraint, Direction, Layout, Rect};

/// 在 r 中央截出 width%/height% 大小的子区域
fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}
```

用法：

```rust
let popup = centered_rect(60, 30, frame.area());
frame.render_widget(Clear, popup);
frame.render_widget(my_dialog, popup);
```

## 7.6 用 Layout 实现一个"经典三栏布局"

```rust
fn ui(frame: &mut Frame) {
    use Constraint::*;

    let area = frame.area();

    // 顶栏 + 主体 + 底栏
    let [top, body, bottom] = Layout::vertical([Length(1), Min(0), Length(1)])
        .areas(area);

    // 主体再切：左导航 25%、中间内容、右侧详情 30
    let [left, mid, right] = Layout::horizontal([Percentage(25), Min(0), Length(30)])
        .areas(body);

    frame.render_widget(top_bar(),     top);
    frame.render_widget(left_panel(),  left);
    frame.render_widget(main_panel(),  mid);
    frame.render_widget(right_panel(), right);
    frame.render_widget(status_bar(),  bottom);
}
```

注意 `.areas(area)`：当 constraint 数量已知（数组长度固定）时可以直接解构成具名变量，比 `chunks[0]` 这种索引更安全、更可读。**这是 Ratatui 0.26 之后强烈推荐的写法**。

## 7.7 响应窗口尺寸变化

我们什么时候需要"重新计算 Layout"？答案是——**根本不需要单独处理**。

- Ratatui 在每次 `terminal.draw` 时都拿到最新的 `frame.area()`。
- 终端窗口被 resize 时，crossterm 会把 `Event::Resize` 推到事件流。
- 我们只需要在收到 resize 时**触发一次重绘**（实际上下一次 tick 也会触发，但更显式）。

```rust
match event::read()? {
    Event::Resize(_w, _h) => { /* 什么都不用做，主循环下次 draw 自然就是新尺寸 */ }
    Event::Key(k) => app.handle_key(k),
    _ => {}
}
```

一个常见 bug 是：把 `Layout::vertical(...).split(...)` 缓存到 App 里，永远只算一次。**永远不要这样做**。Layout 是廉价的，每帧重新计算才正确。

## 7.8 一个完整示例：仪表盘布局

```rust
use ratatui::{prelude::*, widgets::*};

fn ui(frame: &mut Frame) {
    use Constraint::*;
    let area = frame.area();

    // 顶部标题 / 主体 / 底部状态
    let [title, main, status] = Layout::vertical([Length(3), Min(0), Length(1)])
        .areas(area);

    // 主体: 左侧 30 列, 右侧自适应
    let [sidebar, content] = Layout::horizontal([Length(30), Min(0)])
        .areas(main);

    // 内容区: 上下两块, 上 60%, 下 40%
    let [content_top, content_bottom] = Layout::vertical([Percentage(60), Percentage(40)])
        .areas(content);

    // 底部: 三个 Fill, 比例 1:2:1
    let [s1, s2, s3] = Layout::horizontal([Fill(1), Fill(2), Fill(1)])
        .areas(status);

    frame.render_widget(
        Paragraph::new("我的 TUI 仪表盘")
            .alignment(Alignment::Center)
            .block(Block::bordered().border_type(BorderType::Rounded)),
        title,
    );
    frame.render_widget(Block::bordered().title(" 导航 "), sidebar);
    frame.render_widget(Block::bordered().title(" 内容（上） "), content_top);
    frame.render_widget(Block::bordered().title(" 内容（下） "), content_bottom);
    frame.render_widget(Paragraph::new("左"),    s1);
    frame.render_widget(Paragraph::new("中").alignment(Alignment::Center), s2);
    frame.render_widget(Paragraph::new("右").alignment(Alignment::Right), s3);
}
```

## 7.9 本章小结

- 用 `Layout::vertical / horizontal / default()` + `Constraint` 把区域切成多块。
- `.areas(area)` 解构成具名变量，比下标更可读。
- Layout 是廉价的，**每一帧都重新计算**，不要缓存。
- 弹窗用 `centered_rect` helper + `Clear` widget。
- `Flex` / `spacing` 处理对齐与间距。

## 练习

1. 把第 4 章的"光标 + 计数器"程序的 layout 改成：顶部 1 行帮助 + 中间主区 + 底部 1 行状态条。
2. 实现一个 helper：`centered_rect_fixed(width: u16, height: u16, r: Rect) -> Rect`，按"绝对宽高"而不是百分比居中。
3. 阅读 `ratatui::layout::Layout::flex` 文档，写一个 demo 比较 `Start / Center / SpaceBetween` 三种 Flex 在同样 constraint 下的表现差异。
