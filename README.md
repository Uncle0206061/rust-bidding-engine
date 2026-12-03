# bidding-engine —— 产权交易实时竞价引擎（Rust）

[![test](https://img.shields.io/badge/cargo_test-11%2F11-green)]() [![clippy](https://img.shields.io/badge/clippy-0%20warnings-green)]() [![unsafe](https://img.shields.io/badge/unsafe-none-green)]()

用 Rust 从零实现的**产权交易实时竞价引擎**：实时应价、延时应价、优先权人同价跟价、保留价成交判定、五值状态机、WebSocket 竞价大厅——补齐母系统（Java/Spring Cloud 产权交易竞价平台）评价结论中指出的「实时竞价引擎缺失」核心缺陷。独立进程部署，**与 Java 共库、不改 Java 一行代码**。

---

## 1. 功能特性

| 特性 | 说明 | 规则依据 |
|---|---|---|
| 实时应价 | 规则校验→落库→广播，单场毫秒级 | R5 |
| 首口=起拍价 | 第一口按起拍价应价即合法 | R4 / ADR-007 |
| 延时应价 | 每次有效应价把截止时间重置为 应价时间+delayTime | R7 |
| 优先权人跟价 | bid_priority=1 可同价跟价（原股东优先受让） | R6 |
| 保留价判定 | 到期最高价 ≥ reservePrice → 成交；否则流拍 | R8 |
| 五值状态机 | 0已结束/1未开始/2竞价中/3公告中/4暂停，对齐 Java 语义 | R1 |
| 中止语义 | status∈{0,2} 拒绝；成功→0 + biddingResults=3 | R2 |
| 即时结算 | 延时到期立即 settle（替代 Java 3 分钟轮询） | R3 |
| 号牌生成 | 5 位随机大写字母 + 3 位序号 | R9 |
| 防重 | clientSeq 客户端序号幂等 | R11 |
| 崩溃恢复 | 重启后 load_active 恢复竞价中场次，按历史应价重算截止 | — |

## 2. 架构

```
        ┌─────────────── axum (BIND_ADDR:8090) ───────────────┐
REST /api/*               WS /ws/{id}              GET / (hall.html)
        │                        │
   Engine ──场次会话表──> AuctionActor (每场一个 tokio 任务)
        │                   │ mpsc 命令 / broadcast 事件
        ▼                   ▼
   Store trait ──┬── MySqlStore (sqlx 直连，与 Java 共库)
                 └── MemoryStore (NO_DATABASE=1 内存模式)
        │
   domain/ (纯逻辑：状态机·应价规则·成交判定·号牌)
```

分层：**domain（纯逻辑可单测）→ runtime（Actor + 定时器 + 广播）→ store（双实现）→ api（REST+WS）**。金额一律 `rust_decimal::Decimal`（对齐 Java BigDecimal，禁 f64）；无 unsafe。

## 3. 快速开始

### 3.1 纯内存模式（30 秒体验）

```bash
cargo build --release
NO_DATABASE=1 SEED_DEMO=1 BIND_ADDR=127.0.0.1:8090 ./target/release/bidding-engine(.exe)
# 浏览器打开 http://127.0.0.1:8090/  → 竞价大厅
```

### 3.2 MySQL 真库模式

```bash
docker run -d --name mysql -e MYSQL_ROOT_PASSWORD=root123 -e MYSQL_DATABASE=bidding -p 3306:3306 mysql:8.4
DATABASE_URL='mysql://root:root123@127.0.0.1:3306/bidding' \
SEED_DEMO=1 BIND_ADDR=127.0.0.1:8090 ./target/release/bidding-engine
```

启动时自动建表（schema.sql）+ 种子演示场次 + 恢复库内竞价中场次。

### 3.3 curl 验证

```bash
curl -X POST :8090/api/biddings/1/signup -H 'Content-Type: application/json' -d '{"transfereeId":101,"priority":false}'
# → {"bidNumber":"GTIRG001"}
curl -X POST :8090/api/biddings/1/offer -H 'Content-Type: application/json' -d '{"transfereeId":101,"price":100000.00,"clientSeq":1}'
# → {"accepted":true,"deadline":"..."}
```

## 4. API 契约

### REST（前缀 /api）

| 方法 路径 | 请求 | 成功 | 失败 |
|---|---|---|---|
| GET `/biddings/{id}` | - | AuctionView 快照 | 404 |
| POST `/biddings/{id}/signup` | {transfereeId, priority?} | {bidNumber} | 409 |
| POST `/biddings/{id}/offer` | {transfereeId, price, clientSeq} | {accepted, deadline} | 400 + error 码 |
| POST `/biddings/{id}/terminate` | - | {terminated} | 409 不能中止 |
| GET `/biddings/{id}/offers` | - | 应价流水 | 404 |

### WebSocket `/ws/{biddingId}`

入帧：`{"type":"offer","transfereeId":101,"price":100000.00,"clientSeq":1}`
出帧（camelCase）：snapshot（快照）/ offer（含新 deadline）/ signup / state / settle / error。
错误码：NOT_OPEN / ALREADY_CLOSED / PAUSED / NOT_REGISTERED / UNDER_MIN_INCREMENT / NOT_PRIORITY_AT_SAME_PRICE / DUPLICATE_SEQ / NO_SUCH_BIDDING。

## 5. 配置项

| env | 默认 | 说明 |
|---|---|---|
| DATABASE_URL | - | MySQL 连接串（与 Java 共库） |
| NO_DATABASE | 0 | 1=纯内存（演示/验收） |
| BIND_ADDR | 0.0.0.0:8090 | 监听地址 |
| ENABLE_DDL | 1 | 启动建表 |
| SEED_DEMO | 0 | 演示种子（生产勿开） |

## 6. 测试与质量

- `cargo test`：**11/11 全绿**（领域规则 9 + 运行时全流程 2：报名→应价→优先权同价→延时重置→到期成交落库）
- `cargo clippy`：0 警告；release 单二进制 ≈4.5MB
- 真库冒烟证据见 docs/INTEGRATION.md 第 6 节（规则矩阵/结算落库/重启恢复/UI 截图）

## 7. 目录结构

```
rust-bidding-engine/
├── src/
│   ├── domain/        # 纯逻辑：state.rs 状态机 / rules.rs 应价规则 / auction.rs 聚合+settle / paddle.rs 号牌
│   ├── runtime/       # Engine 会话表 / Actor 主循环（定时器+命令+广播）/ handle 命令与事件
│   ├── store/         # Store trait + mysql.rs(sqlx) + memory.rs(纯内存)
│   ├── api/           # rest.rs / ws.rs / dto.rs（camelCase 对齐 Java 列名）
│   ├── config.rs      # env 配置
│   └── main.rs        # 装配：store 选择→DDL→恢复→axum
├── static/hall.html   # 竞价大厅测试页（报名/出价/倒计时/事件流/成交横幅）
├── tests/             # domain_test.rs + runtime_test.rs
├── schema.sql         # 反推 DDL + tb_bidding_offer
└── docs/              # PRD / DECISIONS(ADR-001~015) / 计划 / INTEGRATION 对接文档
```

## 8. 与 Java 母系统集成

详见 `docs/INTEGRATION.md`：Spring Cloud Gateway 加一条路由即可；已有库只补 `tb_bidding_offer` 表；建议停掉 `BiddingHandleTask` 3 分钟轮询（引擎即时结算，避免双写）。

## 9. 仓库关系与开发纪律（本仓约定）

本仓（public）以 git submodule 形式挂接于私有母仓 Uncle0206061/bidding-system-package（ADR-014）；本仓 CORS 支持跨源前端直连（ADR-015）。

1. 红绿循环：先失败测试→最小实现→确认绿，红不收敛不动下一步。
2. 每任务完成必有新鲜验证输出（cargo test/check），无证据不宣称完成。
3. 语义空缺定 ADR（docs/DECISIONS.md）+ PRD 权威表，不静默编码。
4. 金额禁 f64；无 unsafe；不改母系统 Java 源码（只读参考）。
5. 单独模块必有单独 PRD，PRD 变更走版本号。

## 10. License

内部交付物（无外部依赖授权负担：axum/tokio/sqlx/serde 等均为 MIT/Apache 双许可）。
