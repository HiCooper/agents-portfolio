# Task 20261212-project-lifecycle — 项目生命周期与 active-only WIP

## 目标

让 portfolio 可以真正运营 3 个项目：支持项目 update/pause/resume、只统计 active 项目的 WIP、planner 排除 paused/queued 的决策、doctor 只对 active real 项目做上限校验。为 `/portfolio new` onboarding 提供前置能力。

## 背景

- 当前只有 `cs project add/list/show`；3 个 slot 满了不能暂停/替换，autonomy 也不能改。
- doctor 的 `max_active_projects` 统计所有非 demo 项目，queued/paused 也会被算进去。
- planner 会从 paused/queued 项目拉决策。

## 范围

做：

- `cs project update <id> [--name] [--goal] [--phase] [--autonomy] [--status] [--file]`
- `cs project pause <id>` / `cs project resume <id>`
- `project add` 在 status=active 时执行 WIP / L1 检查
- planner 只从 active 项目取候选
- doctor 只统计 active real 项目；L1 只统计 active real
- README 命令与语义说明
- 单元/集成测试

不做：

- 不做 `/portfolio new` skill（下一任务）
- 不做通知/自动调度
- 不改 SQLite schema（现有列足够）

## 验收标准

- [ ] `project update` 可改 name/goal/phase/autonomy/status/envelope/risk_caps/state 等；id 不可改
- [ ] `pause` / `resume` 幂等；resume 时检查 3 active 上限
- [ ] 第 4 个 active real 项目被拒绝；第 4 个 queued 项目允许
- [ ] 同一时间第二个 active real L1 被拒绝；L2 允许
- [ ] paused 项目的 open decisions 不出现在 `next`；resume 后重新出现
- [ ] doctor 不再把 queued/paused/demo 算进 3 个 active 上限或 L1 上限
- [ ] `project update` 不存在/非法 enum 报错
- [ ] 原有 45 tests 继续通过
- [ ] README 更新

## 约束

- Rust 1.99；只改 `src/`、`tests/`、`README.md`、handoff、inbox
- 不改 `.team` 契约/task/plan
- 不 commit、不安装、不动默认 DB
- 不改 SQLite schema

## 涉及角色

- **backend**：实现 + 测试 + README
- **coordinator**：契约、验收、边界复现、复盘

## 参考

- 契约：`.team/tasks/20261212-project-lifecycle/contracts/lifecycle-spec.md`
- CLI 现状：`README.md`
- 项目知识：`.team/knowledge/INDEX.md`
