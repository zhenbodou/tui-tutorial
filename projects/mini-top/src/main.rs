//! mini-top —— 教程第 15 章配套实战项目
//!
//! 一个仿 htop 的轻量任务管理器：CPU/Mem 实时折线 + 进程表。
//!
//! 跑起来：`cargo run -p mini-top`
//!
//! 日志会写到当前工作目录下的 `mini-top.log`（设置 `RUST_LOG=mini_top=debug` 控制级别）。

mod app;
mod system;
mod theme;
mod tui;
mod widgets;

#[tokio::main]
async fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;

    // 日志输出到文件，避免污染 TUI 画面
    let appender = tracing_appender::rolling::never(".", "mini-top.log");
    let (writer, _guard) = tracing_appender::non_blocking(appender);
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_writer(writer)
        .with_ansi(false)
        .with_target(false)
        .init();

    tui::install_panic_hook();
    let mut terminal = tui::init()?;
    let result = app::run(&mut terminal).await;
    tui::restore()?;
    result
}
