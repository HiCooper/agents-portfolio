# Run 20261212-portfolio-skill

- 结果：done（skill 内容 + 安装 + demo 渲染验证）
- 角色与轮次：backend 1 轮；coordinator 1 次验收 + 手动渲染
- 验收一次通过：是

## 证据

- `/Users/xuean/Projects/agents-guild/skills/portfolio/SKILL.md` 122 行
- `references/card-format.md` 78 行、`daily-rhythm.md` 102 行
- frontmatter：`name=portfolio`、`version=1.0.0`、`metadata.requires.bins=["cs"]`
- `agents-guild/README.md` Skills 列表加入 `portfolio`
- 软链：`~/.claude/skills/portfolio`、`~/.agents/skills/portfolio`
- `scripts/install.sh` / `uninstall.sh` / `status.sh` 已包含 portfolio
- demo DB 手动渲染：
  - 组合：demo-a L3 / demo-b L2 / demo-c L1
  - attention：0/4 windows、0 cards、ok
  - 下一批：B-20261212-01，window="next"，project=demo-c
  - 第一张卡：D-DEMO-002，P1/R3，推荐 approve 80%，requires_human=true，2 条证据，3 个选项
- 当前会话在安装前启动，Skill 工具返回 `Unknown skill: portfolio`；新会话才能发现。
- 随后会话热加载 skill，真实 `/portfolio next` 走查：
  - 组合 3 项目、attention 0/4；
  - `D-DEMO-002` 选 approve；`D-DEMO-003` 选 backoff；
  - 同一批不重复读 `today/next`，attention 1/4 窗、2 卡；
  - `audit --close` 写入 `A-20261212-01`，is_demo=true；open 1（demo-b D-DEMO-001）。

## 关键决策

- skill 只做 facade：状态、校验、批次、审计全部通过 `cs`；不直接改 SQLite。
- 预算门禁放在 skill：`windows_used >= decision_windows` 或 `budget_status tight/over` 不展示新决策窗；因为 `cs today/next` 有写副作用且不检查预算。
- R3 永远要求用户明确拍板；v0 不自动执行默认动作。
- 一次调用只处理一个决策窗/一批；5 是上限，不是 KPI。
- 安装脚本纳入 portfolio，避免后续重装丢失。

## 知识处理

- backend inbox 2 条 → 晋升 R-013（facade 不能假设只读命令无副作用）、R-014（幂等写操作先读状态）、C-005（重复 audit close）；inbox 清空
- 项目知识记录 skill 安装路径、新会话生效、`today/next` 写副作用

## 下次改进

- 新装 skill 后，验收要在**新会话**里直接调用 `/portfolio`，而不是只做静态检查。
- facade 的验收要覆盖：预算超限、quiet、R3、重复 close、`cs` 缺失五个分支。
- 真实 `/portfolio next` 走查发现：`decide` 后回读 `cs today` 可能为同一批剩余卡新建 planned batch；skill 已改为同一批只读一次 `next_batch`，用 decide/defer 的 attention 确认。
- active batch 未处理完就结束会话时的 resume 仍需 CLI 改进（后续任务）。
