# 第 2 章 终端原理与 ANSI 转义序列

> 本章是"为什么"型章节。如果你只关心 Ratatui 用法，可以跳过；但当某天你的程序在某个终端上"花屏"或"颜色不对"时，本章会救你一命。

## 2.1 终端是什么？

我们口中的"终端"在现代计算机里其实是**三层叠加**的概念：

1. **物理终端**（teletype，TTY）：最早是一种带键盘和打印机的硬件设备，通过串口连接到主机。今天已经几乎绝迹，但它的名字（"tty"）保留在了 Linux 设备文件 `/dev/tty` 中。
2. **终端模拟器**（terminal emulator）：你电脑上看到的 Terminal.app、iTerm2、Alacritty、Windows Terminal、Kitty、Wezterm 等都是终端模拟器。它们模拟一个虚拟的 TTY，把按键转成字节传给程序，把程序输出的字节渲染成画面。
3. **shell**：bash、zsh、fish、PowerShell——这是运行在终端模拟器里、读取你的命令并执行的程序。**它不是终端**，只是终端里跑的一个普通进程。

理解这个分层非常重要。当我们写一个 TUI 程序：

- 我们的程序通过**stdin/stdout/stderr**和终端模拟器通信。
- stdin 拿到的是用户按键产生的字节流。
- stdout 写出的字节流被终端模拟器解析、显示在屏幕上。
- shell 这时候已经不在画面里——它通常等着我们的程序退出。

## 2.2 行模式 vs 原始模式（cooked / raw）

默认情况下，终端工作在 **cooked mode（行缓冲模式）**：

- 你按下"a"，终端模拟器先把字符回显到屏幕，但不会立即把它发给程序。
- 你按回车，终端才把整行（包括末尾的 `\n`）一次性传给程序。
- 你按 Backspace，终端会自己处理删除，程序根本看不到。

这种模式适合写 `read line` 风格的命令行程序，但 TUI 不行——TUI 需要：

- 按下"j"立刻让光标下移，不能等回车。
- 按 Ctrl-C 不能让操作系统直接发 SIGINT 杀死我们，而是由我们决定怎么处理。
- 不希望终端把按键回显到屏幕上（我们要自己绘制）。

所以 TUI 程序启动时必须切到 **raw mode（原始模式）**：禁用行缓冲、禁用回显、不再让 Ctrl-C 等控制键产生信号。

在 Rust 里我们用 `crossterm` 一行搞定：

```rust
use crossterm::terminal::{enable_raw_mode, disable_raw_mode};

fn main() -> std::io::Result<()> {
    enable_raw_mode()?;
    // ... 你的 TUI 主循环
    disable_raw_mode()?;
    Ok(())
}
```

⚠️ **必须在退出前 `disable_raw_mode`**，否则用户的 shell 会处于"按键不回显"的奇怪状态，看起来像终端坏了。后面我们会用 `Drop` 或 panic hook 保证一定会被恢复。

## 2.3 主屏 vs 备用屏（alternate screen）

打开 vim、less、htop 时，你会发现一个细节：**进入它们时整个终端被清空，退出时之前的命令历史完整地回来了**。这是怎么做到的？

终端模拟器维护了**两份屏幕缓冲区**：

- **主屏（main screen）**：你平时看到的输出、历史命令、可滚动。
- **备用屏（alternate screen）**：一块独立的、不可滚动的全屏画布。

进入备用屏的转义序列是 `\x1b[?1049h`，离开是 `\x1b[?1049l`。`crossterm` 封装为：

```rust
use crossterm::terminal::{EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::execute;
use std::io::stdout;

fn main() -> std::io::Result<()> {
    execute!(stdout(), EnterAlternateScreen)?;
    // 你的 TUI 主循环
    execute!(stdout(), LeaveAlternateScreen)?;
    Ok(())
}
```

绝大多数全屏 TUI 都会用备用屏，这样退出时不会污染用户的命令历史。

## 2.4 ANSI 转义序列速查

我们已经多次提到 ANSI 转义序列了，这里给一个最实用的速查表。所有序列都以 `ESC`（`\x1b`，等同 `\e`）开头：

### 2.4.1 光标控制

| 转义序列         | 含义                                    |
| ---------------- | --------------------------------------- |
| `\x1b[H`         | 光标移到 (1, 1)                         |
| `\x1b[<r>;<c>H`  | 光标移到第 r 行第 c 列（行列从 1 开始） |
| `\x1b[<n>A`      | 上移 n 行                               |
| `\x1b[<n>B`      | 下移 n 行                               |
| `\x1b[<n>C`      | 右移 n 列                               |
| `\x1b[<n>D`      | 左移 n 列                               |
| `\x1b[?25l`      | 隐藏光标                                |
| `\x1b[?25h`      | 显示光标                                |
| `\x1b[s`         | 保存光标位置                            |
| `\x1b[u`         | 恢复光标位置                            |

### 2.4.2 清屏

| 转义序列   | 含义                  |
| ---------- | --------------------- |
| `\x1b[2J`  | 清空整个屏幕          |
| `\x1b[K`   | 清空从光标到行尾      |
| `\x1b[0J`  | 清空从光标到屏幕末尾  |

### 2.4.3 颜色与样式（SGR）

```text
\x1b[<参数>m
```

最常用的参数：

| 参数 | 含义        | 参数 | 含义               |
| ---- | ----------- | ---- | ------------------ |
| 0    | 重置        | 30-37| 设置前景为标准 8 色 |
| 1    | 加粗        | 40-47| 设置背景为标准 8 色 |
| 3    | 斜体        | 90-97| 高亮前景 8 色       |
| 4    | 下划线      |100-107| 高亮背景 8 色       |
| 7    | 反色        |      |                    |

例如 `\x1b[1;31m` 表示加粗 + 红色前景，`\x1b[0m` 重置。

**256 色与真彩色（24-bit）**：

```text
\x1b[38;5;<n>m   前景色，n ∈ [0, 255]
\x1b[48;5;<n>m   背景色，n ∈ [0, 255]
\x1b[38;2;<r>;<g>;<b>m   前景真彩色
\x1b[48;2;<r>;<g>;<b>m   背景真彩色
```

绝大多数现代终端都支持真彩色。Ratatui 默认会优先用 24-bit 色。

## 2.5 一个手写的最小 TUI

让我们不用任何 TUI 框架，仅靠 `crossterm` 和原生转义序列写一个能"按 q 退出"的小程序，建立直觉：

```rust
// Cargo.toml
// [dependencies]
// crossterm = "0.28"

use std::io::{stdout, Write};
use crossterm::{
    cursor, event, execute,
    style::{Color, Print, ResetColor, SetForegroundColor},
    terminal::{
        self, Clear, ClearType,
        EnterAlternateScreen, LeaveAlternateScreen,
    },
};

fn main() -> std::io::Result<()> {
    // 1. 启用 raw mode + 进入备用屏 + 隐藏光标
    terminal::enable_raw_mode()?;
    let mut out = stdout();
    execute!(out, EnterAlternateScreen, cursor::Hide)?;

    // 2. 主循环
    let result = run(&mut out);

    // 3. 还原终端（无论 run 成功还是出错都要执行）
    execute!(out, cursor::Show, LeaveAlternateScreen)?;
    terminal::disable_raw_mode()?;

    result
}

fn run<W: Write>(out: &mut W) -> std::io::Result<()> {
    loop {
        // 清屏 + 光标回左上
        execute!(out, Clear(ClearType::All), cursor::MoveTo(0, 0))?;

        // 在 (5, 2) 处画一行带颜色的标题
        execute!(
            out,
            cursor::MoveTo(5, 2),
            SetForegroundColor(Color::Cyan),
            Print("Hello, raw TUI!  按 q 退出，按其他键看键码"),
            ResetColor,
        )?;

        // 阻塞读取一个事件
        if let event::Event::Key(k) = event::read()? {
            execute!(out, cursor::MoveTo(5, 4), Print(format!("你按了：{:?}", k)))?;
            if let event::KeyCode::Char('q') = k.code {
                break;
            }
            // 简单等一下让用户看到反馈
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    }
    Ok(())
}
```

跟着这段代码做：

```bash
cargo new tui_minimal
cd tui_minimal
# 把 Cargo.toml 加上 crossterm 依赖
cargo run
```

你会看到终端被清空，出现一行"Hello, raw TUI!"，按下任意键时显示对应的键码，按 `q` 退出，并且**退出时不会污染原有的命令行历史**。这就是 TUI 的最小框架。

## 2.6 这一章的核心要点

理解下面三件事，整本书的"魔法"就少了一半：

1. TUI 启动时三件事：**enable_raw_mode + EnterAlternateScreen + Hide cursor**。退出时反向恢复。
2. TUI 通过往 stdout 写**ANSI 转义序列**来更新画面，不是"重绘窗口"。
3. 终端模拟器之间存在差异，所以我们用 **crossterm**（或 termion / windows-console）做跨平台兼容层。

## 练习

1. 把上面的最小 TUI 跑起来，删除 `EnterAlternateScreen` 那一行后再运行，观察退出后的终端有什么不同。
2. 修改示例，让它在 (10, 5) 处用真彩色 RGB(255, 165, 0) 画一行橙色的"Rust!"。
3. 阅读 `crossterm::style::Stylize` trait 的文档，把上面用 `SetForegroundColor` + `Print` + `ResetColor` 三步走的写法换成更紧凑的链式调用。
