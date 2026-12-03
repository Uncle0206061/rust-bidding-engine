# 决策记录（ADR）—— bidding-engine

## ADR-001 重构路线：Rust 竞价核心引擎（非 rust-anything 全量移植）
Status: accepted (2026-11-25)
Context: rust-anything analyze --whole-app 显示 211 单元中 123 个被 Spring 框架阻断（fit=none），原系统本地无 Nacos/MySQL 无法 record 行为。
Decision: 只新写实时竞价引擎补核心缺陷；Java 侧不动。tool 试点仅作链路验证已弃（业务收益≈0）。
Consequences: 不做框架搬运；引擎自包含可独立验收；Java 对接延后到网关路由。

## ADR-002 形态：独立 HTTP/WS 服务
Status: accepted (2026-11-25)
Context: 需要 WebSocket 实时推送，JNI 嵌入 Java 进程调用成本高且要改 Java 侧。
Decision: axum + tokio 独立二进制，网关可转发。
Consequences: 部署独立进程；网关路由由对接文档给出。

## ADR-003 存储：引擎直连 MySQL
Status: accepted (2026-11-25)
Context: 源码无建表 SQL，需从 MyBatis-Plus 实体反推。
Decision: sqlx 直连 + 交付反推 DDL（tb_bidding/tb_bidding_transferee）+ 新增 tb_bidding_offer 应价流水表。
Consequences: 引擎自治可全流程跑通；对接已有库时只补 offer 表。

## ADR-004 交付范围：引擎 + 竞价大厅测试页
Status: accepted (2026-11-25)
Decision: 单文件 hall.html 用于验收演示，不动现有前端。

## ADR-005 Java 侧边界：不改 Java，附对接文档
Status: accepted (2026-11-25)
Decision: 不修改竞价系统软件源代码目录；交付 INTEGRATION.md（网关路由/字段映射/停 BiddingHandleTask 建议）。

## ADR-006 金额：rust_decimal::Decimal，禁 f64
Status: accepted (2026-11-25)
Context: 对齐 Java BigDecimal；竞价金额不可有浮点误差。

## ADR-007 首口应价 = 起拍价合法
Status: accepted (2026-11-25)
Context: T3 测试暴露语义空白：无应价时 price==start_price 是 UnderMinIncrement 还是合法？
Decision: 按产权交易惯例：起拍价即最低起始应价，首口 == 起拍价合法；< 起拍价拒（UNDER_MIN_INCREMENT）。后续口 ≥ 最高+增幅。
Consequences: offer_rules_basic 用例按此改写；R4 入 PRD 权威表。

## ADR-008 鉴权：不做，网关侧做
Status: accepted (2026-11-25)

## ADR-009 无 DB 降级：NO_DATABASE=1 内存模式
Status: accepted (2026-11-25)
Context: 本机 3306 未监听，冒烟需要。
Decision: Store 双实现（mysql/memory），同一领域层跑同套语义。
## ADR-010 终态场次 Actor 只做查询（terminal mode）
Status: accepted (2026-12-03)
Context: T9 冒烟发现 settle 后 actor 直接退出，handle 残留导致终态查询 404。
Decision: status=0 的场次以终态模式重启（仅响应 Snapshot，无定时无业务命令）；ensure 检测 tx.is_closed 死亡 actor 时移除重建。
Consequences: 终态可查（view/offers 返回完整快照+历史应价）；终态业务命令复用 NO_SUCH_BIDDING 码（后续版本可拆专用码）。

## ADR-011 WS 事件帧字段统一 camelCase
Status: accepted (2026-12-03)
Context: T9 UI 冒烟发现 broadcast Event variant 字段按 Rust 默认 snake_case 序列化，页面契约 camelCase 取不到值。
Decision: Event 每个 variant 加 serde(rename_all = camelCase)，与 REST DTO 一致。
Consequences: 契约统一 camelCase（对齐 Java 实体列名），前端无映射层。

## ADR-012 ensure 时装载历史应价（list_offers）
Status: accepted (2026-12-03)
Context: 重启恢复后 deadline 重算需要历史应价，原 load 不带 offers。
Decision: Store trait 增加 list_offers；ensure 时填充 auction.offers，据此重算延时截止。
Consequences: 崩溃恢复语义完整；mysql/memory 双实现均支持。
## ADR-013 仓库边界：引擎独立仓，母包不建仓（superseded by ADR-014）
Status: accepted (2026-12-03)
Context: E:\竞价系统软件 为交付包（含线上系统超管凭证 ReadMe.txt、4 份手册、评价分析交付物、1GB 分卷 jjcode/、.workbuddy 记忆），非 git 仓库；整包建仓存在凭证泄露（public）/LFS 负担/内部材料外流三重问题。
Decision: github.com/Uncle0206061/rust-bidding-engine 为唯一代码仓；交付包目录维持非 git 本地归档，不推送。
Consequences: 引擎可公开复用；母包凭证与内部交付物零外流。若未来需要交付物外发，另建独立仓并先脱敏。
## ADR-014 整包私有仓建立，引擎以子模块挂接（取代 ADR-013）
Status: accepted (2026-12-03)
Context: 用户决策：E:\竞价系统软件 整包单独建仓（private，含凭证/手册/交付物留档）；1GB 分卷 jjcode/ 排除不入库；引擎目录以 git submodule 纳入。
Decision: 引擎保持独立 public 仓，母包为 private 仓并以 submodule 指向本仓；ADR-013 的“母包不建仓”作废，凭证安全性由 private 可见性保障。
Consequences: 两仓独立演进，母仓 clone --recurse-submodules 获得完整交付包；转 public 前必须先脱敏 ReadMe.txt 并剔除 .workbuddy/。

## ADR-015 引擎启用 permissive CORS（跨源前端直连）
Status: accepted (2026-12-03)
Context: 前端两站（admin 30 页 / portal 26 页）以 file:// 或静态伺服形态跨源调用引擎 REST/WS；无 CORS 时浏览器拒收。
Decision: axum Router 挂 tower-http CorsLayer::permissive()；生产可收紧为白名单 Origin。
Consequences: 前端可直接 fetch/ws 引擎 8090；file:// 验收畅通（evidence: admin bidding-hall KPI 引擎实时数据 + WS 应价推流）。
## ADR-016 引擎绑定 127.0.0.1 + TCP 反代外露（麒麟部署）
Status: superseded by ADR-018 (2026-12-03, python 反代已由 nginx stream 替代)
Original: accepted (2026-12-03)
Context: 麒麟 V10 SP1 上 tokio 引擎绑定 Tailscale IP(100.x) 时应答空挂（epoll×TUN 异常，python 栈正常）。
Decision: 引擎只绑 127.0.0.1:8093；外露 8092 用 python threading TCP 反代（bidding-proxy.py，systemd 化）；前端静态站 8091 同法。
Consequences: 部署拓扑固定三层（engine/proxy/frontend）；反代进程是新增单点，Restart=always 兜底；并发能力受 python 线程模型限制（演示场景足够）。【技术债已清：见 ADR-018】

## ADR-017 引擎 MySQL 会话强制 UTC（代码级 after_connect SET time_zone）
Status: superseded（实现升级） (2026-12-03)
原约定：写库一律 UTC_TIMESTAMP()。现已在 MySqLStore::connect 以 after_connect 对每个连接执行 SET time_zone='+00:00'，会话 NOW() 即 UTC，DATETIME 写读同语义；操作侧仍建议 UTC_TIMESTAMP() 双保险。
Context: MySQL 会话时区 CST，引擎把 DATETIME naive 值按 UTC 语义处理（and_utc），本地时写入会造成 8 小时窗口错位（实测 NOT_OPEN 误拒）。
Decision: 所有场次/应价相关时间写入用 UTC_TIMESTAMP()（或应用层先转 UTC）；引擎读出行为不变。
Consequences: DB 中时间为 UTC（人工排查时注意 +8）；长期修复可在连接串固化时区并在 read 侧做 Local→UTC 转换（待后续版本）。
