# Cockpit Redesign Brief

## 1. 定位

本地单用户、`127.0.0.1` 的**组合驾驶舱**，是人的主界面：

- 看 3 个 active 项目的状态与风险
- 看项目详情（目标、当前工作、运行中 agents）
- 处理当前批 1–3 张决策卡
- 日终审计

不是营销 dashboard，不追求大卡片/大留白；要**高密度、可扫读、决策优先**。

## 2. 当前问题

- 3 个项目用大 lane，信息量低；首屏浪费空间。
- 项目只有 summary/next action，没有 goal、current_work、agents。
- 决策卡很大，一屏只能看一张。
- 项目详情缺失；看不出“这个项目现在在干什么、几个 agent 在跑”。

## 3. 数据（/api/today）

```json
{
  "date": "2026-12-12",
  "config": {"decision_windows": 4, "max_cards_per_window": 3, ...},
  "attention": {"windows_used": 1, "cards_used": 2, "budget_status": "ok", ...},
  "projects": [
    {
      "id": "demo-c", "name": "订单迁移", "status": "active", "phase": "new",
      "autonomy": "L1", "goal": "两周内完成订单表迁移并保持回滚可用",
      "summary": "迁移脚本已就绪；等待批准",
      "current_work": "订单表迁移",
      "agents": [{"role": "backend", "status": "running", "task": "迁移脚本"}],
      "agents_running": 1,
      "next_human_action": "批准迁移窗口",
      "open_decisions": 2,
      "risks": [{"id": "R-1", "description": "回滚未演练", "severity": "high"}],
      "reported_at": "2026-12-12T22:00:00+08:00"
    }
  ],
  "next_batch": {
    "id": "B-...", "window": "11:30", "project_ids": ["demo-c"],
    "decisions": [
      {
        "id": "D-...", "title": "批准订单表迁移", "question": "...",
        "priority": "P1", "impact": "high", "reversibility": "costly",
        "risk_class": "R3", "deadline": "...",
        "recommendation": {"option_id": "approve", "rationale": "...", "confidence": 80},
        "options": [...], "evidence": [...], "default_action": {...}
      }
    ]
  },
  "warnings": [...]
}
```

`/api/audit`：counts/attention/closed/audit。
`/api/doctor`：errors/warnings。

## 4. 四个核心任务

1. **10 秒组合扫描**：3 个项目的 goal、current_work、agents_running、open_decisions、risk 最高项、autonomy/status、下一个检查点。
2. **项目详情**：选中项目后看完整 goal、current_work、agents（role/status/task）、risks、open decisions、reported_at；不要离开 cockpit。
3. **决策队列**：当前批 1–3 张卡；推荐/默认/证据/选项；批准/拒绝/延期；R3 二次确认；无自动决策。
4. **审计**：counts、attention、关闭/已关闭。

## 5. 密度与布局要求

- 桌面 1440×900：首屏看到 3 项目 + 当前批至少 2 张卡的关键信息 + 审计摘要。
- 推荐结构（交互设计可调整）：左侧项目列表/项目详情，右侧决策队列；顶部 KPI 条；底部审计条。
- 项目行用紧凑表格/列表，不要大卡片；决策卡用紧凑行/分组，不要营销卡片。
- 字体层级少、间距紧凑；数字用等宽；状态用色块/点；不要大面积渐变/装饰。
- 移动端单列，项目详情可折叠/抽屉；无横向滚动。

## 6. 交互要求

- 项目选择：点击行切换详情；保留当前选中。
- 项目详情：侧栏/抽屉/行内展开三选一，由交互设计决定；不离开页面。
- 决策：一次处理一张；推荐项突出；R3 二次确认；defer 需要时间。
- 键盘：项目切换、卡片选择、刷新、关闭详情；具体键位由交互设计定。
- 30 秒自动刷新（可见时）；POST 后刷新。
- 状态：无项目（引导 `/portfolio new`）、quiet、doctor error（禁用拍板）、API error（保留上次数据）。
- 不自动决策、不自动执行默认动作。

## 7. 交付物

- `design/interaction-spec.md`：IA、布局、项目详情、键盘、状态、密度规则、wireframe（ASCII 或 HTML sketch）。
- `design/visual-spec.md`（视觉阶段）：tokens、排版、间距、颜色、组件状态、响应式、亮/暗色。
- 前端：新 `assets/index.html`，单文件、无 CDN/构建。

## 8. 验收

- 首屏信息密度达到 brief 第 5 节。
- 项目详情能看到目标/当前工作/agents。
- 决策/审计/状态/键盘可用。
- 无外部资源、无自动决策、移动端无横向滚动。

## 9. 用户视觉反馈（硬约束）

- **不要用大量边框线条**。最终 UI 不把每个项目行/卡片/区块都包框。
- 用留白、底色层次、字重、状态点、必要处的 1px hairline 分割线建立层级。
- 不使用嵌套边框、重阴影、大圆角卡片墙；wireframe 的线是结构，不是最终视觉。
- 视觉稿必须按这个方向出，而不是给 wireframe 上色。

