use std::{collections::HashMap, sync::Arc, time::Duration};

use telers::{
    event::{
        bases::{EventReturn, PropagateEventResult},
        telegram::HandlerResponse,
    },
    middlewares::outer::{Middleware, MiddlewareResult, Next},
    router::Response,
    types::Message,
    Request,
};
use tokio::sync::Mutex;

/// handler 通过 `Extension<Album>` 提取整个相册
#[derive(Clone, Debug)]
pub struct Album(pub Vec<Message>);

#[derive(Clone)]
pub struct MediaGroupCollector {
    delay: Duration,
    buffer: Arc<Mutex<HashMap<(i64, Box<str>), Vec<Message>>>>, // key: (chat_id, media_group_id)
}

impl MediaGroupCollector {
    #[must_use]
    pub fn new(delay: Duration) -> Self {
        Self {
            delay,
            buffer: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

impl Middleware for MediaGroupCollector {
    async fn call(&mut self, mut request: Request, next: Next) -> MiddlewareResult {
        let Some(message) = request.update.message().cloned() else {
            return next(request).await;
        };
        let Some(mgid) = message.media_group_id().map(Box::from) else {
            return next(request).await;
        };
        let key = (message.chat().id(), mgid);

        // 持锁完成(chat_id, mgid) 唯一，一般第一条到的就是组长。（mgid+caption 才是第一条）
        // 组长入组后开等待窗口；组员直接追加进组。
        let is_member = {
            let mut buf = self.buffer.lock().await;
            match buf.get_mut(&key) {
                // 组员：直接入组
                Some(group) => {
                    group.push(message.clone());
                    true
                }
                // 组长：入组
                None => {
                    buf.entry(key.clone()).or_default().push(message.clone());
                    false
                }
            }
        };

        if is_member {
            // 组员：Skip 而不是 Finish，避免吞掉传播
            return Ok(Response {
                request: request.clone(),
                propagate_result: PropagateEventResult::Handled(HandlerResponse {
                    request: request,
                    result: Ok(EventReturn::Skip),
                }),
            });
        }

        // 组长：等窗口，取相册，按 id 排序
        tokio::time::sleep(self.delay).await;
        let mut album = self.buffer.lock().await.remove(&key).unwrap_or_default();
        album.sort_by_key(|m| m.message_id()); // 稳定顺序

        request.extensions.insert(Album(album));
        next(request).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use telers::{types::Update, Bot, Request};

    /// 构造一条带 media_group_id 的图片消息（caption 可选）
    fn photo_request(message_id: i64, mgid: &str, caption: Option<&str>) -> Request {
        let mut message = serde_json::json!({
            "message_id": message_id,
            "date": 0,
            "chat": {"id": 1, "type": "private", "first_name": "t"},
            "media_group_id": mgid,
            "photo": [{"file_id": "f", "file_unique_id": "u", "width": 1, "height": 1}]
        });
        if let Some(caption) = caption {
            message["caption"] = caption.into();
        }
        let update: Update = serde_json::from_value(serde_json::json!({
            "update_id": message_id,
            "message": message,
        }))
        .expect("invalid update json");
        Request {
            bot: Bot::new("0:test"),
            update: Arc::new(update),
            context: Default::default(),
            extensions: Default::default(),
        }
    }

    /// 透传的 next：放行时结果是 Unhandled，可用于区分「吞掉」和「放行」
    fn passthrough_next() -> Next {
        Box::new(move |request: Request| {
            Box::pin(async move {
                Ok(Response {
                    request,
                    propagate_result: PropagateEventResult::Unhandled,
                })
            })
        })
    }

    fn assert_swalled(result: MiddlewareResult) {
        let response = result.unwrap();
        assert!(
            matches!(
                response.propagate_result,
                PropagateEventResult::Handled(HandlerResponse {
                    result: Ok(EventReturn::Skip),
                    ..
                })
            ),
            "expected member swallowed with Skip, got {:?}",
            response.propagate_result
        );
    }

    /// 组长带 caption：组员在窗口期内被吞，收齐整组且按 message_id 排序
    #[tokio::test]
    async fn caption_album_is_collected_and_sorted() {
        let mut collector = MediaGroupCollector::new(Duration::from_millis(100));

        // 组长 id=5，组员 id=2/3 晚到（乱序 id 验证排序）
        let mut leader_collector = collector.clone();
        let leader = tokio::spawn(async move {
            Middleware::call(
                &mut leader_collector,
                photo_request(5, "g1", Some("#发货")),
                passthrough_next(),
            )
            .await
            .unwrap()
        });

        tokio::time::sleep(Duration::from_millis(20)).await;
        assert_swalled(
            Middleware::call(
                &mut collector,
                photo_request(2, "g1", None),
                passthrough_next(),
            )
            .await,
        );
        assert_swalled(
            Middleware::call(
                &mut collector,
                photo_request(3, "g1", None),
                passthrough_next(),
            )
            .await,
        );

        let response = leader.await.unwrap();
        let album = response
            .request
            .extensions
            .get::<Album>()
            .expect("album extension missing");
        let ids: Vec<i64> = album.0.iter().map(|m| m.message_id()).collect();
        assert_eq!(ids, vec![2, 3, 5]);
        assert!(collector.buffer.lock().await.is_empty());
    }

    /// 无 caption 的相册也照常收集（collector 不做业务判断，正则在 handler）
    #[tokio::test]
    async fn album_without_caption_is_collected() {
        let mut collector = MediaGroupCollector::new(Duration::from_millis(50));

        let mut leader_collector = collector.clone();
        let leader = tokio::spawn(async move {
            let response = Middleware::call(
                &mut leader_collector,
                photo_request(5, "g2", None),
                passthrough_next(),
            )
            .await
            .unwrap();
            response
        });

        tokio::time::sleep(Duration::from_millis(20)).await;
        assert_swalled(
            Middleware::call(
                &mut collector,
                photo_request(2, "g2", None),
                passthrough_next(),
            )
            .await,
        );

        let response = leader.await.unwrap();
        let album = response
            .request
            .extensions
            .get::<Album>()
            .expect("album extension missing");
        assert_eq!(album.0.len(), 2);
    }

    /// 没有 media_group_id 的普通消息：完全不经 collector 处理
    #[tokio::test]
    async fn non_media_group_message_untouched() {
        let mut collector = MediaGroupCollector::new(Duration::from_millis(50));

        let update: Update = serde_json::from_value(serde_json::json!({
            "update_id": 1,
            "message": {
                "message_id": 1,
                "date": 0,
                "chat": {"id": 1, "type": "private", "first_name": "t"},
                "text": "hello"
            }
        }))
        .expect("invalid update json");
        let request = Request {
            bot: Bot::new("0:test"),
            update: Arc::new(update),
            context: Default::default(),
            extensions: Default::default(),
        };

        let response = Middleware::call(&mut collector, request, passthrough_next())
            .await
            .unwrap();
        assert!(matches!(
            response.propagate_result,
            PropagateEventResult::Unhandled
        ));
        assert!(response.request.extensions.get::<Album>().is_none());
    }
}
