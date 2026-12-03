# bidding-engine 对接文档（Java 侧集成指南）

## 1 架构位置

```
Java 网关(9090) ──/bidding-engine/**──> Rust bidding-engine(8090 REST+WS)
bidding-admin(8082) 仍持原 REST；实时竞价改走引擎
```

## 2 Spring Cloud Gateway 路由示例

```yaml
spring:
  cloud:
    gateway:
      routes:
        - id: bidding-engine
          uri: http://127.0.0.1:8090
          predicates:
            - Path=/bidding-engine/**
          filters:
            - StripPrefix=1   # /bidding-engine/api/... -> /api/...
            # WS 转发由 spring-cloud-starter-gateway 原生支持
```

前端大厅直连：`ws://<host>:8090/ws/{biddingId}`（绕网关亦可，鉴权建议网关层做）。

## 3 数据库对接

引擎与 Java 共库：
1. 新库：执行完整 `schema.sql`（三张表）。
2. 已有库（推荐）：只执行 `tb_bidding_offer` 段；`tb_bidding` 与 `tb_bidding_transferee` 沿用 Java 建的表。

字段映射（引擎 API camelCase ↔ Java 实体列）：

| API JSON | tb_bidding 列 | Java 字段 |
|---|---|---|
| biddingId | id | BiddingEntity.id |
| startBiddingPrice | start_bidding_price | startBiddingPrice |
| increasePrice | increase_price | increasePrice |
| reservePrice | reserve_price | reservePrice |
| delayTime | delay_time | delayTime |
| status / statusZh | status | status |
| transactPrice | transact_price | transactPrice |
| transactBidnumber | transact_bidnumber | transactBidnumber |
| result | bidding_results | biddingResults |
| offers[].bidNumber | tb_bidding_offer.bid_number | bidNumber |

## 4 Java 侧接线（在 Java 工程内自行实施）

1. 停掉轮询：`BiddingHandleTask#handleBiddingData`（每3分钟置0）删除或禁用——引擎到期即时 settle（R3），避免双写竞争。
2. 应价入口改调引擎：竞买方出价（WS/REST）由引擎校验+落库+广播。
3. `BiddingServiceImpl#termination` 语义已由引擎 `POST /api/biddings/{id}/terminate` 完整对齐（status 0/2 拒绝、成功置 0 + results=3）。
4. 报名走引擎 `POST /api/biddings/{id}/signup`（自动号牌 + priority）；若 Java 已有审核流，审核通过后写 `tb_bidding_transferee(approver_stauts='1')`，引擎读库即恢复。

## 5 部署

```bash
DATABASE_URL=mysql://user:pass@host:3306/bidding   # 必填（或 NO_DATABASE=1 内存模式）
BIND_ADDR=0.0.0.0:8090                            # 监听地址
ENABLE_DDL=1                                       # 启动建表（已有库可设 0）
SEED_DEMO=0                                        # 演示种子（生产勿开）
NO_DATABASE=0                                      # 1=纯内存（演示/验收）

Windows: ./target/release/bidding-engine.exe
Linux : cargo build --release（无 unsafe、无 C 依赖）
```

重启安全：引擎重启后 load_active 从库恢复全部竞价中场次，按历史应价重算延时截止，无需人工干预。

## 6 验收证据（2026-12-03 真库冒烟）

| 项 | 证据 |
|---|---|
| 规则矩阵 | NOT_PRIORITY / UNDER_MIN / DUPLICATE_SEQ / 竞价中拒中止 均 4xx 正确返回 |
| 首口=起拍价 | 100000 首口受理（ADR-007） |
| 优先权人同价跟价 | 102 / 302 / 402 三次均 accepted |
| 延时自然结算 | 场次1 于 deadline 流拍（results=2）；场次2 成交（=1, transact_price=100000.00, 号牌落库） |
| 落库一致 | tb_bidding / tb_bidding_offer / tb_bidding_transferee 状态与行数核对一致 |
| 重启恢复 | engine3.log restored=1 → 沿历史应价重算 deadline 并即时结算 |
| WS 实时帧 | hall 页事件流含 offer / signup / settle 帧（camelCase 修复后字段完整） |
| 大厅 UI | evidence-hall-02.png：双号牌对拍、倒计时重置、KPI 面板 |
| 测试 | cargo test 11/11 绿；clippy 0 警告；release 单二进制 4.5MB |

## 7 已知边界

- 鉴权未做（网关层职责，ADR-008）。
- 终态场次收到业务命令时复用 NO_SUCH_BIDDING 错误码（语义实为已结束，后续版本可拆专用码）。
- 报名即视为审核通过（引擎不做审核流，Java 侧流程继续用）。
