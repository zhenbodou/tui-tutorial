# 第 5 章 Ratatui 架构：Backend、Terminal、Frame

读懂 Ratatui 的代码就像读一本以三个主角为线索的小说。三个主角分别是：

- `Backend`：负责往终端真正写字节。
- `Terminal`：握着两份 buffer，做"脏区域"差异计算。
- `Frame`：每一帧给我们的"绘图板"。

理解他们的关系是看懂任何 Ratatui 高级用法的前提。

## 5.1 角色一：Backend

`Backend` 是一个 trait，对应"具体的终端控制方式"：

```rust
pub trait Backend {
    fn draw<'a, I>(&mut self, content: I) -> io::Result<()>
    where
        I: Iterator<Item = (u16, u16, &'a Cell)>;
    fn hide_cursor(&mut self) -> io::Result<()>;
    fn show_cursor(&mut self) -> io::Result<()>;
    fn get_cursor_position(&mut self) -> io::Result<Position>;
    fn set_cursor_position<P: Into<Position>>(&mut self, position: P) -> io::Result<()>;
    fn clear(&mut self) -> io::Result<()>;
    fn size(&self) -> io::Result<Size>;
    fn flush(&mut self) -> io::Result<()>;
}
```

Ratatui 自带几种实现：

| Backend 类型              | 用途                              |
| ------------------------- | --------------------------------- |
| `CrosstermBackend<W>`     | 基于 crossterm，跨平台首选       |
| `TermionBackend<W>`       | 基于 termion，仅 Unix             |
| `TermwizBackend`          | 基于 termwiz                      |
| `TestBackend`             | 用于单元测试，把渲染结果写到内存 buffer |

你可以把 backend 当作"驱动"——它把"我要在 (5,3) 写一个红色的 'A'"翻译成具体的转义序列。后续我们做测试 / 截图时会用到 `TestBackend`。

## 5.2 角色二：Terminal 与双 buffer 渲染

`Terminal<B: Backend>` 内部维护两份 buffer：

```text
                            ┌──────────────────────┐
                            │   previous buffer    │ ← 上一帧的样子
                            └──────────────────────┘
                                       ▲ 比较差异
                            ┌──────────────────────┐
                            │   current  buffer    │ ← 我们刚刚画好的这一帧
                            └──────────────────────┘
                                       │ 把"变化的格子"写到 backend
                                       ▼
                            ┌──────────────────────┐
                            │     Backend (终端)   │
                            └──────────────────────┘
```

每次调用 `terminal.draw(|f| ...)` 时发生的事情：

1. Ratatui 取出"当前 buffer"，**清零**（变成空白）。
2. 用闭包参数 `f: &mut Frame`，里面会把内容写到这块 buffer 中。
3. 闭包返回后，比较 `current` 与 `previous` buffer，生成"差异列表"。
4. 把差异列表交给 `Backend::draw`，只输出**变化的字符**——这是 Ratatui 没有闪烁的根本原因。
5. 交换两个 buffer：刚才的"当前"变成下次的"上一帧"。

> 这个机制叫 **double buffering**，是 GUI / 游戏引擎里的标准做法。它让我们在写代码时能"放心地每一帧都从头描述全部 UI"，而不必担心性能。

## 5.3 角色三：Frame

`Frame` 是 `terminal.draw` 闭包的参数。它对外暴露的最常用 API：

```rust
impl Frame<'_> {
    pub fn area(&self) -> Rect;            // 整个屏幕区域
    pub fn render_widget<W: Widget>(&mut self, widget: W, area: Rect);
    pub fn render_stateful_widget<W: StatefulWidget>(
        &mut self, widget: W, area: Rect, state: &mut W::State,
    );
    pub fn buffer_mut(&mut self) -> &mut Buffer; // 直接操作 buffer
    pub fn set_cursor_position<P: Into<Position>>(&mut self, p: P);
}
```

Frame 实际上只是 `Buffer` 的一个轻量包装。`render_widget` 内部会调用 widget 的 `render` 方法，把内容写进 buffer。所以——**所有 widget 最终都是在写 buffer**，不是直接写终端。

## 5.4 Widget trait：每个 widget 都在做同一件事

我们看一眼 `Widget` 的定义：

```rust
pub trait Widget {
    fn render(self, area: Rect, buf: &mut Buffer);
}
```

`render(self, ...)` 这个签名**消耗 self**——这正是立即模式的核心特征：widget 是一次性的临时描述对象。

最简单的自定义 widget：

```rust
use ratatui::{prelude::*, widgets::Widget};

struct HelloLabel<'a> {
    name: &'a str,
}

impl<'a> Widget for HelloLabel<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let text = format!("Hello, {}!", self.name);
        buf.set_string(area.x, area.y, text, Style::default().fg(Color::Cyan));
    }
}

// 使用：
// frame.render_widget(HelloLabel { name: "Ratatui" }, area);
```

是不是出乎意料地简单？widget 就是个把字写进 buffer 的函数。Ratatui 自带的 `Paragraph`、`List`、`Block` 也都是这样实现的，只是要复杂一些。

## 5.5 Buffer 与 Cell

`Buffer` 是一个二维字符数组：

```rust
pub struct Buffer {
    pub area: Rect,
    pub content: Vec<Cell>,
}
```

`Cell` 是单个格子：

```rust
pub struct Cell {
    pub symbol: CompactString, // 显示的字符
    pub fg: Color,
    pub bg: Color,
    pub modifier: Modifier,    // bold / italic / underline 等
    // ...
}
```

`Buffer` 提供了一系列 helper：`set_string`、`set_style`、索引 `buf[(x, y)]` 等。日常开发我们其实很少直接动 buffer，但理解它的存在很重要：**所有渲染最终都是对 buffer 的修改**。

## 5.6 Rect、Position、Size、Margin

Ratatui 的几何 API 也很轻：

- `Rect { x, y, width, height }`：矩形区域，左上角是 (x, y)。
- `Position { x, y }`：单个点。
- `Size { width, height }`：尺寸。
- `Margin { vertical, horizontal }`：缩进。
- `rect.inner(Margin::new(h, v))`：得到一个向内缩进的矩形（常用于"画完边框后再在内容区里画 widget"）。

这些类型都是 `Copy`，使用起来非常轻便。我们前面写"光标 `@` 的位置"时就用过 `inner`。

## 5.7 渲染流程的数据流图

把上面的内容串起来：

```text
 ┌─────────────────────────────────────────────────────────────┐
 │ terminal.draw(|frame| {                                     │
 │     // 1. 我们用 widget 描述这一帧                          │
 │     frame.render_widget(Block::bordered(), area);           │
 │     frame.render_widget(Paragraph::new("..."), inner);      │
 │ })                                                          │
 └────────┬────────────────────────────────────────────────────┘
          │
          │ Frame::render_widget(w, area)  →  w.render(area, &mut current_buf)
          ▼
 ┌─────────────────────┐
 │ current Buffer (内存) │
 └────────┬────────────┘
          │ Terminal 比较 current vs previous
          ▼
 ┌─────────────────────┐
 │ 差异 Cell 列表       │
 └────────┬────────────┘
          │ Backend::draw(cells)
          ▼
 ┌─────────────────────┐
 │ 终端模拟器 (画面)   │
 └─────────────────────┘
```

## 5.8 一个验证理解的实验

下面这个例子用一帧画了**两层 widget**——外层 `Block`，内层 `Paragraph`——来直观感受"先后写入 buffer"是怎么回事：

```rust
fn ui(frame: &mut Frame) {
    let area = frame.area();

    // 先画外框
    let outer = Block::bordered().title(" 外层 ").style(Style::new().fg(Color::Blue));
    frame.render_widget(outer, area);

    // 再在内部区域画一个段落
    let inner_area = area.inner(Margin::new(2, 1));
    let para = Paragraph::new("注意：我画在外框内部，不会覆盖边框")
        .style(Style::new().fg(Color::Yellow));
    frame.render_widget(para, inner_area);
}
```

- 第一行先把 `area` 整块写满"外框"。
- 第二行把 `inner_area` 写成"段落"——它不会覆盖到外框，因为 inner_area 已经向内缩进。

如果你**故意**用 `area`（不是 inner_area）渲染段落，会发生什么？段落的左上角字符会覆盖外框的左上角字符——**后写的胜出**。这就是 buffer-based 渲染最直接的体感。

## 5.9 本章小结

- `Backend` ↔ 驱动；`Terminal` ↔ 双缓冲与 diff；`Frame` ↔ 一帧绘图板。
- 所有 widget 最终都是写 `Buffer`，"render"就是"把字塞进 buffer"。
- 立即模式靠双缓冲做高效更新，所以重绘整帧是廉价的。
- 自定义 widget 极其简单：实现 `Widget::render` 把内容塞进 buffer 即可。

接下来两章我们分别深入两大主题——**Widget 体系**（第 6 章）和**Layout 系统**（第 7 章）。

## 练习

1. 阅读 [`ratatui::buffer::Buffer`](https://docs.rs/ratatui/latest/ratatui/buffer/struct.Buffer.html) 文档，找出 `merge`、`reset` 这两个方法的用途。
2. 写一个 `Plus` widget：在区域中心画一个十字 (`+`)。在 `frame.render_widget` 调用它来观察。
3. 用 `TestBackend` 写一个最小测试：渲染一个 "Hi" Paragraph，断言 buffer 的 (0,0) 位置是 'H'。
