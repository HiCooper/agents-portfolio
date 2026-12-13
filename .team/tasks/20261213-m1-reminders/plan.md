# Plan 20261213-m1-reminders

| 步骤 | 角色 | 依赖 | 状态 | 产出 |
|---|---|---|---|---|
| 1 | coordinator | - | done | task.md、contracts/due-spec.md、ROADMAP |
| 2 | backend | 1 | done | due/notify/api/scripts/tests |
| 3 | coordinator | 2 | done | due/notify/plist/API 独立验收、复盘 |

## 验收记录

- 2026-12-13：82 tests（30 单元 + 52 集成）全绿；clippy/release 通过。
- 独立探针：due before/decision/audit/after、只读 batches/attention/events/meta 不变；notify dry-run 无 meta、去重 skip、force 发送；`/api/due` 200 且只读；plist lint OK。
- 默认 DB demo 决策已处理完，页面进入 quiet；已重置为干净 demo。

## 决策记录

- 2026-12-13：`due` 只读；`notify` 才写去重状态（meta）。
- 2026-12-13：同一窗口去重；P0 可单独提醒；`--force` 用于测试/重发。
- 2026-12-13：提醒只发“去看 cockpit”，不替用户决策。
- 2026-12-13：launchd 由用户手动安装，不自动改系统。
