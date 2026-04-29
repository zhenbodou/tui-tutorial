# 第 8 章 样式、颜色与主题

让 TUI"好看"主要靠两件事：**配色**和**留白**。本章重点讲前者——Ratatui 的样式系统。

## 8.1 Style：样式三元素

```rust
pub struct Style {
    pub fg: Option<Color>,
    pub bg: Option<Color>,
    pub underline_color: Option<Color>,
    pub add_modifier: Modifier,
    pub sub_modifier: Modifier,
}
```

我们日常关注的就是 **fg（前景）**、**bg（背景）**、**modifier（修饰：粗体、斜体、下划线、闪烁、反色…）**。

构造样式有三种风格：

```rust
// 1. 链式
let s1 = Style::new().fg(Color::Red).bg(Color::Black).bold();

// 2. 字面量（需要 use ratatui::style::Stylize）
let s2 = "ERROR".red().on_black().bold();

// 3. 直接组装（少见）
let s3 = Style {
    fg: Some(Color::Red),
    add_modifier: Modifier::BOLD,
    ..Default::default()
};
```

## 8.2 Color：终端颜色的几个层级

```rust
pub enum Color {
    Reset,
    Black, Red, Green, Yellow, Blue, Magenta, Cyan, Gray,
    DarkGray, LightRed, LightGreen, LightYellow,
    LightBlue, LightMagenta, LightCyan, White,
    Indexed(u8),       // 256 色调色板
    Rgb(u8, u8, u8),   // 24-bit 真彩色
}
```

### 8.2.1 用名字色还是 RGB？

- **名字色**（`Color::Red` 等）：会跟随用户终端主题——在浅色主题下显示成"主题里的红"，在深色主题下显示成"主题里的红"。**对配色师友好**，对**喜欢自定义主题的用户**特别友好。
- **RGB**（`Color::Rgb(255, 165, 0)`）：永远是这个颜色，不受用户主题影响。**适合品牌色、Logo、关键状态**。

经验法则：

- 普通文字、边框、未激活状态 → 名字色（`Gray`、`Reset`、`White`）
- 状态高亮（成功 / 失败 / 警告）→ 名字色（`Green` / `Red` / `Yellow`）
- 明确的视觉锚点（标题色、品牌色）→ RGB

## 8.3 Modifier：粗体、斜体、下划线…

```rust
Modifier::BOLD
Modifier::DIM
Modifier::ITALIC
Modifier::UNDERLINED
Modifier::SLOW_BLINK
Modifier::RAPID_BLINK
Modifier::REVERSED
Modifier::HIDDEN
Modifier::CROSSED_OUT
```

注意：

- 闪烁（`SLOW_BLINK`、`RAPID_BLINK`）很多终端不实现。
- 斜体（`ITALIC`）大部分现代终端支持，但不要在中文上指望它能渲染好看。
- `REVERSED` 是 TUI 选中态的"祖传写法"——交换前后景色。

## 8.4 样式叠加规则

Ratatui 的样式遵循"**子覆盖父**"的合并规则：

- 在外层 `Block` 上设置 `style(Style::new().fg(Color::White))`。
- 内层 `Paragraph` 不设 fg → 继承 `White`。
- 内层 `Paragraph` 设 `Style::new().fg(Color::Red)` → 覆盖为 `Red`。

理解这一点后，我们可以在最外层 widget 上设"基色调"，在内部按需覆盖。

## 8.5 字面量加样式：Stylize trait

`use ratatui::style::Stylize` 之后：

```rust
let s = "Hello".green().bold().on_black();
let line = Line::from(vec![
    "[".dim(),
    "OK".green(),
    "] ".dim(),
    "操作成功".bold(),
]);
```

非常适合写日志、状态行。

## 8.6 设计一个统一的"主题"

成长到中等规模 TUI 时你会发现样式散落在各处，难以统一改色。最常见的解决方法是建一个 `theme` 模块：

```rust
// src/theme.rs
use ratatui::style::{Color, Modifier, Style};

pub struct Theme {
    pub fg:        Color,
    pub bg:        Color,
    pub border:    Color,
    pub accent:    Color,
    pub error:     Color,
    pub warning:   Color,
    pub success:   Color,
    pub muted:     Color,
}

impl Theme {
    pub const fn dark() -> Self {
        Self {
            fg:      Color::Rgb(220, 220, 220),
            bg:      Color::Rgb(20,  20,  25),
            border:  Color::Rgb(80,  80,  90),
            accent:  Color::Rgb(127, 220, 255),
            error:   Color::Rgb(255, 99,  71),
            warning: Color::Rgb(255, 215, 0),
            success: Color::Rgb(80,  220, 120),
            muted:   Color::Rgb(120, 120, 130),
        }
    }

    pub fn block_style(&self) -> Style {
        Style::default().fg(self.border)
    }

    pub fn title_style(&self) -> Style {
        Style::default().fg(self.accent).add_modifier(Modifier::BOLD)
    }

    pub fn selection_style(&self) -> Style {
        Style::default().bg(self.accent).fg(self.bg).add_modifier(Modifier::BOLD)
    }
}
```

然后在 App 里持有一个 `theme: Theme`，所有 widget 都引用 `self.theme.xxx_style()`。改色只改一处。

## 8.7 主题与配置：从 TOML 加载

如果你要做一个让用户自定义主题的工具，常见做法是用 `serde` + TOML：

```toml
# config.toml
[theme]
fg = "#dcdcdc"
bg = "#141419"
accent = "#7fdcff"
error = "#ff6347"
```

```rust
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct ThemeConfig {
    fg: String,
    bg: String,
    accent: String,
    error: String,
}

fn parse_color(s: &str) -> Option<ratatui::style::Color> {
    let s = s.strip_prefix('#')?;
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some(ratatui::style::Color::Rgb(r, g, b))
}
```

然后用 `toml::from_str(&fs::read_to_string(path)?)` 反序列化到 `ThemeConfig`，再转 `Theme`。

## 8.8 跨终端兼容性提示

- 如果你的目标用户中可能有人使用**老的 Windows cmd**（不是 Windows Terminal），它对 24-bit 色支持差，请避免重度使用 RGB。
- 一些终端不支持斜体/下划线/反色——退化时只是少了点效果，不会崩溃。
- `Color::Reset` 表示"用终端默认色"——在写"暗黑/明亮"双主题时非常有用：让用户的终端主题决定底色。

## 8.9 实战：给一个 List 加状态高亮

把所有这些组合起来：

```rust
use ratatui::{prelude::*, widgets::*, style::Stylize};

fn ui(frame: &mut Frame, items: &[Item], state: &mut ListState) {
    let theme = crate::theme::Theme::dark();

    let rows: Vec<ListItem> = items
        .iter()
        .map(|it| {
            let icon = match it.status {
                Status::Ok      => "✓".fg(theme.success),
                Status::Warn    => "!".fg(theme.warning),
                Status::Error   => "✗".fg(theme.error),
                Status::Pending => "·".fg(theme.muted),
            };
            ListItem::new(Line::from(vec![icon, " ".into(), it.name.clone().into()]))
        })
        .collect();

    let list = List::new(rows)
        .block(
            Block::bordered()
                .title(Line::from(" 任务列表 ".bold()))
                .style(theme.block_style())
                .title_style(theme.title_style()),
        )
        .highlight_style(theme.selection_style())
        .highlight_symbol("➤ ");

    frame.render_stateful_widget(list, frame.area(), state);
}
```

跑起来后，每一行前面有不同颜色的状态符号，被选中的行有醒目的 accent 色背景，整体配色由 `Theme` 集中控制。

## 8.10 本章小结

- `Style` = fg + bg + modifier。
- `Color` 名字色跟主题，RGB 永远固定。
- 用 `Stylize` trait 让 `&str` 直接 `.red().bold()`。
- 中等规模项目应当抽出一个 `Theme` 模块统一管理颜色。
- 用 serde 加载 TOML 即可让用户自定义主题。

## 练习

1. 给上面的 Theme 加一个 `light()` 主题，实现一个按 `t` 在亮 / 暗主题之间切换的 demo。
2. 写一个 widget，它把传入字符串中所有数字渲染成 `accent` 色，其它字符渲染成 `fg`。提示：用 `Line::from(vec![Span...])` 拼接。
3. 阅读 `ratatui::style::palette::tailwind` 模块，理解为什么 Ratatui 内置了 Tailwind 配色。
