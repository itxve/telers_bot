//! 用 telers 复刻 mtgbot(Java) 的示例控制器逻辑。
//! 对应关系见 README.md。

mod handlers;
mod mfilter;
mod middleware;
mod routers;

use telers::{enums::UpdateType, Bot, Dispatcher};
use tracing_subscriber::EnvFilter;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::builder()
                .parse("info,telers=trace") // 等价于 RUST_LOG 的内容
                .unwrap(),
        )
        .init();

    // token 从 BOT_TOKEN 环境变量读（telers 约定）；也兼容 TG_BOT_TOKEN
    let bot = bot_from_env();

    let main_router = routers::build_main_router();

    tracing::info!("dispatcher ready, starting polling");

    let dispatcher = Dispatcher::builder()
        .main_router(main_router.configure_default())
        .bot(bot)
        .allowed_update(UpdateType::Message)
        .allowed_update(UpdateType::CallbackQuery)
        .allowed_update(UpdateType::InlineQuery)
        .build();

    match dispatcher.run_polling().await {
        Ok(()) => tracing::info!("bot stopped"),
        Err(err) => tracing::error!(error = %err, "bot stopped with error"),
    }
}

/// token 从 BOT_TOKEN 环境变量读
fn bot_from_env() -> Bot {
    let token = std::env::var("BOT_TOKEN").expect("BOT_TOKEN 环境变量未设置");
    Bot::new(token)
}
