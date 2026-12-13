# V1.1 Cockpit UI 契约

依赖后端契约 `decision-quality.md`。只改 `assets/index.html`（及必要的前端测试/README 截图说明）。

## 核心原则

- **不再显示任何每日配额**：删除“决策窗 x/y”“预算”“窗口”“超出预期上限”等表达。
- 画面仍然高密度、无卡片边框、无阴影；沿用现有 token，不引入新视觉体系。
- 状态未知时显示 `—` / “暂无样本”，不伪造质量数字。

## Header

四个 KPI：

| KPI | 值 | 来源 |
|---|---|---|
| 待决策 | open decisions 总数 | `today.projects[].open_decisions` 求和，或 `/api/audit.counts.open_decisions` |
| 已决策 | 今日 decided 数 | `/api/audit.counts.decided_today` |
| 当前批 | 当前批卡数 / `—` | `today.next_batch.decisions.length` |
| 到期 | `due_decisions`（含逾期）/ `—` | `/api/due.due_decisions` |

- “到期”在 `overdue > 0` 时可加 `is-danger-text`；否则普通。
- 刷新时并行请求 `/api/today`、`/api/audit`、`/api/doctor`、`/api/due`、`/api/calibration`；due/calibration 失败不能让整页失败。

## 决策卡

- `card-meta` 增加 class 中文标签：`general 综合`、`local_code 本地代码`、`tests_docs 测试文档`、`dep_patch 依赖补丁`、`dev_config 开发配置`、`architecture 架构`、`schema 数据模型`、`external 对外`、`production 生产`。
- class 标签用一个轻量 chip/文本，不加边框阴影；放在风险标签之后、ID 之前。
- 其余卡片信息不变；R3 二次确认不变；不自动执行。

## 当前批 head

- 显示：`当前批 · <batch.id> · <n> 张卡 · 按截止/影响排序 · 一次处理一张`。
- 删除 `windowZh(batch.window)` 的“时段/窗口”显示。
- 删除“超出预期上限”警告；单批 3 张是单次认知负担，不是每日上限。

## 审计栏

- 折叠标题：`审计 · 待决策 N`（没有窗口数字）。
- 展开项：`待决策`、`已决策`、`已延期`、`到期`、`推荐准确率`、`推翻率`。
  - 准确率/推翻率来自 `/api/calibration.overall.accuracy/override_rate`；null → `暂无样本`。
  - 百分比取整（如 86%），不加假精度。
- 删除“窗口”“预算”项。
- 关闭审计行为不变。

## 文案

- `windowZh`、`budgetZh`、`budgetClass` 若不再使用则删除；不要留下死代码。
- 帮助弹窗/空状态中不得出现“窗口用完/预算超支/每日上限”。
- `下一窗口` → `下一检查点`（若仍需显示时间），或直接不显示。

## 验收

- `grep -n '决策窗\|预算\|窗口\|超出预期上限' assets/index.html` 无结果（帮助文案如确需保留“检查点”可另说）。
- 浏览器 127.0.0.1:8766（临时端口）打开无 JS 报错；header/审计/卡片 class/质量数字正常；移动宽度无横向滚动。
- 不修改后端源码；不 commit/push/install；不改运行中的 8765 服务。
