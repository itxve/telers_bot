//! 相册路由：MediaGroupCollector 不做业务判断，所有相册都收整组；
//! 业务正则在 handler 的 filter（SmartRegex）里做。

use std::time::Duration;

use crate::handlers;
use crate::mfilter::smartregex::SmartRegex;

use crate::middleware::mediagroup::MediaGroupCollector;

use telers::enums;
use telers::filters::{ChatType, SmartFilter};
use telers::{event::telegram::Handler, Router};

pub fn router() -> Router {
    Router::new("album").on_message(|observer| {
        observer
            // MediaGroupCollector 不做业务判断：所有相册都收整组
            .register_outer_middleware(MediaGroupCollector::new(Duration::from_millis(500)))
            // observer.filter 是真的所有Handler要注意
            // Handler.filter 有自己的filter
            .filter(ChatType::many([
                enums::ChatType::Private,
                // enums::ChatType::Supergroup,
                // enums::ChatType::Group,
            ]))
            .register(
                Handler::new(handlers::album::on_album)
                    // album 处理器没加Option 这里过滤了 （偷懒了）
                    .filter(SmartFilter::media_group_id().is_some())
                    .filter(
                        SmartRegex::new()
                            .text_from(handlers::album::album_caption)
                            .captures(r"#(.*)"),
                    ),
            )
            .register(
                Handler::new(handlers::album::on_album_new)
                    .filter(SmartFilter::media_group_id().is_some())
                    .filter(
                        SmartRegex::new()
                            .text_from(handlers::album::album_caption)
                            .captures(r"@(.*)"),
                    ),
            )
    })
}
