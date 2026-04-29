# 第 13 章 测试 TUI 应用

很多人觉得 TUI 没法测——它是个图形界面啊？其实正好相反：因为输出是字符 buffer，TUI 比 GUI 容易测得多。本章我们从 unit test 一直讲到 snapshot test。

## 13.1 测试金字塔在 TUI 里的样子

| 层级           | 测什么                                  | 工具                          |
| -------------- | --------------------------------------- | ----------------------------- |
| 单元测试       | `update(model, msg)` 后 model 是不是预期 | `#[test]`                     |
| 渲染测试       | view 渲染出来的 buffer 是不是预期        | `TestBackend` + `assert_buffer_eq!` |
| 快照测试       | 完整画面与"金标"快照比较                | `insta` + 文本对比             |
| 集成测试       | 启动整个二进制并用脚本驱动              | `expectrl` / `rexpect`        |

## 13.2 单元测试：测 update 函数

这是 MVU 模式带来的大礼物。给一个完全的小例子：

```rust
// src/model.rs
#[derive(Default, Debug, PartialEq)]
pub struct Model { pub counter: i32, pub quit: bool }

#[derive(Debug, Clone, Copy)]
pub enum Msg { Increment, Decrement, Reset, Quit }

pub fn update(m: &mut Model, msg: Msg) {
    match msg {
        Msg::Increment => m.counter += 1,
        Msg::Decrement => m.counter -= 1,
        Msg::Reset     => m.counter = 0,
        Msg::Quit      => m.quit = true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn increment_adds_one() {
        let mut m = Model::default();
        update(&mut m, Msg::Increment);
        assert_eq!(m.counter, 1);
    }

    #[test]
    fn quit_sets_flag() {
        let mut m = Model { counter: 5, quit: false };
        update(&mut m, Msg::Quit);
        assert!(m.quit);
        assert_eq!(m.counter, 5); // 不应被改
    }

    #[test]
    fn sequence() {
        let mut m = Model::default();
        for msg in [Msg::Increment, Msg::Increment, Msg::Decrement, Msg::Reset] {
            update(&mut m, msg);
        }
        assert_eq!(m.counter, 0);
    }
}
```

`cargo test` 跑得飞快。这种测试是写大型 TUI 的"刹车系统"——它让你重构时安心。

## 13.3 渲染测试：TestBackend

Ratatui 自带的 `TestBackend` 让我们在内存里渲染：

```rust
use ratatui::{prelude::*, widgets::*};
use ratatui::backend::TestBackend;

#[test]
fn paragraph_renders_text() {
    let backend = TestBackend::new(20, 3);
    let mut terminal = Terminal::new(backend).unwrap();

    terminal.draw(|f| {
        let p = Paragraph::new("Hello").block(Block::bordered());
        f.render_widget(p, f.area());
    }).unwrap();

    let buf = terminal.backend().buffer();
    // (1, 1) 是第一个内容字符（0,0 是边框）
    assert_eq!(buf[(1, 1)].symbol(), "H");
    assert_eq!(buf[(2, 1)].symbol(), "e");
}
```

### 13.3.1 用 `assert_buffer_eq!`

Ratatui 提供宏一次性比较整块 buffer：

```rust
use ratatui::buffer::Buffer;
use ratatui::assert_buffer_eq;

#[test]
fn paragraph_buffer_matches() {
    let backend = TestBackend::new(7, 3);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|f| {
        f.render_widget(Paragraph::new("hi").block(Block::bordered()), f.area());
    }).unwrap();

    let expected = Buffer::with_lines(vec![
        "┌─────┐",
        "│hi   │",
        "└─────┘",
    ]);
    assert_buffer_eq!(*terminal.backend().buffer(), expected);
}
```

`Buffer::with_lines(vec!["..."])` 直接把字符画出来对比，可读性极佳。注意：当涉及颜色或修饰符时，可能需要构造带 style 的 buffer——常见做法是直接断言关键字符即可，不必每次都和 style 比对。

## 13.4 快照测试：insta

随着 UI 越来越大，写"期望 buffer"会变得很烦。这时引入 [`insta`](https://insta.rs/)：

```toml
[dev-dependencies]
insta = "1"
```

```rust
fn render_snapshot(area: Rect, draw: impl FnOnce(&mut Frame)) -> String {
    use ratatui::backend::TestBackend;
    let backend = TestBackend::new(area.width, area.height);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(draw).unwrap();

    let buf = terminal.backend().buffer();
    let mut s = String::new();
    for y in 0..buf.area().height {
        for x in 0..buf.area().width {
            s.push_str(buf[(x, y)].symbol());
        }
        s.push('\n');
    }
    s
}

#[test]
fn welcome_screen_snapshot() {
    let snapshot = render_snapshot(Rect::new(0, 0, 30, 5), |f| {
        let p = Paragraph::new("Welcome to Ratatui!").block(Block::bordered().title(" Demo "));
        f.render_widget(p, f.area());
    });

    insta::assert_snapshot!(snapshot);
}
```

第一次跑 `cargo test` 会写一个 `*.snap.new` 文件；用 `cargo insta review` 接受快照后变成 `.snap`；之后再跑测试时若画面变化会失败。

## 13.5 模拟事件序列

测一个完整的"按下 j 然后选中第二项"是怎样？方法是把事件直接喂给 `handle_key`，再渲染对比：

```rust
#[test]
fn pressing_j_moves_selection_down() {
    let mut app = App::new(vec!["a".into(), "b".into(), "c".into()]);
    app.handle_key(KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE));
    assert_eq!(app.list_state.selected(), Some(1));
}
```

这避免了启动真实终端的复杂性。

## 13.6 端到端测试：rexpect / expectrl

有时候你真的想"启动二进制 + 模拟人按键"：

- [`rexpect`](https://crates.io/crates/rexpect)：基于 pty，能 send / expect 文本。
- [`expectrl`](https://crates.io/crates/expectrl)：跨平台版本，支持 Windows ConPTY。

```rust
let mut p = expectrl::spawn("./target/debug/my_tui").unwrap();
p.send("q").unwrap();         // 按 q
p.expect(expectrl::Eof).unwrap(); // 等程序退出
```

这类测试很慢、对终端环境有要求，但能验证最终用户路径。一般只用来覆盖**关键流程**，不要在 CI 里跑大批量。

## 13.7 性能基准 / 渲染时间

```bash
cargo bench
```

加 `criterion`：

```rust
use criterion::{criterion_group, criterion_main, Criterion};

fn bench_view(c: &mut Criterion) {
    c.bench_function("render 100x30 view", |b| {
        let mut t = Terminal::new(TestBackend::new(100, 30)).unwrap();
        let app = App::with_many_items(1000);
        b.iter(|| { let _ = t.draw(|f| app.view(f)); });
    });
}

criterion_group!(g, bench_view);
criterion_main!(g);
```

可以看出哪个 view 函数慢、改后是否回归。

## 13.8 实用断言库 helpers

Ratatui 社区有这些好东西：

- `Buffer::with_lines` —— 用字符画构造期望 buffer。
- `Buffer::diff(&other)` —— 列出哪几格不同；assert_buffer_eq! 失败时会用它高亮差异。
- `Cell::set_*` 链式 API —— 测试时构造期望 buffer 加 style 用。

## 13.9 本章小结

- 把状态变更逻辑写成纯函数 `update`，第一时间用 `#[test]` 覆盖。
- 用 `TestBackend` + `assert_buffer_eq!` 测渲染输出。
- 用 `insta` 做快照测试，UI 改动时显式 review。
- 对最终路径用 `rexpect`/`expectrl` 做 e2e（少量、关键）。
- 用 `criterion` 做性能基准，避免无声地变慢。

## 练习

1. 为第 12 章的 `PercentBar` 写两个测试：ratio=0.0 时全空；ratio=1.0 时全 `█`。
2. 给一个 `Tabs` widget 写快照测试，覆盖三种选中状态。
3. 用 `expectrl` 写一个 e2e 测试：启动你的 TUI，发送 `q`，断言进程在 1 秒内退出。
