# Handoff — backend — 20261212-project-lifecycle

## 结论

done

## 产出

- `src/cli.rs`：新增 `project update / pause / resume` 子命令（update 支持 `--name/--goal/--phase/--autonomy/--status/--file`）。
- `src/commands/mod.rs`：路由新命令。
- `src/commands/project.rs`
  - `update`：id 不可改；file 合并 `name/goal/phase/autonomy|autonomy_level/status/non_goals/risk_caps/envelope/attention/state/metrics/memory`；flag 覆盖 file；无变更报错 `no changes`；enum 校验；单事务更新 `updated_at` 并写 `project.update` event（payload `changed`）。
  - `pause` / `resume`：幂等；resume 执行 active-only WIP 与 L1 检查；写 `project.pause` / `project.resume` event（仅在状态变化时）。
  - `add`：status=active 时执行同样的 active-only WIP / L1 检查。
  - WIP 计数：`is_demo=0 AND status='active'`；L1 计数：追加 `autonomy_level='L1'` 且排除自身；demo 不占名额。
- `src/commands/next.rs`：planner 候选改为 `JOIN projects ... p.status='active'`；paused/queued/archived 的 open/deferred 决策保留但不入批。
- `src/commands/doctor.rs`：`max_active_projects` 改为 active real；L1 上限改为 active real L1；新增 inactive（paused/queued/archived）仍有 `open` decisions 的 warning（不阻断）。
- `tests/cli.rs`：新增 10 个集成测试覆盖契约第 6 节；`src/commands/project.rs` 新增 2 个单元测试覆盖 WIP/L1 计数。
- `README.md`：更新 project 命令表，新增「项目生命周期与 WIP」章节，批次规划注明 active-only。

## 证据

```text
$ cargo test
test result: ok. 24 passed; 0 failed   （单元）
test result: ok. 33 passed; 0 failed   （集成）
```

- 原有 45 tests 全绿；现共 57 tests（24 单元 + 33 集成）。
- 唯一改动的既有测试：`doctor_passes_demo_and_detects_violations` 的 fixture 由「1 个 real L1 + demo L1」改为「2 个 real L1」。原因：契约要求 demo L1 不再计入上限，原 fixture 在新语义下只剩 1 个 active real L1，不再构成违规；断言（doctor 检出 >1 L1）保持不变。

```text
$ cargo clippy --all-targets
Finished `dev` profile ...（无 warning）

$ cargo build --release
Finished `release` profile [optimized]
```

临时 DB 冒烟（未触碰默认 DB）：

```text
$ cs --db <tmp>/t.db project add --id p4 ...     # 已有 3 个 active real
{"error":"cannot activate project: 3 active real project(s), max_active_projects is 3; pause or archive one first","ok":false}
$ cs ... project add --id q1 --file '{"status":"queued"}'
ok:true（不占 active 名额）
$ cs ... project update p1 --name Renamed --phase mature --autonomy L2
project.name=Renamed / phase=mature / autonomy=L2
$ cs ... project pause p1   → changed:true
$ cs ... project pause p1   → changed:false（幂等）
```

集成测试实际覆盖：update 字段/file 合并/flags 覆盖/无变更/id 不可改/不存在/非法 enum；pause/resume 幂等与 3 active 拒绝；第 4 个 active 拒绝、queued 允许、promote 拒绝；第二个 active real L1 拒绝、L2 允许、pause L1 后添加成功、L2→L1 拒绝；paused/queued 决策不进 next、resume 恢复；doctor active 4 报错、3 active + queued 通过、两个 active L1 报错、paused L1 通过、demo 不占名额、三种 inactive 状态 open decision warning。

## 契约变更

无。实现与 `contracts/lifecycle-spec.md` 一致。

## 未决与风险

- `update --status active` 对已 active 项目不重复做 WIP 计数（契约只要求「变成 active」时检查）；但 active 项目 `--autonomy L1` 会做 L1 检查，避免绕过上限。
- `--file` 对未知字段与 `id` 报错（比 `add` 的宽松行为更严格），用于防拼写错误；如需与 `add` 完全一致可放宽。
- doctor 的 inactive warning 只统计 `status='open'`，不含 `deferred`（按契约字面「open decisions」）。
- `cs today` 的项目清单仍展示 paused/queued（仅隐藏 archived），契约未要求改；批次已 active-only。
- 无 schema/migration 变更。

## 知识候选

- 已追加 2 条到 `agents-guild/memory/backend/inbox.md`。
