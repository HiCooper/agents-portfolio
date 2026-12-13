# Backend handoff — 20261212-v0-cli

## 结论

done（复审整改 + 窗口重复计数修复完成）

`cs` CLI v0 已实现：Rust 单 binary + SQLite，覆盖 spec 第 6 节全部命令、report 严格校验与单事务、planner 批次规则、doctor 不变量、demo 数据、export、测试与 README。未 commit、未安装到 `~/.local/bin`、未改 `.team` 契约文件。

## 复审整改（第二轮）

1. `decisions.batch_id` 回写：`today/next` 规划新 batch 或复用同窗口 planned batch 后，把新批的 open/deferred 卡 `batch_id` 写成 `batches.id`；复用收缩时，按旧 `decision_ids_json` 对比，把不再属于该批且 `batch_id` 指向它的 open/deferred 卡置 NULL。`today/next --json` 每张卡 `batch_id` 等于 `next_batch.id`。
2. `cs report` 新增校验：`summary` 非空；`recommendation.rationale` 非空；`confidence` 必须为 0–100；`default_action.execute_at` 非空且合法 ISO 8601。校验全部在事务前完成，失败整次不落库。`doctor` 对 open/deferred 决策补同样三项（rationale/confidence/execute_at）检查。
3. demo deadline 改为相对当前时间：P1 为 `now+2h` 与 `now+5h`，D-DEMO-003 的 `execute_at` 为 `now+6h`；新鲜 demo 首次 `doctor` 不再出现 overdue。
4. `audit --close` 的 `is_demo`：仅当库中没有任何真实项目且存在 demo 项目时写 1，否则写 0；`demo reset` 能清掉纯 demo 环境产生的 audit，有真实项目时保留。
5. 文档：README 中 `cs report` 统一为「0–3 张（0 张状态-only）」；说明 `project add --file` 可提供 `phase`/`autonomy`，并接受 DB 列名 `autonomy_level` 别名（已实现）。

## 窗口重复计数修复（第三轮）

- `sync_batches_for_decision` 改为优先读取该 decision 的 `decisions.batch_id`，只结算这一条 planned/active batch；仅当 `batch_id` 为空（旧数据）才回退扫描，且回退结果 `windows_used` 增量封顶为 1。
- `next` 规划/复用批次后，把这些 decision id 从其它 `planned` batch 的 `decision_ids_json` 中移除；变空的旧批标为 `skipped`、清空 `decision_ids_json`/`project_ids_json`，非空的只收缩 id 列表。
- 新增两个集成测试：① 同一 decision 同时在两个 planned batch 时 decide，`windows_used=1`；② 重规划后旧 planned 批被 skipped 且不再包含该 decision，卡片 `batch_id` 指向当前批。
- README 批次规划段落补充 batch_id 与 stale planned 清理语义。

## 产出

- `Cargo.toml` / `Cargo.lock`：package `portfolio`，`[[bin]] name = "cs"`；clap(derive)、rusqlite(bundled)、serde、serde_json、chrono、anyhow；dev tempfile。
- `migrations/001_init.sql`：spec 第 5 节完整 DDL、索引、meta 默认 config、`schema_version=1`；`include_str!` 嵌入；WAL + `foreign_keys=ON`。
- `src/main.rs`、`src/cli.rs`、`src/db.rs`、`src/models.rs`、`src/planner.rs`、`src/render.rs`
- `src/commands/`：`init/project/report/decisions/today/next/decide/defer/focus/audit/doctor/export/demo`
- `tests/cli.rs`：23 个集成测试
- `README.md`、`.gitignore`
- `snapshots/demo.json`（干净 demo 导出，deadline 相对生成时间）、`snapshots/report-example.json`

## 证据

```text
$ cargo build --release
Finished `release` profile [optimized] target(s)

$ cargo test
22 passed (unit: planner / validation / ID / attention)
23 passed (integration: spec 第 12 节 12 项全覆盖 + batch_id 回写/清理、
           report 新校验与事务、demo 相对 deadline、demo audit 归属、stdin、
           dry-run、PORTFOLIO_DB、project --file 别名、
           跨窗口重规划 windows_used=1 与 stale planned 清理)
0 failed

$ cargo clippy --all-targets
(no warnings)
```

临时 DB 冒烟（release binary，`/tmp/cs-rev.db`）：

```text
cs init --demo                                  -> 3 demo projects
cs doctor                                       -> exit 0，警告仅 audit window + demo data，无 overdue
cs today --json                                 -> B-20261212-01；D-DEMO-002/003 的 batch_id 均等于该 id
cs audit --close --json                         -> audit.is_demo=true
cs demo reset --json                            -> deleted {projects:3,batches:1,audits:1}；audits=0
```

跨窗口重复计数复现（集成测试覆盖）：

```text
插入 B-STALE(planned) 与当前 B-... 同时包含 D-WIN
cs decide D-WIN a --json        -> attention.windows_used = 1（修复前为 2）
cs next --json                  -> B-OLD status=skipped, decision_ids=[];
                                   D-MOVE.batch_id == 当前 next_batch.id
```

`doctor` 违规检测已测：demo 通过；构造 >1 个 L1、R3 `requires_human=false`、open 卡缺 execute_at / confidence 200 / rationale 空、4 张/批 + 多项目批，均报错且退出码 2。

## 契约变更

无。实现与 `contracts/portfolio-spec.md` 一致；新增校验与 batch_id 回写均为契约内细化。

## 未决与风险

- 同一张卡若先后进入多个窗口的 planned batch，`batch_id` 指向最新一次规划；旧的 planned batch 仍保留该 id 在 `decision_ids_json` 中（历史规划记录）。
- 无任何项目时 `audit --close` 的 `is_demo=0`（需求只定义「只有 demo」与「有真实项目」两种情况）。
- 时间固定 `+08:00`（config timezone Asia/Shanghai，无 DST），未引入 chrono-tz。
- 仓库当前未 commit；`Cargo.lock`、`migrations/`、`snapshots/` 已生成，交由协调者提交。

## 知识候选

已追加到 `/Users/xuean/Projects/agents-guild/memory/backend/inbox.md`（3 条：SQLite JSON 文本 LIKE 陷阱、clap global 参数位置、rusqlite execute_batch 执行 PRAGMA）。
