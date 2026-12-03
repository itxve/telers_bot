//! `/start` 处理器。

use telers::{
    event::telegram::HandlerResult,
    types::{Message, MessageShortcuts as _},
    Bot, Extension,
};

use crate::mfilter::smartregex::TextCaptures;

/// `/start`：回一句问候，确认 bot 在线。
pub async fn start(bot: Bot, message: Message) -> HandlerResult<()> {
    let name = message
        .from()
        .map(|user| &*user.first_name)
        .unwrap_or("friend");

    tracing::info!(chat_id = message.chat().id(), "received /start");

    bot.send(message.answer(format!("Hi, {name}! Bot is running. start")))
        .await?;
    Ok(())
}

/// `/hello`：回一句问候，确认 bot 在线。
pub async fn hello(bot: Bot, message: Message) -> HandlerResult<()> {
    let name = message
        .from()
        .map(|user| &*user.first_name)
        .unwrap_or("friend");

    tracing::info!(chat_id = message.chat().id(), "received /hello");

    bot.send(message.answer(format!("Hi, {name}! Bot is running. hello")))
        .await?;

    Ok(())
}

/// `/hello`：回一句问候，确认 bot 在线。
pub async fn hellomatch(
    bot: Bot,
    message: Message,
    Extension(matchtext): Extension<TextCaptures>,
) -> HandlerResult<()> {
    let matcktext = matchtext.0;
    tracing::info!(chat_id = message.chat().id(), "received /hello match");

    bot.send(message.answer(format!("Match Text, {:?}! ", matcktext)))
        .await?;

    Ok(())
}
