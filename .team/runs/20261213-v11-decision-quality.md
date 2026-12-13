# Run — V1.1 决策质量基线

- 日期：2026-12-13
- 任务卡：`.team/tasks/20261213-v11-decision-quality/task.md`
- 结果：**done**（后端 + 前端 + 验收）

## 目标

把 portfolio 从“固定窗口/批次配额”转为决策质量驱动：class、outcome、calibration、决策驱动提醒；不自动执行决策，R3 永远人工。

## 角色与轮次

| 角色 | 轮次 | 交付 |
|---|---|---|
| backend | 3 | 迁移/class/outcome/calibration/due/doctor/文档；100→101→102 tests |
| frontend | 2 | KPI/审计/class/质量/去配额；390px 布局与失败降级 |
| coordinator | 1 | 契约、验收、demo 重置、live 重启、知识晋升 |

## 返工原因

1. 人类输出仍显示 windows/budget；改成 queue/due 原因表达。
2. 重报已有卡省略 `class` 会重置为 general；改成插入缺省、更新保留、显式覆盖。
3. `audit --close` 默认摘要仍有 windows；改成 open/decided/deferred。
4. ROADMAP 承诺返工率但只有 reverted 计数；补 `rework_rate`。
5. 移动端截图疑似裁切；CDP 实测 390px header 正常换行，无横向滚动（截图采集方式误判）。
6. 队列空时“当前批 —”看起来像加载失败；改成“无”，加载失败才保留 `—`。

## 验收证据

- `cargo test`：102（30 单元 + 72 集成），0 failed。
- 迁移：旧库任意命令 1→2，幂等；旧行 class=general/outcome=NULL。
- 窗口外冒烟：`PORTFOLIO_NOW=08:00`，10:00 截止卡 `window_kind=before`、`should_notify=true`。
- `notify --dry-run`：`组合有 1 个 4 小时内到期决策；打开 http://127.0.0.1:8765/`。
- live：8765 重启为 release；KPI 3/0/2/1；class=production/local_code；calibration 空样本 null。
- 截图：`/tmp/v11-live-1440.png`、`/tmp/cockpit-v11-390.png`、`/tmp/v11-live-dark.png`。
- `scripts/status.sh`：软链正常；backend 22 rules、frontend 8 rules、inbox 0。

## 关键决策

- 提醒是异常机制：deadline 临近/逾期/P0/审计到期才提醒；固定窗口只保留为可选基础设施。
- 决策卡可任意时间处理；单批 1–3 张只是认知负担，不是每日上限。
- 本阶段 `auto_applied` 恒 false；R3 永远人工。
- 更新决策缺省保留 class，避免重报污染校准。
- 比例指标分母 0 输出 null；unknown 只统计已记录 outcome 的缺失推荐正确性。

## 知识处理

- backend 晋升：R-021（open 也迁移）、R-022（比例/unknown 语义）、C-011（notify key 升级）。
- frontend 晋升：R-007（内嵌资源重建）、R-008（失败/无样本/有值三态）、C-001（旧 HTML 缓存）。
- 角色 inbox 已清空；无项目业务知识新增。

## 未完成 / 后续

- M3 真实项目闭环（workspace/session、决策 backlog、结果回链）。
- M4 小决策渐进授权（观察→预授权→扩大；可逆/可撤销/审计）。
- launchd 固定窗口提醒仍为可选，不默认安装。
- 本次未 commit / 未 push。
