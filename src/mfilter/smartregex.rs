//! 过滤器：把 mtgbot @ChatMapping 的 value / chatTypes 语义搬到 telers。
//! 正则用整串匹配，等价 Java 的 Matcher.matches()（不是 find）。

use regex::Regex;
use std::{convert::Infallible, future::Future};
use telers::{
    filters::{Filter, FilterResult},
    types::Message,
    types::Update,
    Request,
};

/// 取匹配文本：正文优先，没有就取 caption（媒体组走 caption）
pub fn message_text(msg: &Message) -> Option<&str> {
    msg.text().or_else(|| msg.caption())
}

/// 正则捕获组，handler 通过 `Extension<TextCaptures>` 直接提取。
/// `caps.0[0]` 是整个匹配，`caps.0[1..]` 依次是各分组（未参与匹配的组为空串）。
#[derive(Clone, Debug)]
pub struct TextCaptures(pub Vec<String>);

/// 链式 builder 风格的正则 filter（对标 SmartFilter 的用法，通用、不绑定任何业务类型）：
///
/// - 文本来源：默认 `text().or(caption())`，可用 `.text_from(f)` 从整个 Update 自定义
/// - `.captures(re)`：追加正则并把捕获组注入 `Extension<TextCaptures>`，
///   handler 直接提取，不用再自己跑正则
///
/// ```ignore
/// .filter(SmartRegex::new().text_from(album_caption).captures(r"@(\S+)"))
/// ```
#[derive(Clone)]
pub struct SmartRegex {
    source: TextSource,
    patterns: Vec<Regex>,
    captures: Option<Regex>,
}

/// 匹配哪段文本
#[derive(Clone, Copy, Default)]
enum TextSource {
    /// 正文优先、caption 兜底（默认）
    #[default]
    TextOrCaption,
    /// 自定义来源：从整个 Update 提取（如相册组长的 caption）
    FromUpdate(fn(&Update) -> Option<String>),
}

impl SmartRegex {
    pub fn new() -> Self {
        Self {
            source: TextSource::default(),
            patterns: Vec::new(),
            captures: None,
        }
    }

    /// 自定义文本来源：传 `fn(&Update) -> Option<String>`，从整个 Update 提取
    /// （如相册场景取组长的 caption）
    #[must_use]
    pub fn text_from(mut self, f: fn(&Update) -> Option<String>) -> Self {
        self.source = TextSource::FromUpdate(f);
        self
    }

    /// 追加一条正则（is_match 语义）
    #[must_use]
    pub fn pattern(mut self, re: &str) -> Self {
        self.patterns.push(Regex::new(re).expect("invalid regex"));
        self
    }

    /// 追加一条带捕获组的正则：命中后把分组注入 `TextCaptures`
    #[must_use]
    pub fn captures(mut self, re: &str) -> Self {
        self.captures = Some(Regex::new(re).expect("invalid regex"));
        self.pattern(re)
    }
}

impl Default for SmartRegex {
    fn default() -> Self {
        Self::new()
    }
}

impl<Client> Filter<Client> for SmartRegex
where
    Client: Send + Sync + 'static,
{
    type Error = Infallible;

    fn check(
        &mut self,
        request: &mut Request<Client>,
    ) -> impl Future<Output = FilterResult<Self::Error>> + Send {
        // FromUpdate 需要整个 Update；默认变体从 message() 里取
        let text: Option<String> = match self.source {
            TextSource::FromUpdate(f) => f(&request.update),
            TextSource::TextOrCaption => request
                .update
                .message()
                .and_then(message_text)
                .map(str::to_owned),
        };
        let matched = text
            .map(|text| {
                if !self.patterns.iter().all(|re| re.is_match(&text)) {
                    return false;
                }
                // 命中：用捕获组正则提取并注入（有 .captures() 才注）
                if let Some(re) = &self.captures {
                    if let Some(c) = re.captures(&text) {
                        let groups: Vec<String> = c
                            .iter()
                            .map(|g| g.map(|m| m.as_str().to_owned()).unwrap_or_default())
                            .collect();
                        request.extensions.insert(TextCaptures(groups));
                    }
                }
                true
            })
            .unwrap_or(false);
        std::future::ready(Ok(matched))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use telers::{filters::SmartFilter, Bot, Request};

    /// 构造一条私聊文本消息的 Request
    fn request(text: &str) -> Request {
        let json = serde_json::json!({
            "update_id": 1,
            "message": {
                "message_id": 1,
                "date": 0,
                "chat": {"id": 1, "type": "private", "first_name": "t"},
                "from": {"id": 1, "is_bot": false, "first_name": "t"},
                "text": text
            }
        });
        let update: telers::types::Update =
            serde_json::from_value(json).expect("invalid update json");
        Request {
            bot: Bot::new("0:test"),
            update: Arc::new(update),
            context: Default::default(),
            extensions: Default::default(),
        }
    }

    #[tokio::test]
    async fn smart_filter_starts_with_cid() {
        let mut req = request("cid abc");
        let mut filter = SmartFilter::text().starts_with("cid");
        let res = Filter::check(&mut filter, &mut req).await.unwrap();
        assert!(res, "cid abc should match starts_with(cid)");
    }

    #[tokio::test]
    async fn smart_filter_rejects_start() {
        let mut req = request("/start");
        let mut filter = SmartFilter::text().starts_with("cid");
        let res = Filter::check(&mut filter, &mut req).await.unwrap();
        assert!(!res, "/start should not match starts_with(cid)");
    }

    /// SmartRegex.captures：命中即注入捕获组
    #[tokio::test]
    async fn smart_regex_captures_inject() {
        let mut req = request("#发货 100");
        let mut filter = SmartRegex::new().captures(r"#(\S+)\s+(.*)");
        assert!(Filter::check(&mut filter, &mut req).await.unwrap());
        let caps = req
            .extensions
            .get::<TextCaptures>()
            .expect("captures missing");
        assert_eq!(caps.0, vec!["#发货 100", "发货", "100"]);
    }
}
