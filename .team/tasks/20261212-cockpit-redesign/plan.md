# Plan 20261212-cockpit-redesign

| 步骤 | 角色 | 依赖 | 状态 | 产出 |
|---|---|---|---|---|
| 1 | coordinator | - | done | task.md、design-brief.md |
| 2 | backend | 1 | todo | 项目详情数据（并行） |
| 3 | interaction-designer | 1 | todo | interaction-spec + wireframe |
| 4 | visual-designer | 3 | in_progress | visual-spec + mock（无边框重线） |
| 5 | frontend | 2,4 | in_progress | 新 `assets/index.html` |
| 6 | coordinator | 5 | todo | 页面/数据/测试验收、复盘 |

## 决策记录

- 2026-12-12：页面定位为高密度组合驾驶舱，不是营销 dashboard。
- 2026-12-12：项目详情用可选/展开面板；决策队列是主视觉。
- 2026-12-12：先交互、后视觉、再前端；后端数据并行。
- 2026-12-12：不引入前端框架/构建；单文件内联。
