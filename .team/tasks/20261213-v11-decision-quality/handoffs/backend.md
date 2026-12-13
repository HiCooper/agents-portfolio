# Backend handoff — V1.1 决策质量基线

- 结论：**done**
- 范围：仅 `src/**`、`migrations/**`、`tests/**`、`README.md`、`ROADMAP.md`；未改 `assets/index.html`，未 commit/push/安装。

## 产出

### 数据库迁移

- `migrations/002_decision_quality.sql`：`decisions.class TEXT NOT NULL DEFAULT 'general'`、`decisions.outcome_json TEXT`、`meta.schema_version = '2'`。
- `src/db.rs`：
  - `init`：执行 001 后应用待迁移脚本。
  - `open`：检测 `meta` 后应用待迁移脚本，旧库执行任意 `cs` 命令即 1→2。
  - 002 在事务中执行，由 `schema_version` 守护，只应用一次；失败回滚。
- `migrations/001_init.sql`：新库 config 增加 `due_lead_hours: 4`（旧库读不到时同样回落 4）。

### 决策 class

- `src/models.rs`：`DecisionInput.class` 可选，`#[serde(default)]` 缺省 `general`；合法值常量 9 类；`validate_decision` 非法即拒绝；`decision_from_row` 输出 `class` 与 `outcome`。
- `src/commands/report.rs`：insert/update 写入 `class`；校验失败整单回滚。
- `src/commands/decisions.rs`：列表输出 `class` / `outcome`；`today`/`next`/`export` 通过 `decision_from_row` / `SELECT *` 自动带出。
- demo seed：D-DEMO-001 `architecture`、D-DEMO-002 `production`、D-DEMO-003 `local_code`（补充要求），demo reset 后可重建。

### `cs outcome`

- `src/cli.rs` + `src/commands/outcome.rs` + `src/commands/mod.rs`。
- 只允许 `status='decided'`；`--evidence` trim 非空；`--correct` 缺省 `unknown`，只接受 yes/no/unknown。
- 单事务：读卡 → 校验 → 覆盖 `outcome_json` → 更新 `updated_at` → 写 `event type=outcome`。
- `auto_applied` 固定 `false`；`human_override` 由 decided/recommendation 的 option_id 比较，任一侧缺失为 null。
- 重复记录覆盖最新结果（success→reverted 已测）。

### `cs calibration`

- `src/commands/calibration.rs` + `src/render.rs`。
- 只读统计 `status='decided'`（`--project` 过滤），历史累计。
- 输出 `overall`、`classes`（class 字典序）、`confidence_buckets`（固定 `0-59/60-79/80-100/unknown`）。
- `accuracy = correct/(correct+incorrect)`，分母 0 为 `null`；`override_rate` 同理；保留 3 位小数。
- `GET /api/calibration[?project=]`（`src/commands/serve.rs`）：只读、无 CSRF；非法项目 400。

### due / notify 决策驱动

- `src/commands/due.rs`：只统计 active 项目 open 决策；`lead_hours` 读 config（缺省 4，clamp 0..=72）；输出 `due_decisions/overdue/p0/*_ids/oldest_open_age_hours/notify_kind`。
- `should_notify = audit_due || p0>0 || due_decisions>0`；不再依赖固定窗口；窗口字段仅兼容。
- `notify_key`：`date:kind:hash`，hash 为 FNV-1a，输入排序后的 due/P0 ID + audit flag + kind；同集合稳定、变化即变。
- `src/commands/notify.rs`：文案按 `notify_kind` 生成，逾期/临期输出「组合有 N 个逾期、M 个 X 小时内到期决策」；不再出现「未到决策窗口」。

### doctor / 文档

- `src/commands/doctor.rs`：schema 期望 2；删除 `windows_used > decision_windows` warning；未新增每日配额判断。
- `README.md`：新增决策质量章节、命令表、due/notify 语义、测试说明。
- `ROADMAP.md`：M1 标记完成并记录实现。

## 证据

### 测试

```text
$ cargo test
running 30 tests  (src/main.rs)      -> 30 passed
running 69 tests  (tests/cli.rs)     -> 69 passed
合计 99 tests，0 failed
```

新增覆盖（集成）：migration 001→002 自动升级与幂等、class 缺省/非法回滚、outcome open 卡拒绝/覆盖更新/override/event、calibration overall/classes/buckets + accuracy=null、due 窗口外临期/逾期/P0/稳定 key、notify 文案与 quiet、doctor 窗口超额不 warning、demo class、`/api/calibration` 只读与过滤。

### 手工冒烟（临时 DB，PORTFOLIO_NOW 固定 2026-12-13T08:00+08:00）

```text
report: ok accepted=["D-SMOKE"]
today --peek: class="local_code"
due --json: window_kind=before, lead_hours=4, due_decisions=1, overdue=0, p0=0,
            should_notify=true, notify_kind=due,
            reason="有 1 个 4 小时内到期决策",
            notify_key="2026-12-13:due:3d496177"
notify --dry-run: body="组合有 1 个 4 小时内到期决策；打开 http://127.0.0.1:8765/"
calibration: overall accuracy=1.0 override_rate=0.0; buckets 4 个，空桶 accuracy=null
doctor: {"ok":true,"errors":[],"warnings":[]}
```

### 旧库升级

```text
sqlite3 old.db < migrations/001_init.sql
before: schema_version=1
cs --db old.db project list --json -> {"ok":true,"projects":[]}
after: schema_version=2
decisions 新增列: class, outcome_json
```

## 契约变更

- 无契约语义变更；补充要求（demo class）已实现。
- 兼容性说明：`cs export` 顶层 `schema_version` 由硬编码 1 改为读取 `meta.schema_version`（现为 2），与快照内 `meta.schema_version` 保持一致；字段名未变。

## 未决与风险

- `correctness_source` 在 `--correct unknown` 时写 `null`（契约未定义该分支；yes/no 写 `"human"`）。若前端需要固定字符串，改一处即可。
- `notify_key` 改为集合 hash，旧 `notify.last_key`（窗口格式）不会再匹配，升级后首轮可能多提醒一次；无数据风险。
- `attention.windows_used/cards_used` 与 `budget_status` 仍输出，但已无命令据此拒绝决策；页面配额文案由前端任务移除。

## 修订（验收反馈：人类输出去窗口/预算）

只改人类输出，JSON 字段与语义未动：

- `render::today`：第 2 行改为 `queue: N open · M decided today`（N 为各项目 `open_decisions` 之和，M 取 `attention.cards_used`）；批次行改为 `next batch <id> (<projects>)`。
- `render::due`：改为 `due <date> · open N · due D (overdue O) · P0 P · audit <due|closed|none> · notify: <reason>`，不再输出 `window`/`next_window`。
- `render::next`：批次头改为 `Next batch <id> (<projects>)`，去掉 window。
- 新增 `human_output_is_decision_queue_oriented`，并强化 `today_human_output_shows_goal_work_and_agents` 的窗口/预算断言；未改任何 JSON 断言。
- README 增加“人类输出”示例。

第一轮修订后测试：`cargo test` **100 tests（30 单元 + 70 集成），0 failed**（后续 class 修订见下）。

实际 human 输出（临时 DB，`PORTFOLIO_NOW=2026-12-13T08:00:00+08:00`，一张 4 小时内到期卡）：

```text
$ cs today
Portfolio 2026-12-13
queue: 1 open · 0 decided today
projects:
  p1         P1           [new L0 active] x
  goal: g
  agents: -
next batch B-20261213-01 (p1)
  P2       D-HUMAN        T

$ cs due
due 2026-12-13 · open 1 · due 1 (overdue 0) · P0 0 · audit none · notify: 有 1 个 4 小时内到期

$ cs next
Next batch B-20261213-01 (p1)
  P2       D-HUMAN        T
```

### 修订 2：更新已有卡时 class 缺省保留

`DecisionInput.class` 改为 `Option<String>` 以区分“字段缺省”：`validate_decision` 用 effective class（None→`general`）校验；insert 的 None 写 `general`；update 用 `class = COALESCE(?19, class)`，None 保留原值、Some 覆盖。契约第 2 节已补该语义。

新增集成测试 `report_update_preserves_class_when_omitted`：先报 `local_code` → 省略 class 重报仍为 `local_code` → 显式 `production` 覆盖 → 再次省略保留 `production`。

实测（临时 DB）：

```text
after omitted update: local_code
after explicit production: production
decisions class: production
```

修订后测试：`cargo test` **101 tests（30 单元 + 71 集成），0 failed**。

### 修订 3：审计默认摘要改为决策队列表达

`src/commands/audit.rs` 的默认 close summary 由 `Daily audit ...: x/y windows used, n cards` 改为 `Daily audit {date}: {open} open, {decided} decided, {deferred} deferred`，直接复用已算好的 `counts`。JSON 字段不变。`audit_close_writes_once` 增加断言：摘要含 `2 open, 1 decided, 0 deferred`，且不含 `window`/`cards`。

修订后测试：`cargo test` **101 tests（30 单元 + 71 集成），0 failed**。

### 修订 4：calibration 增加 `rework_rate`

每个分组（overall/classes/confidence_buckets）增加 `rework_rate = reverted / with_outcome`，分母 0 为 `null`，保留 3 位小数。人类输出每个分组增加 `rework xx.x%`。契约第 4 节、README 决策质量段已同步。新增测试 `calibration_reports_rework_rate_for_reverted_outcomes`（无 outcome 时 null；1 success + 1 reverted 时 0.5；桶 0-59=0.0、80-100=1.0；人类输出含 `rework 50.0%`）。

实测：

```text
empty: None
after outcomes: {"with_outcome": 2, "reverted": 1, "rework_rate": 0.5}

$ cs calibration
overall: 2 decided, 2 with outcome, success 1, accuracy 50.0%, override 0.0%, rework 50.0%
  local_code: ... rework 50.0%
  0-59: ... rework 0.0%
  80-100: ... rework 100.0%
```

修订后测试：`cargo test` **102 tests（30 单元 + 72 集成），0 failed**。

## 自检

- [x] 契约与错误码：非法 class/outcome/status 均 `ok:false` / exit 1，测试覆盖。
- [x] 迁移有回滚：002 在事务内执行，版本守护；失败整体回滚。
- [x] 测试/可复现验证：99 tests + 临时 DB 冒烟命令。
- [x] 日志无敏感数据：event 只写 decision id/status/correctness/override。
- [x] 改动范围未越界：`git status` 仅任务允许文件；未改 `assets/index.html`、未 commit。
