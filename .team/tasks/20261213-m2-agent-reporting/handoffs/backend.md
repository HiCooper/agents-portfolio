# 交付单 — backend · M2 agent 驱动上报

## 结论

done

## 产出

### 命令与文件

- `src/cli.rs`：新增 `cs checkpoint` 与 `cs agent start|finish|list` 子命令定义。
- `src/commands/checkpoint.rs`（新）：
  - `cs checkpoint --project <id> --status <running|waiting|blocked|done> --summary <text> [--current-work] [--next-human-action] [--agent role=status[:task]]... [--clear-agents] [--json]`
  - 只写 `state_json` 的 `status/summary/current_work/next_human_action/agents/reported_at`，保留 `risks` 等字段；不创建 decision、不写 attention。
  - `--agent` 最多 20（重复 role 后者覆盖，task 保留冒号后全部内容）；`--clear-agents` 与 `--agent` 手动互斥（exit 1）；缺省 agents 保留。
  - 非法 status/role/格式、>20、项目不存在 → exit 1，事务前校验，不写库。
- `src/commands/agent.rs`（新）：
  - `start` upsert `{role,status:"running",task}`，最多 20；`finish` 移除，不存在时幂等 `noop:true`；`list` 输出 `state.agents`。
  - 只改 `state.agents` 与 `updated_at`，**不改 `reported_at`**。
- `src/commands/doctor.rs`：新增 4 项检查
  - `state.status=done` 且 running agent → warning
  - `reported_at` 超过 24h → warning
  - agents >20 → error
  - 同一 role 重复 → error
- `tests/cli.rs`：新增 9 个集成测试（checkpoint 状态/agents/clear/重复 role/任务含冒号/非法/>20；agent start/finish/list/幂等/20 上限/reported_at 不变；doctor 四类问题）。
- `README.md`：命令表、M2 章节、agents 更新语义、测试清单同步。
- agents-guild：`skills/team-mode/SKILL.md` 第 8 节改为 checkpoint（状态/agents）+ report（决策卡）+ agent 生命周期，明确人不需要执行任何命令；`skills/team-mode/references/portfolio-report.md` 增加 checkpoint/agent 说明；`skills/portfolio/references/onboarding.md` 项目 CLAUDE.md 模板与确认摘要同步。

### 契约变更

无。实现与 `contracts/m2-spec.md` 一致；未新增 schema，agents 存 `state_json`。

## 证据

```text
$ cargo test
test result: ok. 30 passed; 0 failed  (unit)
test result: ok. 61 passed; 0 failed  (integration)
# 基线 82 + 新增 9 = 91

$ cargo build --release
Finished `release` profile [optimized]

$ cargo clippy --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo]
```

临时 DB 手动冒烟（`target/release/cs`，未触碰默认 DB）：

```text
cs checkpoint --project p1 --status running --summary 实现上报 \
  --current-work checkpoint --next-human-action review \
  --agent backend=running:迁移:回滚 --agent qa=idle --json
=> ok:true；state.status=running；agents[0].task="迁移:回滚"；reported_at 带 +08:00
=> decisions / attention_days 计数均为 0（测试断言）

cs agent start --project p1 --role architect --task 评审 --json
=> 追加 architect=running
cs agent finish --project p1 --role architect --json（连续两次）
=> noop:true / noop:true（幂等）
cs agent list --project p1 --json
=> 输出当前 agents

cs today --json --peek
=> agents_running=1, agents 总数=2, reported_at 保持不变

cs checkpoint --project p1 --status done --summary 完成 --agent qa=running
PORTFOLIO_NOW=2026-12-14T12:00:00+08:00 cs doctor --json
=> warning: project p1: done but 1 agent(s) still running
=> warning: project p1: last report older than 24h

cs checkpoint --project p1 --status done --summary 完成 --clear-agents --json
=> state.agents=[]

cs checkpoint --project p1 --status busy --summary x   => exit 1
cs agent start --project p1 --role ""                  => exit 1
```

`agents/scripts/status.sh` 正常：软链与知识库条目数正常。

## 未决与风险

- `--agent` 的 20 上限按**原始 flag 数量**校验（重复 role 也计数）；与「重复 role 后者覆盖」叠加时，21 个重复 flag 会拒绝。契约未细化，已按最严格解释实现。
- `--current-work` / `--next-human-action` 缺省写 `null`，与 `cs report` 一致；不是保留旧值（契约仅明确 agents 缺省保留）。
- doctor 的 `reported_at` 若为非法 ISO 会被忽略（不新增契约外错误）。
- 未做 SubagentStop/hook、SSE、自动决策；未 commit，未动默认 DB。

## 知识候选

已写入 `/Users/xuean/Projects/agents-guild/memory/backend/inbox.md`。
