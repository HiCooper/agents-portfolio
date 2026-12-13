# Project Detail Data Spec（冻结）

## 1. `cs report` agents

```json
{
  "project_id": "proj-x",
  "status": "running",
  "summary": "...",
  "current_work": "...",
  "next_human_action": "...",
  "agents": [
    {"role": "architect", "status": "running", "task": "冻结接口契约"},
    {"role": "frontend", "status": "idle", "task": null}
  ],
  "risks": [],
  "decisions": []
}
```

规则：

- `agents` 可选；最多 20 条。
- `role` 非空；`status` ∈ `running|idle|blocked`；`task` 可空。
- 字段存在 → 整体替换 `state.agents`；缺省 → 保留；`[]` → 清空。
- 任务完成 checkpoint 发 `agents: []`，避免残留“运行中”。
- 不自动探测会话/进程；这是项目协调者的上报。

## 2. `cs today --json` project 字段

每个 project 增加：

```json
{
  "goal": "把 p95 延迟压到 80ms 以内",
  "current_work": "压测两种缓存方案",
  "agents": [
    {"role": "architect", "status": "running", "task": "评审缓存方案"}
  ],
  "agents_running": 1,
  "reported_at": "2026-12-12T22:00:00+08:00"
}
```

- `goal` 来自 `projects.goal`。
- `current_work` / `agents` / `reported_at` 来自 `state_json`；缺失时 `current_work=null`、`agents=[]`、`reported_at=null`。
- `agents_running` = agents 中 status=running 的数量。
- 保持现有字段不变；不破坏 `/portfolio` skill 的字段依赖。

## 3. 人类输出

`cs today` 的人读输出在每个项目行后补：

```
  goal: ...
  work: ...
  agents: 2 running / 3 total
```

保持简洁；没有 agents 时不显示或显示 `agents: -`。

## 4. team-mode 模板

`references/portfolio-report.md` 增加 agents 示例：

- 任务开始/阻塞：列出当前运行的子 agent（role/status/task）。
- 任务完成：`"agents": []`。
- 没有子 agent：`"agents": []`。

## 5. 测试

1. report 带 agents → today 暴露 goal/current_work/agents/agents_running/reported_at。
2. 非法 status / 空 role → 拒绝。
3. 缺省 agents → 保留旧值。
4. `agents: []` → 清空，agents_running=0。
5. 原有 65 tests 全绿。

## 6. 非目标

- 不做 schema 变更
- 不自动探测运行中的 Claude/子 agent
- 不改页面视觉（下一任务）
