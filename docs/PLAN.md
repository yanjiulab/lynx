---
name: Lynx YANG CLI 依赖
overview: 基于纯 Rust 技术栈，通过 build-time YANG 解析与代码生成，将 IETF/自定义 .yang 文件映射为 CLI 命令与 REST 路径，经统一 Northbound 层操作 Linux 网络（rtnetlink）。
todos:
  - id: workspace-setup
    content: 将项目改为 Cargo workspace，创建 lynx-yang-codegen / lynx-northbound / lynx-linux / lynx-daemon / lynx-cli 等 crate
    status: pending
  - id: yang-codegen
    content: 实现 lynx-yang-codegen：tree-sitter-yang 解析 → Rust struct + CLI/REST 路由 metadata 生成
    status: pending
  - id: northbound-store
    content: 实现 lynx-northbound trait 与 lynx-store（running/candidate datastore）
    status: pending
  - id: linux-southbound
    content: 实现 lynx-linux：rtnetlink 接口/地址 CRUD 与 operational state 读取
    status: pending
  - id: daemon-ipc-rest
    content: 实现 lynx-daemon：Unix socket IPC + axum REST，共享 Northbound API
    status: pending
  - id: cli-yang-driven
    content: 实现 lynx-cli：clap 子命令 + reedline config REPL，命令由 YANG codegen 驱动
    status: pending
  - id: bundled-yang
    content: 引入 ietf-interfaces / ietf-ip / ietf-inet-types / ietf-yang-types 及 lynx-system 自定义模块
    status: pending
isProject: false
---

# Lynx：YANG 驱动 CLI 与完整依赖库规划

## 核心思路

```mermaid
flowchart LR
    subgraph buildTime [构建期 - build.rs]
        YANG[".yang 文件\nietf / 自定义"]
        Parser["tree-sitter-yang\n纯 Rust AST"]
        Codegen["lynx-yang-codegen\n自研 crate"]
        YANG --> Parser --> Codegen
        Codegen --> Types["Rust 配置/状态 struct"]
        Codegen --> CliSpec["CLI 命令描述"]
        Codegen --> RestSpec["REST 路径映射"]
    end

    subgraph runtime [运行期]
        CLI["lynx-cli\nclap + reedline"]
        REST["lynx-rest\naxum"]
        NB["lynx-northbound\n统一 API"]
        DS["lynx-store\n配置 datastore"]
        SB["lynx-linux\nrtnetlink"]
        CLI --> NB
        REST --> NB
        NB --> DS
        NB --> SB
    end

    CliSpec -.-> CLI
    RestSpec -.-> REST
    Types -.-> NB
```

**YANG → CLI 映射规则（示例，基于 `ietf-interfaces` + `ietf-ip`）：**

| YANG 路径                                             | CLI 命令（operational）                  | CLI 命令（config）                               | REST                                            |
| --------------------------------------------------- | ------------------------------------ | -------------------------------------------- | ----------------------------------------------- |
| `/interfaces/interface`                             | `show interfaces`                    | —                                            | `GET /restconf/data/ietf-interfaces:interfaces` |
| `/interfaces/interface={name}`                      | `show interface {name}`              | —                                            | `GET .../interface={name}`                      |
| `/interfaces/interface={name}/enabled`              | `show interface {name} admin-status` | `interface {name}\n admin {up                | down}`                                          |
| `/interfaces/interface={name}/ietf-ip:ipv4/address` | `show interface {name} ip`           | `interface {name}\n ip address {addr}/{len}` | `PUT/PATCH .../address`                         |

映射生成逻辑：

1. **container / list** → CLI 子命令层级（`interface` → `show interface`）
2. **list key** → 命令参数（`name` → `{name}`）
3. **config true** → 仅 config 模式可写；**config false** → 只读 state
4. **leaf** → 叶子参数或 `show` 输出字段

---

## 100% Rust 约束说明

| 能力               | 纯 Rust 方案                             | 不采用                             |
| ---------------- | ------------------------------------- | ------------------------------- |
| YANG 语法解析        | `tree-sitter-yang`                    | `yang3` / libyang（C FFI）        |
| YANG 语义校验        | MVP 阶段：serde + 手写 validator；后续扩展自研语义层 | libyang schema validation       |
| YANG → Rust 代码生成 | 自研 `lynx-yang-codegen`（build.rs）      | `rustnetconf-yang`（依赖 libyang2） |
| Linux 网络         | `rtnetlink` 等纯 Rust netlink crate     | 调用 ip/route 脚本                  |
| SSH/TLS          | `rustls` + `tokio-rustls`（若需）         | OpenSSL                         |

**取舍：** 放弃 libyang 意味着暂无完整的 `leafref`/`must`/`when` 自动校验；MVP 通过编译期类型 + 运行时基础校验（IP 格式、接口名存在性）弥补，对「接口状态查询 / 改 IP」场景足够。

---

## 完整依赖库清单

### 1. 异步运行时

| Crate           | 版本建议                                                                            | 用途                            |
| --------------- | ------------------------------------------------------------------------------- | ----------------------------- |
| **tokio**       | `1.x`，features: `full` 或按需 `rt-multi-thread, net, io-util, fs, signal, process` | daemon 异步运行时、netlink、HTTP、IPC |
| **futures**     | `0.3`                                                                           | stream/combinator 辅助          |
| **async-trait** | `0.1`                                                                           | Northbound trait 异步抽象         |

### 2. 日志与可观测性

| Crate                  | 版本建议                               | 用途                     |
| ---------------------- | ---------------------------------- | ---------------------- |
| **tracing**            | `0.1`                              | 结构化 span/event（替代 log） |
| **tracing-subscriber** | `0.3`，features: `env-filter, json` | 日志输出、按 `RUST_LOG` 过滤   |
| **tracing-appender**   | `0.2`                              | 可选，滚动文件日志              |

### 3. CLI 框架

| Crate            | 版本建议                                  | 用途                              |
| ---------------- | ------------------------------------- | ------------------------------- |
| **clap**         | `4.x`，features: `derive, env, string` | 命令行解析、子命令树、参数校验                 |
| **reedline**     | `0.42+`                               | 交互式 REPL：历史、补全、语法高亮             |
| **nu-ansi-term** | `0.50`                                | reedline 终端颜色（通常作为 reedline 依赖） |
| **comfy-table**  | `7.x`                                 | 可选，`show interfaces` 表格输出       |

> **不采用** `reedline-repl-rs` 也可：直接用 `clap` 子命令 + `reedline` 做 config 模式 REPL，更可控。

### 4. 错误处理

| Crate         | 版本建议  | 用途                   |
| ------------- | ----- | -------------------- |
| **thiserror** | `2.x` | 库 crate 自定义 Error 类型 |
| **anyhow**    | `1.x` | 二进制入口（main）统一错误传播    |

### 5. 序列化 / 数据格式

| Crate          | 版本建议                     | 用途                                            |
| -------------- | ------------------------ | --------------------------------------------- |
| **serde**      | `1.x`，features: `derive` | 配置/状态序列化                                      |
| **serde_json** | `1.x`                    | REST JSON 响应（`application/yang-data+json` 子集） |
| **quick-xml**  | `0.37`                   | 可选，REST XML 或 NETCONF 扩展                      |
| **toml**       | `0.8`                    | daemon 本地配置文件                                 |

### 6. YANG 解析与代码生成（纯 Rust 核心）

| Crate                | 版本建议    | 用途                       | 依赖类型                         |
| -------------------- | ------- | ------------------------ | ---------------------------- |
| **tree-sitter**      | `0.26`  | 通用 parser 框架             | build + runtime（若运行时加载 YANG） |
| **tree-sitter-yang** | `0.1.3` | YANG 语法 AST              | build + runtime              |
| **walkdir**          | `2.x`   | 扫描 `yang/` 目录下所有 `.yang` | build-dependencies           |
| **quote**            | `1.x`   | 代码生成模板                   | build-dependencies           |
| **syn**              | `2.x`   | 解析/生成 Rust 代码            | build-dependencies           |
| **proc-macro2**      | `1.x`   | quote 配套                 | build-dependencies           |
| **prettyplease**     | `0.2`   | 格式化生成的 Rust 代码           | build-dependencies           |

### 7. HTTP REST 接口

| Crate          | 版本建议                                       | 用途               |
| -------------- | ------------------------------------------ | ---------------- |
| **axum**       | `0.8`                                      | RESTful HTTP 服务  |
| **tower**      | `0.5`                                      | 中间件抽象            |
| **tower-http** | `0.6`，features: `trace, cors, compression` | 请求追踪、CORS        |
| **hyper**      | `1.x`                                      | HTTP 底层（axum 依赖） |
| **http**       | `1.x`                                      | HTTP 类型          |

### 8. Linux 网络南向（Southbound）

| Crate                    | 版本建议                           | 用途                      |
| ------------------------ | ------------------------------ | ----------------------- |
| **rtnetlink**            | `0.21`                         | 接口 CRUD、地址、路由、邻居        |
| **netlink-packet-route** | `0.30`                         | netlink 消息编解码           |
| **netlink-proto**        | `0.12`                         | 异步 netlink 连接           |
| **netlink-sys**          | `0.8`                          | 底层 netlink socket       |
| **ipnetwork**            | `0.21`                         | `IpNetwork` / CIDR 类型校验 |
| **nix**                  | `0.29`，features: `net, socket` | 可选，底层 socket/ioctl 辅助   |

**防火墙（二期）：**

| Crate        | 版本建议  | 用途                                      |
| ------------ | ----- | --------------------------------------- |
| **nftables** | `0.6` | 通过 nftables JSON API 管理 ACL（纯 Rust 客户端） |

### 9. IPC（CLI ↔ Daemon 通信）

| Crate                 | 版本建议                 | 用途                                |
| --------------------- | -------------------- | --------------------------------- |
| **tokio** (uds)       | 内置 `net::UnixStream` | Unix domain socket IPC            |
| **serde_json**        | 同上                   | IPC 消息体                           |
| **tonic** + **prost** | `0.12` / `0.13`      | 可选，gRPC 替代 JSON-over-UDS（Holo 模式） |

MVP 推荐：**JSON over Unix socket**（依赖最少）；后期可切 gRPC。

### 10. 进程 / 系统

| Crate                 | 版本建议  | 用途                          |
| --------------------- | ----- | --------------------------- |
| **signal-hook-tokio** | `0.3` | 优雅 shutdown（SIGTERM/SIGINT） |
| **sd-notify**         | `0.4` | 可选，systemd Type=notify 集成   |
| **daemonize**         | `0.5` | 可选，后台 daemon 化              |

### 11. 测试

| Crate          | 版本建议   | 用途              | 依赖类型             |
| -------------- | ------ | --------------- | ---------------- |
| **tokio-test** | `0.4`  | 异步单元测试          | dev-dependencies |
| **assert_cmd** | `2.x`  | CLI 集成测试        | dev-dependencies |
| **predicates** | `3.x`  | CLI 输出断言        | dev-dependencies |
| **mockall**    | `0.13` | Southbound mock | dev-dependencies |

---

## Workspace Crate 划分

建议将 [Cargo.toml](Cargo.toml) 改为 workspace，避免单 crate 膨胀：

```
lynx/
├── Cargo.toml              # workspace root
├── yang/                   # IETF + 自定义 .yang 文件
│   ├── ietf-interfaces.yang
│   ├── ietf-ip.yang
│   ├── ietf-routing.yang   # 二期
│   └── lynx-system.yang    # 自定义扩展
├── crates/
│   ├── lynx-yang-codegen/  # build-time：YANG AST → Rust + CLI spec
│   ├── lynx-northbound/    # 统一配置/状态 API trait
│   ├── lynx-store/         # 内存配置 datastore + candidate/running
│   ├── lynx-linux/         # rtnetlink southbound 实现
│   ├── lynx-daemon/        # 主守护进程（REST + IPC server）
│   └── lynx-cli/           # CLI 客户端（clap + reedline）
└── docs/
    └── PLAN.md
```

---

## YANG → CLI 实现步骤

### Phase 1：YANG 代码生成器（`lynx-yang-codegen`）

1. 用 `tree-sitter-yang` 遍历 AST，提取 `module`、`container`、`list`、`leaf`、`leaf-list`、`key`、`config` 属性
2. 生成：

- `lynx_models::interfaces::Interface` 等 serde struct
- `CliCommand` enum / 命令树 metadata（路径、参数、读写属性）
- REST 路由表 `RouteSpec { yang_path, method, handler }`

1. 在 `lynx-cli/build.rs` 和 `lynx-daemon/build.rs` 中调用 codegen

### Phase 2：Northbound 统一层

```rust
// 概念接口
trait Northbound {
    async fn get(&self, path: YangPath) -> Result<DataTree>;
    async fn set(&self, path: YangPath, value: Value) -> Result<()>;
    async fn delete(&self, path: YangPath) -> Result<()>;
}
```

- **running datastore**：当前生效配置（写操作先 validate → commit → southbound apply）
- **operational state**：从 `lynx-linux` 读取内核实时状态（只读）

### Phase 3：CLI 运行时

- `**lynx`（无子命令）**：进入 REPL，提示符 `lynx>` / `lynx(config)#`
- **一次性命令**：`lynx show interfaces`、`lynx show interface eth0 ip`
- **Config 模式**：

```
  lynx(config)# interface eth0
  lynx(config-if)# ip address 192.168.1.1/24
  lynx(config-if)# exit
  lynx(config)# commit
  

```

- CLI 进程通过 Unix socket 发 JSON RPC 给 daemon，daemon 调用同一套 Northbound API（与 REST 共享）

### Phase 4：Southbound（Linux）

| YANG 操作       | rtnetlink 调用                   |
| ------------- | ------------------------------ |
| 创建/删除接口       | `LinkAdd` / `LinkDelete`       |
| 启停接口          | `LinkSet` flags UP/DOWN        |
| 添加/删除 IPv4 地址 | `AddressAdd` / `AddressDelete` |
| 查询接口状态        | `LinkGet` + `AddressGet`       |

### Phase 5：REST（与 CLI 同源）

- axum 路由由 codegen 生成的 `RouteSpec` 注册
- MVP 实现 RESTCONF 子集：`GET/PUT/PATCH/DELETE /restconf/data/{path}`
- Content-Type: `application/yang-data+json`

---

## MVP 推荐 YANG 模块

| 模块                | 来源   | 用途                |
| ----------------- | ---- | ----------------- |
| `ietf-yang-types` | IETF | 基础类型              |
| `ietf-inet-types` | IETF | IP 地址类型           |
| `ietf-interfaces` | IETF | 接口 config/state   |
| `ietf-ip`         | IETF | IPv4/IPv6 地址      |
| `lynx-system`     | 自研   | hostname、管理面端口等扩展 |

---

## 最小 Cargo.toml 依赖示例（workspace 级参考）

```toml
[workspace.dependencies]
tokio = { version = "1", features = ["rt-multi-thread", "net", "io-util", "fs", "signal"] }
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
clap = { version = "4", features = ["derive"] }
reedline = "0.42"
thiserror = "2"
anyhow = "1"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
axum = "0.8"
tower = "0.5"
tower-http = { version = "0.6", features = ["trace"] }
rtnetlink = "0.21"
netlink-packet-route = "0.30"
ipnetwork = "0.21"
tree-sitter = "0.26"
tree-sitter-yang = "0.1"
```

---

## 风险与缓解

| 风险                       | 缓解                                              |
| ------------------------ | ----------------------------------------------- |
| `tree-sitter-yang` 无语义校验 | MVP 手写 validator；逐步扩展 codegen 支持 `type` 约束      |
| YANG 模块 import 依赖链       | build.rs 拓扑排序加载；bundled IETF 模块放 `yang/`        |
| 需 root/CAP_NET_ADMIN     | 文档说明；daemon 以 capability 或 root 运行              |
| REPL 补全复杂度               | 一期用 clap 静态子命令；二期 REPL 动态补全（从 codegen metadata） |
