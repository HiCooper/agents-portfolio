# Handoff — backend · 20261212-portfolio-onboarding

结论：done

## 产出

- `/Users/xuean/Projects/agents-guild/skills/portfolio/SKILL.md`
  - version 1.1.0；description 增加「新起项目 / 注册项目到 portfolio」触发
  - 新增「新项目 onboarding」段落；模式表增加 `/portfolio new` / `onboard`；参考区增加 onboarding 链接
- `/Users/xuean/Projects/agents-guild/skills/portfolio/references/onboarding.md`
  - 只读预检、3 active / 已有 active L1 / demo 三个分支
  - 5 类问题（6 个提示）、默认值、project.json / CLAUDE.md / knowledge INDEX 模板
  - ≤10 行确认摘要、执行步骤、槽位处理（pause/update/resume）、失败处理、安全边界、临时 DB 走查
- `/Users/xuean/Projects/agents-guild/README.md`
  - portfolio skill 描述补充 `/portfolio new`

未修改 `/Users/xuean/Projects/portfolio/` 下的代码、契约、task/plan/knowledge；未 install、未 commit。

## 与真实 CLI 对齐

- `cs project add --id --name --goal [--phase] [--autonomy] [--file] [--json]`，**没有 `--status`**；status 只从 `--file` 读取，缺省 `active`。
- `cs project update <id> [--autonomy] [--status] ... [--file]`；flag 覆盖 file；无变更报错。
- `cs project pause/resume <id> --json`；幂等；resume 在满员时返回 `ok:false`。
- `cs doctor --json` 输出 `{ok, errors, warnings}`，有 errors 时退出码 2。
- active real 项目缺少非空 `state.summary` 会让 doctor 报错；模板已包含该字段。

## 证据（临时 DB + 临时目录，已清理）

1. 基础流程：模板 `project.json` 通过 JSON 解析；`cs project add ... --json` 返回 `ok:true`；`cs doctor --json` 返回 `{"errors":[],"ok":true,"warnings":["today's audit window ..."]}`，退出码 0。
2. 3 active 分支：
   - 第 4 个 active 被拒：`cannot activate project: 3 active real project(s), max_active_projects is 3...`，退出码 1。
   - 同项目改 `status=queued` 注册成功。
   - 模拟用户确认后 `cs project pause a --json` 成功；`cs project resume d --json` 成功（`changed:true`）。
   - 最终状态 `a=paused, b/c/d=active`；doctor `ok:true`。
3. 已有 active L1 分支：
   - 新 L1 被拒：`cannot activate L1 project: 1 other active real L1 project(s), max_l1_projects is 1...`。
   - 新 L2 注册成功。
   - 模拟用户确认后 `cs project update old --autonomy L2 --json`（`changed:["autonomy"]`），再注册新 L1 成功；doctor `ok:true`。
4. demo 分支：`cs init --demo` 后注册真实 L1 成功；demo 不占名额；doctor warnings 含 `demo data is present; run 'cs demo reset' before real use`，`ok:true`。
5. 文档校验：
   - Ruby YAML 解析 SKILL.md frontmatter 成功：keys `description/metadata/name/version`，onboarding 触发文本存在。
   - 代码围栏数量为偶数（SKILL 2、onboarding 20）。
   - SKILL.md 中 3 个 references 链接均存在。
   - `scripts/status.sh` 显示 portfolio 软链正常。
6. 临时文件 `/tmp/onboard-*` 已清理；默认 DB `~/Projects/portfolio/data/portfolio.db` mtime 仍为 21:53，未被本次走查修改。

## 验收对照

- [x] 先跑 `cs project list --json` / `cs doctor --json`，报告 active real / active L1 / demo
- [x] 3 active 默认 queued 或让用户选择 pause，不静默超限
- [x] 已有 active L1 时默认 L2 或 queued，并解释原因
- [x] 5 类问题（6 个提示）：目标/成功标准、不在范围、目录、R2、预算、autonomy
- [x] 写入前 ≤10 行摘要确认
- [x] 确认后创建本地目录（仅本地 git init）、project.json、CLAUDE.md、.team/knowledge/INDEX.md
- [x] `cs project add` 注册；失败原样报告
- [x] `cs doctor` 展示 errors/warnings
- [x] 输出 project ID、autonomy、下一步 `/team-mode`
- [x] 不建远程、不 commit、不 install、不覆盖已有文件
- [x] 走查只用临时 DB/目录，默认 DB 未改

## 契约变更

无。

## 未决与风险

- 预检时 `cs doctor` 可能已有与 onboarding 无关的 error；文档要求原样列出并先问用户，不保证最终 doctor 全绿。
- 契约标题写「5 类问题」，正文列出 6 个提示项；文档按正文 6 项实现，标题保留「5 类」。
- 走查的 doctor warning 含时间相关的 `today's audit window (17:30) passed`，这是环境/时间导致，不是 onboarding 错误。

## 知识候选

2 条，已追加到 `/Users/xuean/Projects/agents-guild/memory/backend/inbox.md`。
