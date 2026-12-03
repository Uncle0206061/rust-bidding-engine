# bidding-engine 银河麒麟 ARM64 部署记录（2026-12-03）

> 目标机：user-pc（银河麒麟桌面 V10 SP1，aarch64，Tailscale 100.124.233.99）。与机器既有部署（hengcai rootless docker / token-market / dsh-web）零冲突共存。

## 拓扑

```
Windows/同事浏览器 ──Tailscale──> 麒麟 user-pc
  :8091 nginx http          静态前端（/srv/bidding/frontend，admin 30 页 + portal 26 页）
  :8092 nginx stream 反代  ──> 127.0.0.1:8093 引擎（Rust, 静态 musl aarch64）
  :3306 MySQL 8.0（麒麟源 apt 包）——59 表 DDL + 引擎专用账户 bidding
```

## 三个 systemd 服务（全部 enable + active + Restart=always）

| 服务 | 作用 | 关键配置 |
|---|---|---|
| bidding-engine | Rust 竞价引擎 | DATABASE_URL=mysql://bidding:***@127.0.0.1:3306/bidding；BIND 127.0.0.1:8093 |
| nginx（接管 proxy+frontend） | stream 8092→8093 / http 8091 静态 | 麒麟源 nginx 1.18 + --with-stream；已 enabled（ADR-018） |
| bidding-frontend | 前端静态站 | python3 -m http.server 8091 --bind 100.124.233.99 |

## 交付过程关键坑（后续复现必读）

1. **cargo 在麒麟拉 crates 被 TLS 指纹墙拦**（curl/OpenSSL 通、cargo/rustls 全挂）→ 最终走 **Windows 侧交叉编译**：rustup target aarch64-unknown-linux-musl + rust-lld（rustc 自带链接器），46.8s 出 6.9MB 静态二进制，scp 上机即跑（musl 静态零 glibc 依赖）。
2. **绑 Tailscale IP(100.x) 时 tokio 引擎应答空挂**（python 栈正常）——麒麟 TUN 与 epoll 交互异常。规避：引擎只绑 127.0.0.1，外露面用 python TCP 反代（bidding-proxy.py，已 systemd 化）。
3. **MySQL DATETIME 时区**：引擎按 UTC 读 naive datetime（and_utc()），DB 会话时区 CST 会写本地时。部署约定：**写场次一律 UTC_TIMESTAMP()**（ADR-017）。
4. **systemd unit 里 URL 密码的 % 是保留字**（%23 被吞）→ 密码避免特殊字符或用 %% 转义。
5. ~~报名不跨引擎重启~~ **已修复（ADR-019）**：Store.list_signups 恢复报名，重启后老报名者直接应价（已上机验证 LXSOP007 案例）。

## 验收证据（Windows 经 Tailscale 实测）

| 项 | 结果 |
|---|---|
| 三服务 | active/active/active（开机自启） |
| 引擎 API | GET /api/biddings/1 → 200 竞价中 |
| 报名 | XVLHE002/QYBEQ001/BXUDA001/BEZDN001 四号牌落库 |
| 应价 | 首口 100000 受理，deadline 延时重置，tb_bidding_offer 落库 |
| WS 首帧 | 浏览器 ws://…/ws/1 收 AuctionView 快照（竞价中/100000/倒计时） |
| 前端 | 8091 admin/portal/hall 全 200，大厅页渲染引擎实时数据（evidence-kylin-hall.png） |

## 日常操作

```bash
# 上机（Windows）
ssh yg@100.124.233.99
# 服务
sudo systemctl status bidding-engine bidding-proxy bidding-frontend
# 重置演示场次（UTC！）
sudo mysql bidding -e "DELETE FROM tb_bidding_offer WHERE bidding_id=1; UPDATE tb_bidding SET status='2', bidding_results=NULL, transact_price=NULL, transact_bidnumber=NULL, bidding_begin=UTC_TIMESTAMP() - INTERVAL 5 MINUTE, bidding_end=UTC_TIMESTAMP() + INTERVAL 90 MINUTE WHERE id=1;"
sudo systemctl restart bidding-engine
# 访问
# 前端: http://100.124.233.99:8091/portal/pages/index.html
# 大厅: http://100.124.233.99:8091/portal/pages/hall.html?id=1
# API:  http://100.124.233.99:8092/api/biddings/1
```
