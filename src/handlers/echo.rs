//! 正则命中消息的处理。

use telers::{
    event::{telegram::HandlerResult, EventReturn},
    types::{Message, MessageShortcuts as _},
    Bot,
};

/// `^cid (.*)`：提取参数并回显。
pub async fn echo(bot: Bot, message: Message) -> HandlerResult {
    tracing::info!(
        chat_id = message.chat().id(),
        text = crate::filters::message_text(&message).unwrap_or(""),
        "echo message"
    );
    let text = crate::filters::message_text(&message).unwrap_or_default();

    tracing::info!(
        chat_id = message.chat().id(),
        text = text,
        "received echo command"
    );

    bot.send(message.answer(format!("echo: {text}"))).await?;

    tracing::info!(
        chat_id = message.chat().id(),
        text = text,
        "echo reply sent"
    );

    Ok(EventReturn::Finish)
}
