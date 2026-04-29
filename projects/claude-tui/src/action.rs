//! 应用消息（第 10 章 MVU 模式里的 Msg / Action）。

use crossterm::event::KeyEvent;

#[derive(Debug)]
pub enum Action {
    /// 周期性 tick，用于光标闪烁等动画
    Tick,
    /// 按键事件
    Key(KeyEvent),
    /// 用户提交：发送一段消息
    Send(String),
    /// 流式 token：assistant 又吐出一段文字
    AssistantDelta(String),
    /// 流式结束
    AssistantDone,
    /// 流式过程中出错
    AssistantError(String),
    /// 用户取消当前生成
    Cancel,
}
