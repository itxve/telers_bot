use crate::mfilter::smartregex::TextCaptures;
use crate::middleware::mediagroup::Album;

use telers::event::{telegram::HandlerResult, EventReturn};
use telers::types::{MessageShortcuts, Update};
use telers::{Bot, Extension};
/// SmartRegex 的匹配文本来源：相册组长的 caption（模型：第一条必有 caption + mgid）
pub fn album_caption(update: &Update) -> Option<String> {
    update
        .message()
        .and_then(|m| m.caption().map(str::to_owned))
}

pub async fn on_album(
    bot: Bot,
    Extension(album): Extension<Album>,
    // SmartRegex.captures 命中时注入的捕获组：caps.0[0]=整个匹配，之后是各分组
    Extension(caps): Extension<TextCaptures>,
    message: telers::types::Message,
) -> HandlerResult {
    let log = format!(
        "收到相册，共 {} 张/段  text:{}  captures:{:?}",
        album.0.len(),
        message.caption().unwrap_or_default(),
        caps.0
    );
    println!("{:?}", log.clone());
    bot.send(message.answer(log)).await?;
    // album.0 就是相册全部消息，message 是第一条
    // Skip = 继续尝试后面的 handler（on_album_new 也要处理）；不想往下传就改回 Finish
    Ok(EventReturn::Skip)
}

pub async fn on_album_new(
    bot: Bot,
    Extension(album): Extension<Album>,
    // SmartRegex.captures 命中时注入的捕获组：caps.0[0]=整个匹配，之后是各分组
    Extension(caps): Extension<TextCaptures>,
    message: telers::types::Message,
) -> HandlerResult {
    let log = format!(
        "new收到相册，共 {} 张/段  text:{}  captures:{:?}",
        album.0.len(),
        message.caption().unwrap_or_default(),
        caps.0[1]
    );
    println!("{:?}", log.clone());
    bot.send(message.answer(log)).await?;
    // album.0 就是相册全部消息，message 是第一条
    Ok(EventReturn::Finish)
}
