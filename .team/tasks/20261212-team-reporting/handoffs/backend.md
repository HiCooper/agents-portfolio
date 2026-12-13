# backend 交付单 — 20261212-team-reporting

- 结论：done
- 完成内容：team-mode 增加 Portfolio checkpoints 协议；新增上报 reference；coordinator 增加硬约束；onboarding 增加 `.team/portfolio.json` 标记与 CLAUDE.md 引用。

## 产出

- `/Users/xuean/Projects/agents-guild/skills/team-mode/SKILL.md`
  - 启动序列第 6 步读取 `.team/portfolio.json`
  - 新增第 8 节 Portfolio checkpoints（4 个 checkpoint、命令、取结果、失败处理）
  - 参考区新增 portfolio-report.md
- `/Users/xuean/Projects/agents-guild/skills/team-mode/references/portfolio-report.md`（新增）
  - 完整上报模板、启用条件、checkpoint 表、字段硬约束（summary/evidence/confidence/execute_at/P0-P1 deadline/R3）、取人工结果、失败处理、非目标
- `/Users/xuean/Projects/agents-guild/agents/coordinator.md`
  - 硬约束新增 Portfolio checkpoint（有 `.team/portfolio.json` 时，agent 执行，不要求用户）
- `/Users/xuean/Projects/agents-guild/skills/portfolio/references/onboarding.md`
  - 容器文件增加 `.team/portfolio.json`；新增该文件模板
  - CLAUDE.md 模板引用 team-mode 上报协议（用户只拍板，不执行 cs report、不手写 JSON）
  - 存在性检查、写入步骤、确认摘要、走查清单同步

## 证据

- 临时 DB 走查（全程 `PORTFOLIO_DB=/tmp/portfolio-report-walkthrough-20261212/portfolio.db`，已 `rm -rf` 清理）：
  - `cs init --json` → `ok:true`，`demo_seeded:0`
  - `cs project add --id proj-walkthrough ... --file project.json --json` → `ok:true`
  - `cs report ... --dry-run --json` → `{"ok":true,"would_accept":["D-proj-walkthrough-20261213-001"]}`
  - `cs report ... --json` → `{"ok":true,"accepted":["D-proj-walkthrough-20261213-001"]}`
  - 0 卡 status-only：`cs report --file - --dry-run --json` → `{"ok":true,"would_accept":[]}`
  - `cs doctor --json` → `errors: []`（仅既有 audit-window warning）
  - `cs decisions --status open --json` → 1 张 open；模拟 `cs decide ... approve` 后 `--status decided --json` → 返回 option_id/rationale，证明取结果链路可用
- 默认 DB `~/Projects/portfolio/data/portfolio.db` 未改动（mtime 仍为 12-12 21:53）。
- 未 commit / install。

## 契约变更

- 无。严格按 `contracts/reporting-spec.md` 实现；未改 portfolio 代码/契约/task/plan/knowledge。

## 未决与风险

- 这是 agent 行为协议，不是系统 hook：漏报无自动触发，只能由 `cs doctor` 与页面空状态暴露；协议中已写明。
- 走查发现 `cs project add --file` 的 `phase` 只接受 `new|active|mature|maintenance`（`build` 被拒），与本次上报模板无关，未改 CLI。
- 决策未回时项目可继续独立任务或明确 blocked；协议明确禁止伪造/自选。

## 知识候选

- 1 条，已写入 `memory/backend/inbox.md`。
