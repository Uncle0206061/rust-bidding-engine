# bidding-engine 模块 PRD —— 产权交易实时竞价引擎（Rust）v1.0

> 本 PRD 属于独立开发模块 `bidding-engine`，自成一体，不依赖主仓库其他文档即可理解。变更走版本号。

## 1 背景与问题

母系统（Java/Spring Cloud，产权交易竞价系统）评价结论：实时竞价引擎缺失——后端仅有竞价配置、受让方报名、中止、3 分钟轮询标记结束；无应价接口、无实时推送，竞价大厅无从谈起。本模块用 Rust 从零补齐这一核心能力，独立进程部署，不动 Java。

## 2 用户与角色

| 角色 | 描述 | 使用方式 |
|---|---|---|
| 竞买方（受让方） | 已报名通过审核、持号牌的出价人 | WS 竞价大厅：看实时价/倒计时，点出价 |
| 优先权人 | bid_priority=1 的受让方（如原股东） | 同价跟价权（R6） |
| 主持人 | 场次运营者 | REST 中止竞价（R2） |
| 运维/管理员 | 引擎运营者 | healthz、种子数据、网关路由 |
| 对接开发者 | Java/网关侧工程师 | INTEGRATION.md 字段映射与路由 |

## 3 用户故事与验收场景

### S1 竞买方出价
「作为竞买方，我在大厅点 +增幅 出价，秒级看到自己的应价和被重置的倒计时。」
验收：POST offer → 200；WS 全员收到 offer 帧；deadline 重置为新应价时间+delayTime。

### S2 优先权人同价跟价
「作为优先权人，我可以在当前价上同价跟价，不需要加增幅。」
验收：price==当前最高 且 priority=1 → 200；非优先人同价 → 4xx NOT_PRIORITY_AT_SAME_PRICE。

### S3 保留价成交
「作为主持人，到期后系统自动判：最高价 ≥ 保留价成交，否则流拍。」
验收：settle 写 transact_price/transact_bidnumber/biddingResults=1（成交）或 2（流拍）；WS settle 帧。

### S4 主持人中止
「作为主持人，我在非竞价中状态下中止场次。」
验收：status∈{1,3,4} 可中止→status=0、biddingResults=3；status∈{0,2} → 4xx「不能中止竞价！」（对齐 Java）。

### S5 首口应价
「作为竞买方，竞价开始后我第一个出价，出起拍价即可。」
验收：首口 price==startBiddingPrice → 200；< 起拍价 → UNDER_MIN_INCREMENT（ADR-007）。

### S6 运维冒烟
「作为运维，一条命令拉起引擎（含建表+种子）自验收全流程。」
验收：T9 脚本输出 报名→应价→延时→settle→落库 全链路证据。

## 4 领域规则权威表（R1–R12）

| # | 规则 | 语义来源 |
|---|---|---|
| R1 | 状态五值 0已结束/1未开始/2竞价中/3公告中/4暂停 | BiddingServiceImpl.page |
| R2 | 中止：status∈{0,2} 拒；成功→status=0、biddingResults=3 | BiddingServiceImpl.termination |
| R3 | deadline 过即结束并 settle（替代 3 分钟轮询） | 替代 BiddingHandleTask |
| R4 | 首口：price==start 合法；< start 拒 | ADR-007 |
| R5 | 后续：price ≥ 最高+increase | increase_price 列 |
| R6 | 同价跟价仅 priority=1 | bid_priority 列 |
| R7 | deadline = 最高应价时间+delayTime（无应价=bidding_end） | delay_time 列 |
| R8 | 最高 ≥ reservePrice→成交；否则流拍；无应价流拍 | reserve_price/transact_* |
| R9 | 号牌 = 5 随机大写字母+3 位序号 | 竞买号牌规则 |
| R10 | 应价窗口 [bidding_begin, deadline] | 时间列语义 |
| R11 | clientSeq 防重 | 引擎新增 |
| R12 | 金额 Decimal 禁 f64 | ADR-006 |

## 5 API 契约

### REST /api
| 方法 路径 | 请求 | 成功 | 失败 |
|---|---|---|---|
| GET /biddings/{id} | - | AuctionView | 404 |
| POST /biddings/{id}/signup | {transfereeId, priority?} | {bidNumber} | 409 |
| POST /biddings/{id}/offer | {transfereeId, price, clientSeq} | {accepted, deadline} | 400 + error code |
| POST /biddings/{id}/terminate | - | {terminated} | 409「不能中止竞价！」 |
| GET /biddings/{id}/offers | - | 应价流水 | 404 |

### WS /ws/{biddingId}
入帧 {type:`offer`,transfereeId,price,clientSeq}；
出帧 {type: snapshot|offer|state|settle|error, ...}；
error code ∈ NOT_OPEN/ALREADY_CLOSED/PAUSED/NOT_REGISTERED/UNDER_MIN_INCREMENT/NOT_PRIORITY_AT_SAME_PRICE/DUPLICATE_SEQ/NO_SUCH_BIDDING。

## 6 非功能需求

| 维度 | 指标 |
|---|---|
| 应价时延 | 规则判定+广播 < 50ms（本机） |
| 可靠性 | 落库先于广播；进程重启后从库恢复竞价中场次 |
| 兼容 | 列名对齐 Java 实体（camelCase JSON）；DDL 兼容已有库（仅新增 tb_bidding_offer） |
| 部署 | 单二进制；env：DATABASE_URL/BIND_ADDR/ENABLE_DDL/NO_DATABASE |
| 质量 | cargo test 全绿；clippy 0 error；无 unsafe |

## 7 交付物与验收标准

交付：bin bidding-engine、schema.sql、static/hall.html、docs（PRD/DECISIONS/plan/INTEGRATION）。
验收：S1–S6 全过；`cargo test` ≥ 12 用例全绿；release 构建产出；冒烟留证。

## 8 版本

v1.0 (2026-11-25)：首版，覆盖 S1–S6。
v1.1 (2026-12-03)：实现后对齐——补充 ADR-007~012（首口语义/终态 actor 查询/WS camelCase/历史应价恢复）；S1–S6 全部以真库冒烟通过，验收证据见 INTEGRATION.md 第 6 节。