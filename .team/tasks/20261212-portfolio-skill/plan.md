# Plan 20261212-portfolio-skill

| 步骤 | 角色 | 依赖 | 状态 | 产出 |
|---|---|---|---|---|
| 1 | coordinator | - | done | task.md、contracts/skill-spec.md |
| 2 | backend | 1 | done | SKILL.md（122 行）+ 2 references + README 列表 |
| 3 | coordinator | 2 | done | frontmatter/内容验收、软链安装、demo 卡片渲染、复盘 |

## 验收记录

- 2026-12-12：frontmatter 合法（name=portfolio、version=1.0.0、bins=["cs"]）；SKILL.md 122 行；references 与真实 `cs today/next --json` 字段对齐；demo DB 渲染出 demo-c 的 R3 卡片；软链已安装到 `~/.claude/skills/portfolio` 与 `~/.agents/skills/portfolio`；install/uninstall/status 已包含 portfolio。
- 当前会话在 skill 安装前启动，Skill 工具未发现 portfolio；需新开会话使用 `/portfolio`。

## 决策记录

- 2026-12-12：skill 只做交互层；状态、校验、批次、审计全部由 `cs` 负责。
- 2026-12-12：一次调用只处理一个决策窗（一批）；不在一轮里连开多个窗口。
- 2026-12-12：5 是上限，不是 KPI；没有卡就说 quiet，不发明。
- 2026-12-12：R3 永远要求用户明确拍板；v0 不自动执行默认动作。
