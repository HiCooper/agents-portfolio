# Plan 20261213-m2-agent-reporting

| 步骤 | 角色 | 依赖 | 状态 | 产出 |
|---|---|---|---|---|
| 1 | coordinator | - | done | task.md、contracts/m2-spec.md |
| 2 | backend | 1 | done | checkpoint/agent/doctor/team-mode/tests |
| 3 | coordinator | 2 | done | 命令/today/doctor/模板独立验收、复盘 |

## 验收记录

- 2026-12-13：91 tests（30 单元 + 61 集成）全绿；build/clippy 通过。
- 独立探针：checkpoint 写 status/agents/current_work/reported_at 且不产生 decision；缺省 agents 保留、clear 清空、重复 role 后者覆盖、task 冒号保留、非法/超 20/互斥拒绝；agent start/finish/list、finish 两次 noop、reported_at 不变；doctor done+running、>24h、重复 role、>20 全部命中。
- team-mode/onboarding 文档已同步 checkpoint + report 分工。

## 决策记录

- 2026-12-13：checkpoint 只做状态/agents，不塞 decision；decision 仍用 report。
- 2026-12-13：agents 格式 `role=status[:task]`；重复 role 后者覆盖；`--clear-agents` 与 `--agent` 互斥。
- 2026-12-13：doctor 对 done+running、>24h、>20 给 warning/error；不自动清 agents。
- 2026-12-13：不做 SSE；页面 30s 轮询已足够；hook 后续。
