# 附录 B TUI 调试技巧

TUI 程序最大的调试难点是：**stdout 已经被画面占了**——你 println! 直接破坏画面、看不见、或者污染 buffer 让 ratatui 出 bug。这一章给一组实用招数。

## B.1 永远不要在 TUI 里 println!

第一条铁律。包括：

- `println!` / `print!` / `eprintln!`（stderr 在某些终端也会打到画面上）
- `dbg!()`
- `panic!()`（信息会被画面覆盖）

正确做法是把所有日志重定向到文件 / 第二个 tty / 内存 buffer。

## B.2 用 tracing 写文件

最实用的方案。`Cargo.toml`：

```toml
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
tracing-appender = "0.2"
```

main.rs：

```rust
let appender = tracing_appender::rolling::never(".", "app.log");
let (writer, _guard) = tracing_appender::non_blocking(appender);

tracing_subscriber::fmt()
    .with_env_filter(tracing_subscriber::EnvFilter::from_default_env()) // 通过 RUST_LOG 控制
    .with_writer(writer)
    .with_target(false)
    .with_ansi(false)   // 文件里不要 ANSI 转义
    .init();
```

> 注意：把 `_guard` 保留到 main 退出。`tracing-appender` 是非阻塞的，guard drop 时会 flush。

然后开第二个终端：

```bash
tail -f app.log
```

打印用：

```rust
tracing::info!(?action, "received");
tracing::warn!(error = %e, "request failed");
tracing::trace!(state = ?model, "state after update");
```

控制级别：

```bash
RUST_LOG=warn cargo run
RUST_LOG=my_crate=trace,reqwest=info cargo run
```

## B.3 把日志输出到第二个 tty

老 Unix 玩法。先开个第二终端，运行 `tty`，得到 `/dev/ttys003`。然后：

```rust
let f = std::fs::OpenOptions::new().write(true).open("/dev/ttys003")?;
// 把它当作 writer
```

或者更简单：

```bash
cargo run 2> /dev/ttys003
```

把 stderr 输出到第二终端，stdout 保留给 TUI。

## B.4 panic 时一定要恢复终端

```rust
fn install_panic_hook() {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // 1. 恢复终端
        let _ = crossterm::terminal::disable_raw_mode();
        let _ = crossterm::execute!(std::io::stdout(), crossterm::terminal::LeaveAlternateScreen);
        // 2. 打默认 hook，把堆栈打到 stderr
        hook(info);
    }));
}
```

加上 color-eyre：

```rust
color_eyre::install()?;   // 接管 panic / Result 显示，给彩色 backtrace
```

如果忘了恢复，跑了一会发现整个终端不回显输入，敲：

```bash
reset
```

或者：

```bash
stty sane
```

可以救命。

## B.5 渲染调试：在角落画状态

打日志虽然全面，但有时你就想"把这一帧的某个值显示在屏幕上"。可以在角落画一行 debug overlay：

```rust
fn ui(frame: &mut Frame, app: &App) {
    // ... 正常渲染 ...

    if app.debug {
        let dbg = format!(" {:?} ", app.last_action);
        frame.render_widget(
            Paragraph::new(dbg).style(Style::new().on_red().fg(Color::White)),
            Rect { x: 0, y: 0, width: 40, height: 1 },
        );
    }
}
```

按 `D` 切换 `app.debug`。

## B.6 Buffer dump

想知道"这一帧到底渲染成什么了"？dump buffer：

```rust
fn dump_buffer(buf: &Buffer) -> String {
    let mut s = String::new();
    for y in 0..buf.area().height {
        for x in 0..buf.area().width {
            s.push_str(buf[(x, y)].symbol());
        }
        s.push('\n');
    }
    s
}

// 在 draw 之后:
terminal.draw(|f| app.view(f))?;
tracing::trace!("\n{}", dump_buffer(terminal.backend().buffer()));
```

在测试里，这个就是快照测试的基础（第 13 章）。

## B.7 IDE 友好：用 lib.rs

把核心逻辑放进 `src/lib.rs`，main.rs 只做 wiring。这样 unit test 都能在 IDE 里点"Run Test"运行；不需要启动整个 TUI。

```text
src/
├── main.rs       // 只是 wire 起 init / run / restore
├── lib.rs        // 模块导出
├── app.rs        // pub use
├── action.rs
└── ...
```

## B.8 模拟事件

调试某个奇怪的输入路径时，写一个 #[test]：

```rust
#[test]
fn pressing_backspace_in_search_pops_char() {
    let mut app = App::new();
    app.start_search();
    app.type_filter("abc");
    app.handle_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE));
    assert_eq!(app.filter, "ab");
}
```

让 bug 重现成可重复的失败用例，是修起来最快的方式。

## B.9 远程调试

SSH 上跑 TUI 时：

- TERM 环境变量很重要：`TERM=xterm-256color` 是好默认值。
- 如果颜色不对，可能是 termcap 数据库找不到，试 `TERM=xterm-truecolor` 或 `TERM=screen-256color`。
- `tmux` 内嵌 TUI 时，`tmux` 的 `default-terminal` 应当是 `screen-256color` 或更现代值；并 `set-option -g terminal-overrides ',*256col*:Tc'` 开启真彩色透传。

## B.10 看不见的字符

用 Braille marker、Box drawing 等 Unicode 字符时，如果终端字体不全，会显示 □ 或乱码。把字体换成 [Nerd Font](https://www.nerdfonts.com/) 几乎能解决所有此类问题。

## B.11 防止"再也回不来"的快捷键

调试模式打开了 `event::poll(Duration::from_secs(60))`？或者主循环不小心卡死了？退出之前给自己留后路：

- 永远监听 `Ctrl+C` → 设置 quit。
- 任何分支不要不可中断地 `.await`，要 `tokio::select!` 加上 cancel。

如果真卡死了：

```bash
killall claude-tui
# 然后
reset
```

## B.12 工具推荐

- [`bottom`](https://github.com/ClementTsang/bottom)：自己有问题时跑一下它，看 fps 表现，对照差距。
- [`viuer`](https://crates.io/crates/viuer)：在终端打印图片，调试图像协议时方便。
- [`vhs`](https://github.com/charmbracelet/vhs)：录制 TUI 操作生成 GIF 文档，写 README 用。
- [`asciinema`](https://asciinema.org/)：录终端会话，方便复盘 bug。

## B.13 最后的"侦探守则"

- **复现**：把"奇怪的现象"压缩到最小可复现脚本。
- **隔离**：是 update 错了还是 view 错了？分别测试。
- **打印**：用 tracing 把 action 流打出来，问题往往一眼可见。
- **恢复**：永远保证终端能 reset 回来；调试时多备一个终端窗口。

调通的过程其实和写普通 Rust 没差别——TUI 只是把 stdout 占了。一旦你有可靠的"日志通道"和"快照通道"，调试就回到了熟悉的领域。
