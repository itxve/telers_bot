# telers_bot

基于 [telers](https://github.com/Desiders/telers) 的 Telegram Bot：命令路由 + 相册聚合 + 正则捕获。

telers 是一个伟大且好用的项目：Router 树替代注解扫描、SmartFilter 路径组合、
axum 风格的 Extractor、内置 FSM，API 设计干净，类型安全，文档完善——用 Rust 写 bot 的首选。

## 跑起来

```bash
# Rust >= 1.88
cargo run      # 长轮询启动
cargo test     # 单元测试
```

- Token 从 `BOT_TOKEN` 环境变量读取：`export BOT_TOKEN=123456:your-token`
- telers 是预发布版，`Cargo.toml` 必须写全 `1.0.0-beta.10`（写 `"1.0"` 拉不到）
- 同一 token 起两个实例会报 409 Conflict，杀掉旧进程即可

## 目录

```
src/
├── main.rs                  # 装配 Dispatcher + 长轮询
├── routers/
│   ├── mod.rs               # build_main_router：include 各子路由
│   ├── album.rs             # 相册路由：聚合中间件 + ChatType 过滤 + #/@ 正则分发
│   └── start.rs             # 命令路由：/start、/hello
├── handlers/
│   ├── start.rs             # /start /hello
│   └── album.rs             # on_album（#tag）、on_album_new（@tag）
├── mfilter/smartregex.rs    # SmartRegex：正则匹配 + 捕获组注入 Extension
└── middleware/mediagroup.rs # MediaGroupCollector：相册聚合中间件
```

## 一条消息的旅程

```
Dispatcher 长轮询
  └─ main router
       ├─ album 子路由
       │    1. MediaGroupCollector：无 media_group_id 放行；
       │       组长开 500ms 窗收齐整组、按 message_id 排序，注入 Extension<Album>；
       │       组员以 Skip 吞掉
       │    2. observer filter：仅 Private
       │    3. handler filter：media_group_id 存在 + SmartRegex
       │       caption 命中 #(.*) → on_album（Skip，继续下一个 handler）
       │       caption 命中 @(.*) → on_album_new（Finish，传播结束）
       └─ start 子路由（album Unhandled 才走到）
            /start、/hello → 各自 handler
```

传播语义：

- 子路由按 include 顺序尝试，Handled / Rejected 即停止，Unhandled 才到下一个
  （所以 album 的 ChatType filter 在群聊里会连带挡住 start 子路由）
- `EventReturn::Skip` 只在同一 observer 内继续，不跨子路由

## SmartRegex

SmartFilter 的谓词只拿 `&str`，碰不到 Request，做不了捕获组注入；SmartRegex 补这块：

```rust
.filter(
    SmartRegex::new()
        .text_from(album_caption)   // 文本来源：fn(&Update) -> Option<String>
        .captures(r"@(.*)"),        // 命中即注入 Extension<TextCaptures>
)
```

- `new()`：默认 text 优先、caption 兜底；`from_source` / `text_from` 自定义来源
- `pattern(re)`：链式叠加，AND 语义
- `captures(re)`：注入 `["整串", "组1", ...]`，handler 用 `Extension<TextCaptures>` 取
- 分工：纯判断用 SmartFilter 自带的 `.regexp()`，要捕获组用 SmartRegex
