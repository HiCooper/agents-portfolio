# Plan — V1.1 决策质量基线

## 拆解

| # | 工作 | 角色 | 依赖 | 状态 |
|---|---|---|---|---|
| 1 | migration 002 + class/outcome/calibration + due 决策驱动 + 测试/文档 | backend | 契约冻结 | done (102 tests) |
| 2 | cockpit 移除配额标签、展示 class/质量 | frontend | #1 API 可用 | done |
| 3 | 验收命令、重置 demo、页面走查 | coordinator | #1/#2 | done |
| 4 | 复盘与知识沉淀 | coordinator | #3 | done |

## 分派

### #1 backend

- 任务卡：`.team/tasks/20261213-v11-decision-quality/task.md`
- 契约：`.team/tasks/20261213-v11-decision-quality/contracts/decision-quality.md`
- 写入范围：`src/**`、`migrations/**`、`tests/**`、`README.md`、`ROADMAP.md`
- 禁止：`assets/index.html` 结构改动（前端任务）、agents-guild 正式知识文件、commit/push/install
- 验收：`cargo test`、迁移旧库、class 校验、outcome/calibration、due 决策驱动、doctor 不报配额

## 验收记录

- `cargo test`：102（30 单元 + 72 集成），0 failed。
- 旧库 001→002 自动迁移、二次幂等：测试覆盖；demo 重置后 3 卡带 `architecture/production/local_code`。
- 临时库 08:00 窗口外、10:00 截止卡：`window_kind=before` 且 `should_notify=true`；`notify --dry-run` 文案为“有 1 个 4 小时内到期”，无“未到窗口”。
- 拍板 + outcome + calibration：class/准确率/推翻率/返工率落库；空样本为 null；页面显示“暂无样本”。
- class 重报缺省保留：集成测试 `report_update_preserves_class_when_omitted`。
- cockpit：grep 无“决策窗/预算/窗口/超出预期上限”；390/320px 无横向滚动；桌面/移动/暗色截图 ` /tmp/v11-live-1440.png`、`/tmp/cockpit-v11-390.png`、`/tmp/v11-live-dark.png`。
- 8765 已重启为 V1.1 release；API today/due/audit/calibration 200，页面 KPI 3/0/2/1。
- `scripts/status.sh`：软链与角色知识库正常（backend 22 rules，frontend 8 rules）。
