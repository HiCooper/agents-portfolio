# V1.1 决策质量基线

## 目标

让 portfolio 从“按固定窗口/批次配额催人”转为**按决策质量与期限驱动**：每张决策卡有类别，拍板后可记录结果，系统能按类别/置信度校准推荐准确率；提醒只因为决策到期、逾期、P0 或审计到期而出现。

本阶段**不自动执行任何决策**，R3 永远人工。

## 范围

### In

- Schema migration 002：`decisions.class`、`decisions.outcome_json`；旧库自动迁移。
- 决策 `class` 枚举与报告校验（缺省 `general`，向后兼容）。
- `cs outcome`：对已决策卡记录结果/证据/推荐是否正确/是否人工推翻。
- `cs calibration [--project] [--json]`：按类别、置信度分桶统计准确率、推翻率、结果分布。
- `cs due` / `cs notify` 改为决策驱动：deadline 临近、逾期、P0、审计到期；不再要求落在某个固定窗口。
- 移除“每日 4 决策窗/5 批”的硬性约束表达：doctor 不再把超额当 warning；页面所需字段不再暗示配额（UI 另派）。
- 后端 `/api/calibration` 只读端点，供 cockpit 展示。
- 测试、README/ROADMAP 同步。

### Out

- 不自动执行 default_action；不新增自动拍板。
- 不改 cockpit 视觉/布局（下一步前端任务）。
- 不做真实项目接入、workspace/session。
- 不安装 launchd；固定窗口脚本保留为可选基础设施。

## 验收

1. `cargo test` 全绿；新增迁移、class、outcome、calibration、due 的单元/集成测试。
2. 旧 schema_version=1 的 DB 执行任意 `cs` 命令后自动到 version 2，旧决策 `class='general'`、`outcome_json=NULL`。
3. 报告一张无 `class` 的卡可写入，`cs today --json` 显示 `"class":"general"`；非法 class 被拒绝且不写入。
4. 对 open 卡执行 `cs outcome` 报错；对 decided 卡记录 outcome 后，`cs decisions --json` 能读到 outcome。
5. `cs calibration --json` 输出可验证的 overall/classes/confidence_buckets；无 outcome 时准确率为 null 而不是 0。
6. `cs due --json` 在“无窗口/窗口外但有逾期或 P0 或临期决策”时 `should_notify=true`；只有普通 open 卡且未临期时为 false；`notify_key` 对同一 due 集合稳定、集合变化时变化。
7. `cs notify --dry-run` 的文案体现 due 原因，不再出现“未到决策窗口”作为不提醒理由。
8. `cs doctor` 不再因 `windows_used > decision_windows` 报 warning/error；R3、批次、残留、陈旧检查保持。
9. 所有写入失败必须回滚，不能留下半张卡/半条 outcome。

## 约束

- 只改 `/Users/xuean/Projects/portfolio` 下的 `src/`、`migrations/`、`tests/`、`README.md`、`ROADMAP.md`、`assets/index.html` 仅限移除配额文案所需（前端任务会接管页面，若需改动请只做最小字段兼容）。
- 不新增重量级依赖；沿用 rusqlite/serde/chrono/anyhow。
- 时间统一走 `db::now()` / `PORTFOLIO_NOW`，测试可复现。
- 不直接改 SQLite 文件；迁移只走 SQL 文件。
- 不 commit、不 push、不安装。
- 角色卡：`/Users/xuean/Projects/agents-guild/agents/backend.md`。

## 角色

- backend（主实现）
- coordinator（验收、页面/文档协同）
