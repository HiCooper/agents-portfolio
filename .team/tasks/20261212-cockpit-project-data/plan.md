# Plan 20261212-cockpit-project-data

| 步骤 | 角色 | 依赖 | 状态 | 产出 |
|---|---|---|---|---|
| 1 | coordinator | - | done | task.md、contracts/data-spec.md |
| 2 | backend | 1 | done | agents 字段 + today 详情 + tests + team-mode 模板 |
| 3 | coordinator | 2 | done | JSON/缺省/清空/非法值验收、复盘 |

## 验收记录

- 2026-12-12：71 tests（25 单元 + 46 集成）全绿。
- 独立探针：report agents→today 暴露 goal/current_work/3 agents/agents_running=1/reported_at；缺省保留；`[]` 清空；空 role/非法 status 拒绝。
- team-mode 模板已加 agents 示例与完成时 `[]` 清空。
- 未改页面/契约；未 commit。

## 决策记录

- 2026-12-12：agents 由项目协调者上报，不做进程自动探测。
- 2026-12-12：字段存在才替换；缺省保留；完成时发 [] 清空。
- 2026-12-12：不新增 schema，存 state_json。
