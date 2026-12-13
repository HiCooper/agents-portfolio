# M2 Spec — agent 驱动上报（冻结）

## 1. `cs checkpoint`

```bash
cs checkpoint --project <id> \
  --status running|waiting|blocked|done \
  --summary "<非空>" \
  [--current-work "<text>"] \
  [--next-human-action "<text>"] \
  [--agent role=status[:task]]... \
  [--clear-agents] \
  [--json]
```

规则：

- 只更新项目状态/agents；不创建/更新 decision；不加 `attention`。
- `--status` 四选一；`--summary` 非空。
- `--agent` 可重复，最多 20：
  - 格式 `role=status[:task]`；role 非空；status ∈ running|idle|blocked；task 可空（含冒号时保留剩余部分）。
  - 同一 role 重复：后者覆盖前者。
- `--clear-agents` 与 `--agent` 互斥；clear 写 `[]`。
- 未提供 agents 且未 clear：保留旧 agents。
- 更新 `state.status`、`summary`、`current_work`、`next_human_action`、`agents`、`reported_at`；保留 risks 等其它字段。
- `--json` 返回更新后的 project（或 `{ok, project}`）。
- 失败：项目不存在、非法 status/role/格式、>20 → exit 1，不写库。

## 2. `cs agent`

```bash
cs agent start --project <id> --role <role> [--task <text>] [--json]
cs agent finish --project <id> --role <role> [--json]
cs agent list --project <id> [--json]
```

- start：upsert 该 role 为 `{role,status:"running",task}`；最多 20；role 非空。
- finish：移除该 role；不存在时幂等 `noop`。
- list：输出 `state.agents`。
- 不改 `reported_at`（agent 活动不是项目状态报告）；只改 `state.agents` 和 `updated_at`。
- 失败：项目不存在、非法 role、超过 20 → exit 1。

## 3. today / cockpit

- `today --json` 已有 `agents/agents_running`；无需前端改动。
- 页面 30s 轮询；不新增 SSE。
- 页面继续显示“运行 N / 总 M”，详情显示 role/status/task。

## 4. doctor

新增：

- 项目 `state.status == done` 且 `agents` 有 status=running → warning `project X: done but N agent(s) still running`。
- `reported_at` 存在且超过 24h → warning `project X: last report older than 24h`。
- `agents` 长度 >20 → error（数据损坏）。
- 同一 role 重复出现在 agents 中 → error。

## 5. team-mode / onboarding 文档

- `skills/team-mode/SKILL.md` 第 8 节：
  - 任务开始/完成：`cs checkpoint`
  - 阻塞/需要决策：`cs report`（决策卡）；可同时 checkpoint 状态
  - 派发子 agent 前 `cs agent start`；完成后 `cs agent finish`
  - 任务 done：`cs checkpoint --status done --clear-agents`
  - 人不需要执行任何命令
- `references/portfolio-report.md` 增加 checkpoint/agent 命令说明。
- `skills/portfolio/references/onboarding.md` 项目 CLAUDE.md 模板同步：status/agents 用 checkpoint，decision 用 report。

## 6. 测试

1. checkpoint 写 status/summary/current_work/next_human_action/agents；无 decision；today 反映。
2. agents 解析：多 role、task 含冒号、重复 role 后者覆盖、>20、非法 status/role、clear/互斥。
3. agent start/finish/list：upsert、idempotent finish、list、非法。
4. doctor：done+running、>24h、>20、重复 role。
5. 82 tests 全绿 + 新测试；build/clippy。

## 7. 非目标

- 不新增 schema
- 不做 SSE/WebSocket/系统 hook
- 不自动决策/执行默认动作
