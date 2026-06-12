# Lynx

一个面向 Rust 初学者的 **demo 守护进程**：演示异步网络、配置、日志、存储与 HTTP API 的常见组合。

## 功能概览

| 模块 | 技术 | 说明 |
|------|------|------|
| CLI 子命令 | clap | `serve` / `status` / `stop` |
| 配置 | serde + TOML | 启动前校验端口、日志级别等 |
| 日志 | tracing | 控制台 + 滚动 JSON 文件 |
| 存储 | sqlx / redis | 可切换 SQLite 或 Redis |
| HTTP API | axum + utoipa | REST CRUD、分页过滤、Swagger UI |
| WebSocket | axum ws | `/ws` 回显 + 推送 timer 事件 |
| TCP / UDP | tokio | echo / ack 服务 |
| Unix Socket | tokio | 本地 IPC echo |
| Raw / Packet | libc / nix | 需 root 或 `CAP_NET_RAW`（失败时跳过） |
| 信号 | tokio | Ctrl+C 与 SIGTERM 触发关闭 |

## 快速开始

```bash
cargo build

# 启动（默认 SQLite，无需 Redis）
cargo run -- serve

# 后台运行
cargo run -- serve --daemon

# 查看 / 停止
cargo run -- status
cargo run -- stop
```

Swagger UI：<http://localhost:8080/swagger-ui>

OpenAPI JSON：<http://localhost:8080/api-docs/openapi.json>

## 配置

见 [`lynx.toml`](lynx.toml)。常用项：

```toml
[storage]
backend = "sqlite"   # 或 "redis"

[sqlite]
path = "lynx.db"

[server]
raw_socket_enabled = false
packet_socket_enabled = false
cors_allow_origins = ["*"]
```

CLI 覆盖示例：

```bash
cargo run -- serve --http-port 9090 --sqlite-path /tmp/lynx.db
cargo run -- serve --storage-backend redis --redis-url redis://127.0.0.1:6379
```

## API 示例

```bash
# 分页 + 名称过滤
curl 'http://localhost:8080/api/items?page=1&limit=10&name=demo'

# 创建
curl -X POST http://localhost:8080/api/items \
  -H 'Content-Type: application/json' \
  -d '{"name":"demo","description":"hello"}'
```

错误响应统一格式：

```json
{ "code": "NOT_FOUND", "message": "item 'xxx' not found" }
```

## 网络演示

```bash
# TCP / UDP
echo "hello" | nc localhost 9000
echo "ping"  | nc -u localhost 9001

# Unix domain socket
echo "hello" | nc -U /tmp/lynx.sock

# WebSocket（需 websocat 等工具）
websocat ws://127.0.0.1:8080/ws
```

Raw / Packet socket 在配置中开启后尝试运行；无权限时会记录警告并跳过。

## 测试与文档

```bash
cargo test
cargo doc --no-deps --open
```

## 项目结构

```
src/
├── commands/       # serve / status / stop
├── api/              # REST + OpenAPI + Swagger
├── store/            # ItemStore trait, SQLite, Redis
├── network/          # TCP, UDP, WS, Unix, raw, packet
├── error.rs          # 统一 AppError
├── shutdown.rs       # SIGINT + SIGTERM
└── config.rs         # 加载与校验
tests/
└── api_integration.rs
```

## License

Demo 项目，按需自用与学习。
