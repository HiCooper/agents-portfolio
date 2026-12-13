# Task 20261212-portfolio-skill — `/portfolio` 幕僚长 skill

## 目标

在 `agents-guild/skills/portfolio/` 写一个 Claude Code skill，把 `cs` CLI 的 5 个 touchpoint（4 个决策窗 + 1 个日终审计）串成每日节奏：读组合、呈现 1–3 张决策卡、记录拍板/延期、跑审计。状态全部在 `cs`/SQLite，skill 不持有状态。

## 背景

- `cs` v0 CLI 已验收：portfolio state、decision cards、batch planner、audit、doctor、demo。
- 用户选择 Claude Code `/portfolio` skill 作为第一个幕僚长 LLM 客户端；DSH 先用 `cs --json`。
- 5 个 touchpoint = 4 个决策窗 + 1 个审计；每窗 1–3 张卡、只装一个项目；5 是上限，不是目标。

## 范围

做：

- `agents-guild/skills/portfolio/SKILL.md`
- `agents-guild/skills/portfolio/references/card-format.md`
- `agents-guild/skills/portfolio/references/daily-rhythm.md`
- `agents-guild/README.md` 的 skills 列表加 `portfolio`
- 安装说明（软链），但不实际安装（协调者验收后装）

不做：

- 改 `cs` CLI / SQLite / portfolio Rust 代码
- 自动调度项目 agent / 自动执行默认动作
- 通知、daemon、HTTP、Web UI
- 多用户/云同步

## 验收标准

- [ ] frontmatter 合法：`name: portfolio`、version、description、`metadata.requires.bins: ["cs"]`
- [ ] `/portfolio` 默认：读 `cs today --json`，展示 3 行组合 + attention + 下一个 touchpoint
- [ ] 决策窗：用 `cs next --json` 呈现 1–3 张卡，一次一张，按 `references/card-format.md`
- [ ] 用户选项后调用 `cs decide`/`cs defer`，并回读 `cs today --json` 确认 attention
- [ ] 审计窗：`cs audit` 展示，`cs audit --close` 关闭；重复关闭不重复写
- [ ] 预算：`attention.windows_used >= decision_windows` 时不再塞新决策窗；quiet 分支不发明卡
- [ ] R3 永远要求用户明确拍板；不说“已自动执行”
- [ ] `cs` 缺失/DB 未初始化时给安装/初始化命令，不伪造状态
- [ ] 不直接改 SQLite；不 commit/install
- [ ] 用 demo DB 手动走查：`/portfolio` → 一张卡 → `cs decide` → `/portfolio audit`

## 约束

- skill 源码在 `agents-guild/skills/portfolio/`，生效目录只放软链（遵循 skill-authoring）
- 中文、简洁；SKILL.md 控制在 ~120 行，细节放 references
- 只通过 `cs` 读写；JSON 解析用 `python3 -c` 或直接读 JSON
- 不修改 `portfolio/.team/` 的契约/task/plan；只写 handoff 和 backend inbox

## 涉及角色

- **backend**：写 skill 与 references
- **coordinator**：验收、安装软链、demo 走查、复盘

## 参考

- 契约：`.team/tasks/20261212-portfolio-skill/contracts/skill-spec.md`
- CLI 行为：`~/Projects/portfolio/README.md`
- 项目知识：`.team/knowledge/INDEX.md`
