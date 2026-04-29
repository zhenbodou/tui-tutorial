//! 应用主循环：消息通道 + 流式生成 + 取消。

use std::time::Duration;

use crossterm::event::{Event, EventStream, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use futures::StreamExt;
use ratatui::{
    backend::Backend,
    layout::{Constraint, Layout},
    Frame, Terminal,
};
use tokio::sync::mpsc::{self, UnboundedSender};
use tokio::time::interval;
use tokio_util::sync::CancellationToken;
use tui_textarea::TextArea;

use crate::action::Action;
use crate::chat::{Anthropic, Message, StreamEvent};
use crate::config::Config;
use crate::ui::{
    history::{HistoryView, Status},
    input,
};

pub struct App {
    cfg: Config,
    api: Anthropic,
    history: Vec<Message>,
    streaming: Option<String>,
    error: Option<String>,
    ta: TextArea<'static>,
    cancel: Option<CancellationToken>,
    quit: bool,
}

impl App {
    pub fn new(cfg: Config) -> color_eyre::Result<Self> {
        let api = Anthropic::new(
            cfg.api_key()?.to_string(),
            cfg.model().to_string(),
            cfg.max_tokens,
            cfg.system.clone(),
        );
        let mut ta = TextArea::default();
        ta.set_placeholder_text("和 Claude 说点什么…  (Enter 发送 / Shift-Enter 换行)");
        Ok(Self {
            cfg,
            api,
            history: vec![],
            streaming: None,
            error: None,
            ta,
            cancel: None,
            quit: false,
        })
    }

    fn handle_key(&mut self, k: KeyEvent, tx: &UnboundedSender<Action>) {
        if k.kind != KeyEventKind::Press {
            return;
        }
        match (k.code, k.modifiers) {
            // 全局退出：Ctrl-C
            (KeyCode::Char('c'), KeyModifiers::CONTROL) => self.quit = true,

            // 取消正在生成的流；如果当前没有流，按 Esc 不退出
            (KeyCode::Esc, _) => {
                if let Some(token) = self.cancel.take() {
                    token.cancel();
                    let _ = tx.send(Action::Cancel);
                }
            }

            // Shift-Enter 换行
            (KeyCode::Enter, m) if m.contains(KeyModifiers::SHIFT) => {
                self.ta.insert_newline();
            }

            // Enter 发送
            (KeyCode::Enter, _) => {
                let text = self.ta.lines().join("\n").trim().to_string();
                if text.is_empty() || self.cancel.is_some() {
                    return;
                }
                self.reset_textarea();
                let _ = tx.send(Action::Send(text));
            }

            _ => {
                self.ta.input(k);
            }
        }
    }

    fn reset_textarea(&mut self) {
        self.ta = TextArea::default();
        self.ta
            .set_placeholder_text("和 Claude 说点什么…  (Enter 发送 / Shift-Enter 换行)");
    }

    fn send(&mut self, text: String, tx: UnboundedSender<Action>) {
        self.history.push(Message::user(text));
        self.streaming = Some(String::new());
        self.error = None;

        let token = CancellationToken::new();
        self.cancel = Some(token.clone());

        let api = self.api.clone();
        let history = self.history.clone();

        tokio::spawn(async move {
            let result: color_eyre::Result<()> = async {
                let mut stream = api.stream(history).await?;
                loop {
                    let next = tokio::select! {
                        _ = token.cancelled() => None,
                        n = stream.next() => n,
                    };
                    let Some(item) = next else { break };
                    match item? {
                        StreamEvent::Delta(t) => {
                            let _ = tx.send(Action::AssistantDelta(t));
                        }
                        StreamEvent::End => {
                            let _ = tx.send(Action::AssistantDone);
                            return Ok(());
                        }
                    }
                }
                Ok(())
            }
            .await;

            if let Err(e) = result {
                let _ = tx.send(Action::AssistantError(e.to_string()));
            }
        });
    }

    fn handle_action(&mut self, act: Action, tx: &UnboundedSender<Action>) {
        match act {
            Action::Tick => {}
            Action::Key(k) => self.handle_key(k, tx),
            Action::Send(text) => self.send(text, tx.clone()),
            Action::AssistantDelta(t) => {
                if let Some(buf) = self.streaming.as_mut() {
                    buf.push_str(&t);
                }
            }
            Action::AssistantDone => {
                if let Some(buf) = self.streaming.take() {
                    self.history.push(Message::assistant(buf));
                }
                self.cancel = None;
            }
            Action::AssistantError(e) => {
                if let Some(buf) = self.streaming.take() {
                    if !buf.is_empty() {
                        self.history.push(Message::assistant(buf));
                    }
                }
                self.error = Some(e);
                self.cancel = None;
            }
            Action::Cancel => {
                if let Some(buf) = self.streaming.take() {
                    if !buf.is_empty() {
                        self.history
                            .push(Message::assistant(format!("{} [已取消]", buf)));
                    }
                }
                self.error = Some("已取消".to_string());
                self.cancel = None;
            }
        }
    }

    pub fn view(&mut self, frame: &mut Frame) {
        let [history_area, input_area] =
            Layout::vertical([Constraint::Min(0), Constraint::Length(7)]).areas(frame.area());

        let buf = self.streaming.as_deref().unwrap_or("");
        let status = if self.cancel.is_some() {
            Status::Streaming
        } else if let Some(e) = &self.error {
            Status::Error(e)
        } else {
            Status::Idle
        };

        HistoryView {
            messages: &self.history,
            assistant_buffer: buf,
            status,
            model: self.cfg.model(),
        }
        .render(frame, history_area);

        let hint = match (&self.cancel, &self.error) {
            (Some(_), _) => "Esc 取消生成 | Ctrl-C 退出",
            (None, Some(_)) => "Enter 重新发送 | Ctrl-C 退出",
            _ => "Enter 发送 | Shift-Enter 换行 | Ctrl-C 退出",
        };
        input::render(frame, input_area, &self.ta, hint);
    }
}

pub async fn run<B: Backend>(terminal: &mut Terminal<B>, cfg: Config) -> color_eyre::Result<()> {
    let mut app = App::new(cfg)?;
    let (tx, mut rx) = mpsc::unbounded_channel::<Action>();

    // 1. 键盘事件
    {
        let tx = tx.clone();
        tokio::spawn(async move {
            let mut events = EventStream::new();
            while let Some(Ok(ev)) = events.next().await {
                if let Event::Key(k) = ev {
                    if tx.send(Action::Key(k)).is_err() {
                        break;
                    }
                }
            }
        });
    }

    // 2. tick（用于将来加光标闪烁等动画）
    {
        let tx = tx.clone();
        tokio::spawn(async move {
            let mut t = interval(Duration::from_millis(150));
            loop {
                t.tick().await;
                if tx.send(Action::Tick).is_err() {
                    break;
                }
            }
        });
    }

    // 主循环
    while let Some(action) = rx.recv().await {
        app.handle_action(action, &tx);
        terminal.draw(|f| app.view(f))?;
        if app.quit {
            break;
        }
    }
    Ok(())
}
