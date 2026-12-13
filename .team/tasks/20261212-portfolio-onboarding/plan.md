# Plan 20261212-portfolio-onboarding

| 步骤 | 角色 | 依赖 | 状态 | 产出 |
|---|---|---|---|---|
| 1 | coordinator | - | done | task.md、contracts/onboarding-spec.md |
| 2 | backend | 1 | done | SKILL v1.1.0 + references/onboarding.md + README |
| 3 | coordinator | 2 | done | 模板/槽位/L1 三分支验收、临时 DB 走查、复盘 |

## 验收记录

- 2026-12-12：SKILL v1.1.0，frontmatter 合法，onboarding ref 308 行，3 个 references 链接存在。
- 临时 DB 走查：正常 active L1 注册 + doctor ok；3 active 时第 4 个 active 拒绝、queued 成功；已有 active L1 时新 L1 拒绝、L2 成功。
- `cs project add` 无 `--status`，status 从 `--file` 读取；active 项目 `state.summary` 必填。
- 默认 DB 未改动；未 commit/install。

## 决策记录

- 2026-12-12：onboarding 只创建“项目容器”，不写业务代码/任务；第一条任务交给 `/team-mode`。
- 2026-12-12：默认 L1；若已有 active L1，默认 L2 或 queued，不静默破例。
- 2026-12-12：只建本地目录与本地 git；远程仓库/推送/凭据一律另确认。
- 2026-12-12：写入前必须展示摘要并获得一次确认；不覆盖已有文件。
