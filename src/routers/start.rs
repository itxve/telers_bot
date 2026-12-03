//! 命令路由：/start、/hello

use crate::handlers;
use crate::mfilter::smartregex::SmartRegex;

use telers::filters::Command;
use telers::{event::telegram::Handler, Router};

pub fn router() -> Router {
    Router::new("start")
        .on_message(|observer| {
            observer
                .register(
                    Handler::new(handlers::start::start)
                        .filter(Command::builder().command("start").build()),
                )
                .register(
                    Handler::new(handlers::start::hellomatch)
                        .filter(SmartRegex::new().captures(r"/@(.*)")),
                )
        })
        .on_message(|observer| {
            observer.register(
                Handler::new(handlers::start::hello)
                    .filter(Command::builder().command("hello").build()),
            )
        })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use telers::{filters::Command, types::Update, Bot, Request};

    fn request(text: &str) -> Request {
        let json = serde_json::json!({
            "update_id": 1,
            "message": {
                "message_id": 1,
                "date": 0,
                "chat": {"id": 1, "type": "private", "first_name": "t"},
                "text": text
            }
        });
        let update: Update = serde_json::from_value(json).expect("invalid update json");
        Request {
            bot: Bot::new("0:test"),
            update: Arc::new(update),
            context: Default::default(),
            extensions: Default::default(),
        }
    }

    /// 与 router() 中完全一致的 filter 构造
    fn filters() -> (Command, Command) {
        (
            Command::builder().command("start").build(),
            Command::builder().command("echo").build(),
        )
    }

    #[tokio::test]
    async fn two_command_filters_coexist() {
        let (mut f_start, mut f_echo) = filters();

        // /start 只命中 start filter
        let mut req = request("/start");
        assert!(telers::Filter::check(&mut f_start, &mut req).await.unwrap());
        assert!(!telers::Filter::check(&mut f_echo, &mut req).await.unwrap());

        // /echo 只命中 echo filter
        let mut req = request("/echo");
        assert!(telers::Filter::check(&mut f_echo, &mut req).await.unwrap());
        assert!(!telers::Filter::check(&mut f_start, &mut req).await.unwrap());

        // 普通文本两个都不命中
        let mut req = request("hello");
        assert!(!telers::Filter::check(&mut f_start, &mut req).await.unwrap());
        assert!(!telers::Filter::check(&mut f_echo, &mut req).await.unwrap());
    }
}
