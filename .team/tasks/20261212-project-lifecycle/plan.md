# Plan 20261212-project-lifecycle

| 步骤 | 角色 | 依赖 | 状态 | 产出 |
|---|---|---|---|---|
| 1 | coordinator | - | done | task.md、contracts/lifecycle-spec.md |
| 2 | backend | 1 | done | update/pause/resume + active-only WIP + tests + README |
| 3 | coordinator | 2 | done | 57 tests、4th active/L1/paused 决策独立复现、复盘 |

## 验收记录

- 2026-12-12：57 tests（24 单元 + 33 集成）全绿；release/clippy 通过。
- 独立复现：3 active + queued 通过；第 4 个 active 拒绝；resume 在 3 active 时拒绝，pause 一个后成功；第二个 active L1 拒绝，pause L1 后新增成功；paused 决策不进 next，resume 恢复；`update/file` 合并与 enum/无变更校验通过；demo L1 不阻塞真实 L1。

## 决策记录

- 2026-12-12：WIP 只统计 `is_demo=0 AND status='active'`；demo 不阻塞真实 onboard。
- 2026-12-12：L1 上限只统计 active real；paused/queued 的 L1 不占用。
- 2026-12-12：planner 只从 active 项目取候选；paused/queued 的 open decision 保留但不展示。
- 2026-12-12：`project update` 的 flags 覆盖 `--file`；id 不可改。
