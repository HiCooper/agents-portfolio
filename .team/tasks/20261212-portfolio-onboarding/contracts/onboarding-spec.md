# Onboarding Spec — `/portfolio new`（冻结）

## 1. 触发

`/portfolio new`、`/portfolio onboard`，或用户说「新起一个项目 / 把项目注册到 portfolio」。

## 2. 前置检查（只读）

1. `cs project list --json`
2. `cs doctor --json`
3. 计算：
   - `active_real`：`is_demo=0 AND status=active`
   - `active_real_l1`：`is_demo=0 AND status=active AND autonomy=L1`
   - demo 是否存在
4. 报告：
   - `3 个 active` 已满 → 新项目默认 `queued`，或问用户是否 `pause` 一个现有项目；
   - 已有 active L1 → 新项目默认 L2，或 queued/pause 现有 L1；
   - 有 demo → 建议 `cs demo reset`，但不自动执行。

## 3. 问 5 类问题

用 1–2 轮对话；能用 AskUserQuestion 的用工具，自由文本用普通提问。

1. **项目名 + 目标 + 成功标准**（自由文本）
2. **不在范围**（自由文本，可空）
3. **目录**：默认 `~/Projects/<slug>`；新建还是已有？只本地。
4. **R2 / 外部服务**：是否允许 push/外发/共享配置/外部 API？默认 **不允许**。
5. **预算**：人类分钟/周（默认 120）、目标日期/周期（默认 14 天）。
6. **autonomy**：默认 L1；若已有 active L1，默认 L2 或 queued（见第 2 节）。

## 4. 起草

### project.json

```json
{
  "status": "active",
  "phase": "new",
  "autonomy": "L1",
  "non_goals": ["..."],
  "risk_caps": {
    "R0": "allowed",
    "R1": "allowed",
    "R2": "human_only",
    "R3": "human_only"
  },
  "envelope": {
    "allowed_paths": ["~/Projects/<slug>"],
    "allowed_services": [],
    "forbidden_actions": ["deploy", "migrate", "delete", "git push --force"],
    "budget": {
      "human_minutes_per_week": 120,
      "wall_clock_days": 14,
      "money_cny": 0
    },
    "quality_gates": ["tests pass", "evidence in handoff"],
    "escalation_triggers": [
      "scope change", "dependency change", "verification failure", "deadline slip"
    ]
  },
  "state": {
    "summary": "项目初始化：目标与验收已定义",
    "current_work": "等待 /team-mode 拆解第一条任务",
    "next_human_action": null,
    "risks": []
  }
}
```

- 若 `status=queued`，同样写文件；不占 active 名额。
- R2 允许时，`risk_caps.R2` 改为 `envelope_only`，并把具体服务写进 `allowed_services`；仍不允许 R3。

### 项目 CLAUDE.md

```markdown
# <项目名> (<id>)

## Portfolio
- 默认 DB：`~/Projects/portfolio/data/portfolio.db`（或 `PORTFOLIO_DB`）
- 检查点上报：`cs report --project <id> --file .team/portfolio-report.json`
- 取人工结果：`cs decisions --project <id> --status decided --json`
- R3 永远人工；v0 不自动执行默认动作
- 当前 autonomy：L1（<日期>）

## Envelope
- 允许路径：...
- 禁止：deploy / migrate / delete / force push
- 预算：120 人类分钟/周；14 天
- 升级触发：范围变化 / 依赖变化 / 验证失败 / 延期

## Work
- 用 `/team-mode` 做任务拆解、分派、验收、复盘
- 项目知识放 `.team/knowledge/`
- 任务开始/阻塞/需要决策/完成时调用 `cs report`
```

### .team/knowledge/INDEX.md

最小骨架：项目目标、术语、当前架构、已知边界、历史决策。

## 5. 确认摘要（写入前）

≤10 行：

```
新建项目 proj-x
目标: ...
状态: active / queued · autonomy L1
目录: ~/Projects/proj-x（本地 git init）
允许: 仓库内 R0/R1
禁止: R2/R3、deploy/migrate/delete/force push
预算: 120 人类分钟/周 · 14 天
上报: cs report · 取结果: cs decisions
确认后创建文件并注册。
```

用 AskUserQuestion 或明确文本确认；未确认前不写文件。

## 6. 执行（确认后）

1. 目录：
   - 不存在 → `mkdir -p`；空目录 → `git init -b main`（仅本地）。
   - 已存在且非空 → 先列出内容，问是否继续；不覆盖已有文件。
2. 写 `project.json`、`CLAUDE.md`、`.team/knowledge/INDEX.md`。
3. 注册：
   ```bash
   cs project add --id <id> --name <name> --goal <goal> \
     --phase new --autonomy <L> --file project.json
   ```
   - 失败（名额/L1/参数）→ 原样报告，建议 queued / pause / 改 autonomy；不强行改数据。
4. `cs doctor --json`；报告 errors/warnings。
5. 输出：project ID、autonomy、目录、下一步：
   ```bash
   cd <dir>
   /team-mode <第一条任务>
   ```

## 7. 安全

- 不建远程仓库、不 push、不加凭据、不 commit。
- 不自动 pause 现有项目；需用户明确确认后再 `cs project pause <id>`。
- 不覆盖已有文件；不删除目录。
- 不创建业务代码/任务卡；只创建项目容器。
- demo 不自动 reset；建议用户执行。

## 8. 走查

用临时 DB + 临时目录：

```bash
PORTFOLIO_DB=/tmp/onboard-test.db cs init
# 按 SKILL 流程创建 /tmp/onboard-proj
cs --db /tmp/onboard-test.db project list --json
cs --db /tmp/onboard-test.db doctor --json
```

确认：3 active 时新项目 queued / 提示 pause；已有 L1 时新项目 L2；文件模板正确；doctor 通过。
