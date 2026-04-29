//! 与 Anthropic Messages API 交互。
//!
//! 直接手写 SSE 解析（按 `\n\n` 切块，识别 `data: ` 前缀），
//! 这样不用额外引 eventsource-stream crate，依赖更轻。

use std::pin::Pin;

use bytes::Bytes;
use futures::stream::{Stream, StreamExt};
use reqwest::Client;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    pub content: String,
}

impl Message {
    pub fn user(text: impl Into<String>) -> Self {
        Self {
            role: Role::User,
            content: text.into(),
        }
    }
    pub fn assistant(text: impl Into<String>) -> Self {
        Self {
            role: Role::Assistant,
            content: text.into(),
        }
    }
}

/// 我们对外只关心两类事件：又来了一段文字、流结束。
#[derive(Debug)]
pub enum StreamEvent {
    Delta(String),
    End,
}

#[derive(Clone)]
pub struct Anthropic {
    client: Client,
    api_key: String,
    model: String,
    max_tokens: u32,
    system: Option<String>,
}

impl Anthropic {
    pub fn new(api_key: String, model: String, max_tokens: u32, system: Option<String>) -> Self {
        Self {
            client: Client::new(),
            api_key,
            model,
            max_tokens,
            system,
        }
    }

    /// 发起一次流式请求；返回的 Stream 每一项是 `Result<StreamEvent>`。
    pub async fn stream(
        &self,
        history: Vec<Message>,
    ) -> color_eyre::Result<
        Pin<Box<dyn Stream<Item = color_eyre::Result<StreamEvent>> + Send>>,
    > {
        #[derive(Serialize)]
        struct Req<'a> {
            model: &'a str,
            max_tokens: u32,
            stream: bool,
            #[serde(skip_serializing_if = "Option::is_none")]
            system: Option<&'a str>,
            messages: &'a [Message],
        }

        let body = Req {
            model: &self.model,
            max_tokens: self.max_tokens,
            stream: true,
            system: self.system.as_deref(),
            messages: &history,
        };

        let resp = self
            .client
            .post("https://api.anthropic.com/v1/messages")
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("content-type", "application/json")
            .json(&body)
            .send()
            .await?
            .error_for_status()?;

        let bytes_stream = resp.bytes_stream();
        Ok(Box::pin(parse_sse(bytes_stream)))
    }
}

/// 把字节流解析成 SSE 事件流。
fn parse_sse<S>(
    mut bytes: S,
) -> impl Stream<Item = color_eyre::Result<StreamEvent>> + Send
where
    S: Stream<Item = reqwest::Result<Bytes>> + Send + Unpin + 'static,
{
    async_stream::stream! {
        let mut buf = String::new();
        while let Some(chunk) = bytes.next().await {
            let chunk = match chunk {
                Ok(b) => b,
                Err(e) => {
                    yield Err(color_eyre::eyre::eyre!(e));
                    break;
                }
            };
            buf.push_str(&String::from_utf8_lossy(&chunk));

            // 一个完整 SSE event 以 "\n\n" 结束
            while let Some(idx) = buf.find("\n\n") {
                let event_text = buf[..idx].to_string();
                buf.drain(..=idx + 1);

                for line in event_text.lines() {
                    let Some(rest) = line.strip_prefix("data: ") else { continue };
                    let rest = rest.trim();
                    if rest.is_empty() || rest == "[DONE]" {
                        continue;
                    }
                    match serde_json::from_str::<RawEvent>(rest) {
                        Ok(re) => {
                            if let Some(out) = re.into_event() {
                                let is_end = matches!(out, StreamEvent::End);
                                yield Ok(out);
                                if is_end {
                                    return;
                                }
                            }
                        }
                        Err(e) => {
                            yield Err(color_eyre::eyre::eyre!(
                                "解析 SSE JSON 失败: {e} | payload = {rest}"
                            ));
                        }
                    }
                }
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum RawEvent {
    #[serde(rename = "content_block_delta")]
    BlockDelta { delta: Delta },
    #[serde(rename = "message_stop")]
    MessageStop,
    // Anthropic 还会发 message_start / ping / content_block_start/stop / message_delta 等，
    // 这里我们一概忽略。
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum Delta {
    #[serde(rename = "text_delta")]
    Text { text: String },
    #[serde(other)]
    Other,
}

impl RawEvent {
    fn into_event(self) -> Option<StreamEvent> {
        match self {
            RawEvent::BlockDelta {
                delta: Delta::Text { text },
            } => Some(StreamEvent::Delta(text)),
            RawEvent::MessageStop => Some(StreamEvent::End),
            _ => None,
        }
    }
}
