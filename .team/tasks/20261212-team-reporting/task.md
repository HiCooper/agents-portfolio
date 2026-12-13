# Task 20261212-team-reporting — 项目会话自动上报 portfolio

## 目标

让项目会话的协调者/agent 在检查点自动执行 `cs report`，把状态和决策卡写进 portfolio；**人不需要手写 JSON，也不需要执行 `cs report`**。人只在 cockpit 页面或 `/portfolio` 上拍板。

## 背景

- portfolio CLI 已有 `cs report` / `cs decisions`；但 team-mode 还没把上报写进协议。
- 项目 `CLAUDE.md` 有说明，但缺少机器可读的项目标记和检查点清单。
- 当前实际靠 agent 自觉；需要明确的 checkpoint + 模板，降低漏报。

## 范围

做：

- `agents-guild/skills/team-mode/SKILL.md` 增加「Portfolio checkpoints」段落
- `agents-guild/skills/team-mode/references/portfolio-report.md`：何时上报、JSON 模板、R3/evidence/默认动作、轮询结果、失败处理
- `agents-guild/agents/coordinator.md` 增加一条：项目有 `.team/portfolio.json` 时，按 checkpoints 上报
- `agents-guild/skills/portfolio/references/onboarding.md`：onboarding 额外写 `.team/portfolio.json` 标记；项目 CLAUDE.md 引用 team-mode 上报
- 用临时 DB + 临时项目走查一次 `cs report` 模板

不做：

- 不改 `cs` Rust CLI
- 不做系统级 hook / daemon（明确说明是 agent 在 checkpoint 执行）
- 不自动决策、不自动执行默认动作
- 不 commit/install

## 验收标准

- [ ] `.team/portfolio.json` 模板：`{"project_id":"...","db":"...","report_file":".team/portfolio-report.json"}`
- [ ] team-mode 启动时读取该文件；存在才启用 portfolio 上报
- [ ] 4 个 checkpoint：任务开始、阻塞/需要决策、任务完成、（可选）计划变更
- [ ] 每个 checkpoint 由协调者运行 `cs report --project <id> --file .team/portfolio-report.json`；不要求人执行
- [ ] 上报模板覆盖 0–3 张卡、summary/rationale/confidence/execute_at、evidence、R3 requires_human、P0/P1 deadline
- [ ] 上报后可 `cs decisions --project <id> --status decided --json` 取人工结果
- [ ] 决策未回时，项目可继续独立任务或明确 blocked；不伪造结果
- [ ] 走查：临时 DB + 项目，`cs report` 成功，`cs doctor` 无新增 error
- [ ] skill frontmatter/链接合法；中文、简洁

## 约束

- 只写 `agents-guild/skills/team-mode/`、`agents-guild/agents/coordinator.md`、`agents-guild/skills/portfolio/references/onboarding.md`、handoff、inbox
- 不修改 portfolio 代码/契约/task/plan/knowledge
- 不 commit/install；临时 DB/目录用完清理
- 明确：这是 agent 行为协议，不是系统 hook；漏报时用 doctor/页面空状态发现

## 涉及角色

- **backend**：team-mode 协议 + 模板 + onboarding 标记
- **coordinator**：契约、模板走查、复盘

## 参考

- 契约：`.team/tasks/20261212-team-reporting/contracts/reporting-spec.md`
- CLI：`README.md`
- 现有 skill：`agents-guild/skills/portfolio/references/onboarding.md`
