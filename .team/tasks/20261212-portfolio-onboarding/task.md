# Task 20261212-portfolio-onboarding — `/portfolio new`

## 目标

在 portfolio skill 里加 `/portfolio new`：通过 5 个问题 + 一次确认，自动创建本地项目骨架、生成边界 `project.json`、项目 `CLAUDE.md`、`.team/knowledge` 骨架，注册到 portfolio，并跑 doctor。人只需要做判断和批准。

## 背景

- `cs` 已支持 project update/pause/resume、active-only WIP、active-only planner。
- 目前新项目仍要手工建目录、写 project.json、`cs project add`；没有 onboarding 流程。
- 3 个 active 上限、最多一个 active L1；demo 不占名额。

## 范围

做：

- `agents-guild/skills/portfolio/SKILL.md` 增加 `/portfolio new` 模式与简介
- `agents-guild/skills/portfolio/references/onboarding.md`：问题、默认值、project.json 模板、项目 CLAUDE.md 模板、槽位/ L1 处理、确认与执行步骤
- 必要时更新 `agents-guild/README.md` 的 portfolio 描述
- 用临时 DB / 临时目录做一次 onboarding 走查

不做：

- 不改 `cs` Rust 代码
- 不自动 push / 建远程仓库 / 加凭据
- 不自动 pause 现有项目（必须用户确认）
- 不 commit / install

## 验收标准

- [ ] `/portfolio new` 会先跑 `cs project list --json` / `cs doctor --json`，报告 active real / active L1 / demo
- [ ] 3 active 时默认 queued 或让用户选择 pause 一个；不静默超限
- [ ] 另一个 active L1 存在时，新项目默认 L2 或排队；解释原因
- [ ] 问 5 类问题：目标/成功标准、不在范围、目录、R2/外部服务、预算、autonomy（默认 L1）
- [ ] 写入前展示 10 行摘要并要求确认
- [ ] 确认后创建本地目录（可 `git init`，仅本地）、`project.json`、`CLAUDE.md`、`.team/knowledge/INDEX.md`
- [ ] `cs project add` 注册成功；失败（名额/L1/参数）原样报告，不强行写入
- [ ] `cs doctor` 通过并展示 warnings
- [ ] 输出 project ID、autonomy、下一步 `/team-mode`
- [ ] 不建远程仓库、不 commit、不 install、不覆盖已存在文件（需确认）
- [ ] 走查使用 `/tmp` 临时 DB/目录，默认 DB 不被修改

## 约束

- skill 源码在 `agents-guild/skills/portfolio/`；生效目录是软链
- 只写 `agents-guild/skills/portfolio/`、`agents-guild/README.md`、handoff、inbox
- 不修改 portfolio `.team` 契约/task/plan/knowledge
- 中文、简洁；细节放 references

## 涉及角色

- **backend**：skill/onboarding 文档
- **coordinator**：验收、模板检查、临时走查、复盘

## 参考

- 契约：`.team/tasks/20261212-portfolio-onboarding/contracts/onboarding-spec.md`
- 生命周期：`.team/tasks/20261212-project-lifecycle/`
- CLI：`README.md`
