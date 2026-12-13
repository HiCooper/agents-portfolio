# Plan 20261212-team-reporting

| 步骤 | 角色 | 依赖 | 状态 | 产出 |
|---|---|---|---|---|
| 1 | coordinator | - | done | task.md、contracts/reporting-spec.md |
| 2 | backend | 1 | done | team-mode checkpoints + portfolio-report 模板 + onboarding 标记 |
| 3 | coordinator | 2 | done | 模板 dry-run/写入/doctor/decisions 走查、复盘 |

## 验收记录

- 2026-12-12：team-mode 第 8 节 Portfolio checkpoints；`references/portfolio-report.md`；coordinator 硬约束；onboarding 写 `.team/portfolio.json`。
- 临时 DB 走查：模板 `cs report --dry-run`/实际写入 accepted；0 卡 status-only 通过；doctor errors=[]；open→decide→decided 链路通过。
- 文档修正：`reversibility` 为 `reversible|costly|irreversible`（不是 `easy`）；impact 含 critical。
- 明确这是 agent 协议，不是系统 hook；人不执行 `cs report`、不手写 JSON。

## 决策记录

- 2026-12-12：上报是项目 agent 的职责，不是人的职责；不要求人运行 cs report。
- 2026-12-12：用 `.team/portfolio.json` 做机器标记；没有标记的项目跳过 portfolio 上报。
- 2026-12-12：不在系统 hook 层做；先做 team-mode 协议，漏报由 doctor/页面空状态暴露。
- 2026-12-12：决策未回时项目可继续独立任务或明确 blocked，不伪造。
