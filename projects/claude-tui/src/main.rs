//! claude-tui —— 教程第 16 章配套实战项目
//!
//! 一个调用 Anthropic Messages API 的流式 TUI 聊天客户端。
//!
//! 跑起来：
//!     export ANTHROPIC_API_KEY=sk-ant-...
//!     cargo run -p claude-tui
//!
//! 也可以在 `~/.config/claude-tui/config.toml` 写：
//!     api_key = "sk-ant-..."
//!     model = "claude-sonnet-4-6"
//!     system = "你是一个简洁、有耐心的助手。"
//!     max_tokens = 4096

mod action;
mod app;
mod chat;
mod config;
mod tui;
mod ui;

#[tokio::main]
async fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;

    // 日志写文件
    let appender = tracing_appender::rolling::never(".", "claude-tui.log");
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

    let cfg = config::Config::load()?;
    tui::install_panic_hook();
    let mut terminal = tui::init()?;
    let result = app::run(&mut terminal, cfg).await;
    tui::restore()?;
    result
}
