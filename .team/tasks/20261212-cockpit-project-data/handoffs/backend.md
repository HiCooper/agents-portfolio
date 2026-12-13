# Handoff — 20261212-cockpit-project-data（backend）

## 结论

done

按冻结契约 `contracts/data-spec.md` 完成 agents 上报与 `today` 项目详情字段，无 schema 变更。

## 产出

- `/Users/xuean/Projects/portfolio/src/models.rs`
  - 新增 `Agent { role, status, task: Option<String> }`、`AGENT_STATUSES = running|idle|blocked`、`MAX_AGENTS = 20`。
  - `ReportPayload.agents: Option<Vec<Agent>>`（`#[serde(default)]`）：缺省 = `None` 保留旧值，`[]` = `Some(vec![])` 清空。
  - 新增 `validate_agents`：≤20 条、`role` 非空、`status` 白名单。
- `/Users/xuean/Projects/portfolio/src/commands/report.rs`
  - report 在事务/写入前校验 agents；`apply_project_state` 仅在 `agents` 字段存在时写入 `state.agents`。
- `/Users/xuean/Projects/portfolio/src/commands/today.rs`
  - 每个 project 新增 `goal`、`current_work`、`agents`、`agents_running`、`reported_at`；缺失兜底为 `null` / `[]` / `0` / `null`。
- `/Users/xuean/Projects/portfolio/src/render.rs`
  - `today` 人类输出补 `goal:`、`work:`、`agents: N running / M total`（无 agents 显示 `agents: -`）。
- `/Users/xuean/Projects/portfolio/tests/cli.rs`
  - 新增 5 个集成测试；`src/models.rs` 新增 1 个单元测试。
- `/Users/xuean/Projects/portfolio/README.md`
  - `cs report` 示例/校验说明、`cs today` 字段表与 agents 更新语义。
- `/Users/xuean/Projects/agents-guild/skills/team-mode/references/portfolio-report.md`
  - 模板与字段约束补 `agents`；明确开始/阻塞列子 agent，完成或没有子 agent 发 `"agents": []`。

## 证据

```
$ cargo test
running 25 tests (unit)      -> 25 passed
running 46 tests (cli.rs)    -> 46 passed
```

共 71 tests（原 65 + 新增 6），全绿；`cargo fmt --check` 通过；`cargo clippy --all-targets` 无输出。

临时 DB 冒烟（`mktemp -d` + `--db`，未触碰默认 DB）：

```
$ cs report --project p1 --file r.json --json
{"accepted":[],"ok":true,"updated":[],"warnings":[]}

$ cs today --peek --json | jq '.projects[0]'
{
  "goal": "把 p95 延迟压到 80ms 以内",
  "current_work": "压测两种缓存方案",
  "agents": [
    {"role":"architect","status":"running","task":"评审缓存方案"},
    {"role":"frontend","status":"idle","task":null},
    {"role":"qa","status":"blocked","task":"等环境"}
  ],
  "agents_running": 1,
  "reported_at": "2026-12-12T22:32:43+08:00",
  ...
}

$ cs today --peek（人类输出节选）
  p1         P1           [new L0 active] 压测进行中
  goal: 把 p95 延迟压到 80ms 以内
  work: 压测两种缓存方案
  agents: 1 running / 3 total
```

拒绝路径：

```
$ cs report ...（status=busy）-> exit 1
{"error":"agents[0]: status must be one of [\"running\", \"idle\", \"blocked\"], got \"busy\"","ok":false}

$ cs report ...（role="  "）-> exit 1
{"error":"agents[0]: role must not be empty","ok":false}
```

测试覆盖：agents → today 暴露；非法 status/空 role/超过 20 条拒绝且不落库；缺省保留；`[]` 清空且 `agents_running=0`；无上报时默认 `null/[]/0/null`；人类输出。

## 契约变更

无。实现与 `contracts/data-spec.md` 一致；未改 `.team` 契约/task/plan。

## 未决与风险

- `agents: null` 按「缺省」处理（保留旧值），契约只定义了缺省与 `[]`，未定义 `null`；如需 `null` 清空需另行确认。
- `agents_running` 在读取时现算，不做持久化；state_json 若被外部写成非数组，`agents` 兜底为 `[]`。
- 页面 `assets/index.html` 未改动（按任务边界留给前端任务）。

## 知识候选

已追加 2 条到 `/Users/xuean/Projects/agents-guild/memory/backend/inbox.md`。
