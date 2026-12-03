-- bidding-engine schema：tb_bidding / tb_bidding_transferee 由 Java 实体反推；tb_bidding_offer 为引擎新增。
-- 对接已有 Java 库时：只需执行 tb_bidding_offer 一段（前两张表已存在）。

CREATE TABLE IF NOT EXISTS tb_bidding (
  id BIGINT NOT NULL COMMENT '主键ID',
  project_id VARCHAR(64) NULL COMMENT '项目编号',
  subject_id BIGINT NULL COMMENT '标的物编号',
  bidding_type VARCHAR(32) NULL COMMENT '竞价类型（字典）',
  status VARCHAR(8) NULL COMMENT '竞拍状态 0已结束/1未开始/2竞价中/3公告中/4暂停',
  sign_up_begin DATETIME NULL COMMENT '报名开始时间',
  sign_up_end DATETIME NULL COMMENT '报名结束时间',
  bidding_begin DATETIME NULL COMMENT '竞价开始时间',
  bidding_end DATETIME NULL COMMENT '竞价结束时间',
  compere BIGINT NULL COMMENT '主持人',
  start_bidding_price DECIMAL(18,2) NULL COMMENT '起拍价',
  increase_price DECIMAL(18,2) NULL COMMENT '增幅价',
  appraisal DECIMAL(18,2) NULL COMMENT '评估价',
  delay_time VARCHAR(16) NULL COMMENT '延时应价时长（秒）',
  transaction_rules VARCHAR(32) NULL COMMENT '成交规则（字典）',
  reserve_price DECIMAL(18,2) NULL COMMENT '保留价',
  transact_price DECIMAL(18,2) NULL COMMENT '成交价',
  transact_bidnumber VARCHAR(16) NULL COMMENT '成交受让方竞买号牌',
  bidding_announce TEXT NULL COMMENT '竞价公告',
  creator BIGINT NULL,
  create_date DATETIME NULL,
  updater BIGINT NULL,
  update_date DATETIME NULL,
  bidding_results VARCHAR(4) NULL COMMENT '竞价结果 1成功/2流拍/3终止',
  PRIMARY KEY (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

CREATE TABLE IF NOT EXISTS tb_bidding_transferee (
  id BIGINT NOT NULL COMMENT '主键ID',
  bidding_id BIGINT NOT NULL COMMENT '竞拍ID',
  transferee_id BIGINT NULL COMMENT '受让方ID',
  bid_number VARCHAR(16) NULL COMMENT '竞买号牌',
  bid_priority INT NULL COMMENT '是否优先权人 0否/1是',
  approver BIGINT NULL COMMENT '审核人',
  approve_date DATETIME NULL COMMENT '审核时间',
  del_flag INT NULL COMMENT '删除标识 0未删除/1删除',
  creator BIGINT NULL,
  create_date DATETIME NULL,
  updater BIGINT NULL,
  update_date DATETIME NULL,
  approver_stauts VARCHAR(8) NULL COMMENT '审核状态',
  type VARCHAR(4) NULL COMMENT '是否竞价成功(1-成功)',
  answer VARCHAR(32) NULL COMMENT '竞得数',
  PRIMARY KEY (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- 引擎新增：应价流水
CREATE TABLE IF NOT EXISTS tb_bidding_offer (
  id BIGINT NOT NULL AUTO_INCREMENT COMMENT '主键ID',
  bidding_id BIGINT NOT NULL COMMENT '竞拍ID',
  transferee_id BIGINT NOT NULL COMMENT '受让方ID',
  bid_number VARCHAR(16) NOT NULL COMMENT '竞买号牌',
  price DECIMAL(18,2) NOT NULL COMMENT '应价',
  offer_time DATETIME(3) NOT NULL COMMENT '应价时间',
  client_seq BIGINT NOT NULL DEFAULT 0 COMMENT '客户端防重序号',
  PRIMARY KEY (id),
  KEY idx_bidding (bidding_id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;