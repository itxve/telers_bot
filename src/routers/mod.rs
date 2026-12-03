//! telers 用 Router 树代替注解扫描：message / callback / inline 各挂各的 observer。
//! 按业务模块拆子 Router（album / start），这里汇总成主路由树。

pub(crate) mod album;
pub(crate) mod start;

use telers::Router;

pub fn build_main_router() -> Router {
    Router::new("main")
        .include(start::router())
        .include(album::router())
}
