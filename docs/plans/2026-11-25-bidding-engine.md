# 产权交易竞价 Rust 引擎（bidding-engine）实现计划

**目标：** 用 Rust 新建实时竞价引擎（应价/延时应价/保留价成交/状态机 + WebSocket 竞价大厅），补上评价报告指出的实时竞价引擎缺失缺陷；Java 侧不动，附对接文档。

**架构：** 单 crate `bidding-engine`（axum + tokio）。领域核心 `domain/`（纯逻辑、可单测）→ 运行时 `runtime/`（每场拍卖一个 Actor，tokio 任务 + 到期定时器 + 事件广播）→ `api/`（REST + WS）→ `store/`（sqlx/MySQL 直连）。启动：DDL bootstrap → 引擎装载竞价中场次 → 定时器推进。

**技术栈：** Rust 1.100 / axum + tokio / sqlx(mysql, runtime-tokio) / serde + serde_json / rust_decimal（金额，禁 f64）/ tracing。

## 文件结构

```
rust-bidding-engine/
  Cargo.toml            # bin bidding-engine
  .gitignore
  schema.sql            # tb_bidding / tb_bidding_transferee DDL（实体反推）+ 新增 tb_bidding_offer
  docs/plans/2026-11-25-bidding-engine.md   # 本计划
  docs/INTEGRATION.md   # T10 对接文档
  src/
    main.rs             # 配置 + tracing + DDL bootstrap + 启动 axum
    config.rs           # DATABASE_URL / BIND_ADDR / ENABLE_DDL / NO_DATABASE
    domain/  mod.rs types.rs error.rs state.rs rules.rs price.rs paddle.rs auction.rs
    runtime/ mod.rs handle.rs actor.rs
    store/   mod.rs mysql.rs memory.rs（NO_DATABASE 模式）
    api/     mod.rs dto.rs rest.rs ws.rs
  tests/domain_test.rs  # 规则/状态机/价格/号牌 单测（无 DB 依赖）
  static/hall.html      # 竞价大厅测试页
```

## 关键领域规则（源码锚点）

- BiddingServiceImpl.termination：status 为 0 或 2 → 不能中止；中止 → status=0、biddingResults=3。
- 状态五值：0已结束 / 1未开始 / 2竞价中 / 3公告中 / 4暂停（BiddingServiceImpl.page 映射）。
- BiddingHandleTask：每 3 分钟把 bidding_end <= now 且 status != 0 的场次置 0 → Rust 用到期定时器即时化。
- 号牌：5 位随机大写字母 + 3 位序号（竞买号牌规则）。
- 金额全用 rust_decimal::Decimal（对齐 BigDecimal），禁 f64；无 unsafe。

## 任务清单

### 任务 1：工程骨架
- [x] Cargo.toml + 目录 + main.rs/config.rs 最小可编译
- 验证：cargo check 0 error

### 任务 2：schema.sql
- [x] tb_bidding 22 列对齐 BiddingEntity；tb_bidding_transferee 16 列对齐 BiddingTransfereeEntity；新增 tb_bidding_offer（id/bidding_id/transferee_id/bid_number/price/offer_time/client_seq）
- 验证：有 MySQL 时 source 成功；无 DB 时 NO_DATABASE 模式跳过

### 任务 3：domain（每步先失败测试）
- [x] types.rs：Money=Decimal、BiddingId(u64)、BidNumber(String)；测试 Decimal 解析 1234.56
- [x] state.rs：transition(cur,event)->Result<Status>；测试：竞价中→中止=已结束；已结束/未开始/暂停下应价=Err
- [x] rules.rs：validate_offer(auction,transferee,price,now)->Result<(),OfferError>；测试：低于 当前价+增幅=UnderMinIncrement；优先权人同价可跟；未报名=NotRegistered；窗口外=NotOpen
- [x] price.rs：next_min_price / 延时重置 deadline=offer_time+delay / settle（最高价>=reservePrice→成交 否则流拍）；测试含 ==保留价边界、无应价流拍
- [x] paddle.rs：gen_paddle(seq)->5 大写字母+3 位零填充；测试幂等
- 验证：cargo test 全绿

### 任务 4：runtime Actor
- [x] handle.rs：AuctionHandle{tx:mpsc, events:broadcast}
- [x] actor.rs：Cmd::Offer→rules→store→events；Cmd::Terminate；Cmd::Close(到期)→settle→store
- [x] mod.rs：Engine::ensure/load_active/offer/terminate/subscribe
- 验证：内存 store 单测跑通 报名→应价→延时重置→到期成交

### 任务 5：store
- [x] mysql.rs：MySqlPool；load_active/insert_offer/set_status/settle_writeback/bootstrap_ddl；动态查询串（非宏，编译不需 DB）
- [x] memory.rs：NO_DATABASE=1 模式同接口
- 验证：cargo build 通过

### 任务 6：api
- [x] dto.rs 字段名对齐 Java 列名（biddingId/subjectId/startBiddingPrice/increasePrice/reservePrice/delayTime/transactionRules/transactPrice/bidNumber）
- [x] rest.rs：GET /api/biddings/{id} | POST .../signup | POST .../offer | POST .../terminate | GET .../offers
- [x] ws.rs：/ws/{biddingId} 推 snapshot + offer/state/settle/error 帧
- 验证：启动后 curl 冒烟

### 任务 7：static/hall.html
- [x] 场次列表、报名取号牌、出价（+增幅 一键）、倒计时、事件流、成交/流拍横幅
- 验证：双开浏览器对拍可见倒计时重置

### 任务 8：全量验证
- [x] cargo build --release + cargo test + cargo clippy 输出留存

### 任务 9：集成冒烟
- [x] docker MySQL 在线 → 建表→种子场次→报名→应价→settle→查库
- [x] 不可用 → NO_DATABASE=1 内存模式同流程
- 验证：每步 200 + 事件序列 + 落库行数

### 任务 10：docs/INTEGRATION.md
- [x] 网关路由示例（Spring Cloud Gateway 转发 /bidding-engine/**）、字段映射表、Java 侧接线（停 BiddingHandleTask、路由指向引擎）、部署 env 清单

## 边界

- 不改竞价系统软件源代码目录（只读参考）。
- 不做鉴权（对接文档说明由网关侧做）。
- 金额运算禁 f64；无 unsafe；新代码全部在 rust-bidding-engine/。

> 全部任务于 2026-12-03 完成；执行偏差与修复（终态 actor/WS 帧大小写/首口语义）见 DECISIONS.md ADR-007~012。
