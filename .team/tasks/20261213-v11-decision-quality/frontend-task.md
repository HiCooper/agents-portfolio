# V1.1 Cockpit 前端任务

## 目标

把 cockpit 从“每日 4 决策窗/预算”改为**决策队列 + 质量校准**视图：顶部显示待决策/已决策/当前批/到期，审计栏显示准确率/推翻率，决策卡显示 class；移除所有配额暗示。视觉仍保持现有高密度、无边框、无阴影。

## 必须改

1. Header 4 个 KPI：`待决策`（open）、`已决策`（today decided）、`当前批`（卡数）、`到期`（due_decisions，含逾期）。
2. 删除 `决策窗`、`预算`、`今日卡片` 旧 KPI；删除相关 JS 变量/映射（`budgetZh`、`budgetClass`、`windowZh` 若不再用）。
3. 审计折叠标题：`审计 · 待决策 N`；展开项：待决策/已决策/已延期/到期/推荐准确率/推翻率。准确率/推翻率 null → `暂无样本`。
4. 并行拉取 `/api/due` 与 `/api/calibration`；失败不阻塞 today/audit/doctor，显示 `—`。
5. 决策卡 meta 显示 class 中文标签（通用/local_code 等），不加新边框/阴影；沿用 `.risk-tag` 文本样式。
6. 当前批 head 删除 window/时段/“超出预期上限”；显示按截止/影响排序。
7. 帮助/空状态不得出现“窗口用完/预算超支/每日上限”。

## 边界

- 只改 `assets/index.html`；不改 `src/**`、migrations、README/ROADMAP。
- 不改 R3 二次确认、拍板/延期/关闭审计逻辑。
- 不 commit/push/install；不杀 8765 服务。
- 验证用临时 DB + `127.0.0.1:8766`；完成后关掉临时服务。

## 验收

- `grep -n '决策窗\|预算\|窗口\|超出预期上限' assets/index.html` 无结果（“下一检查点”不算）。
- `cargo build` 成功；临时 8766 页面加载、API 五路请求正常、无 JS 报错。
- 桌面/移动宽度无横向滚动；class chip、质量数字、到期 KPI 可见。
- 交付单 `.team/tasks/20261213-v11-decision-quality/handoffs/frontend.md`，写明命令与结果；inbox 0–3 条。
