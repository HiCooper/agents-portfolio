# Portfolio v0 Spec — `cs` CLI + SQLite（冻结）

## 1. 架构分工

```
项目会话（team-mode） --cs report--> [cs CLI] --SQLite--> [cs today/next --json] --> Warp / DSH
                                         ^
                          幕僚长 LLM（/portfolio skill） --cs decide / cs audit--
```

- `cs`：确定性 CLI。状态、校验、批次规划、渲染、审计。**不调用 LLM。**
- 幕僚长 LLM：下一任务的 `/portfolio` skill。只通过 `cs --json` 读写，不持有状态。
- 项目会话：在检查点调用 `cs report`，在需要结果时调用 `cs decisions`。
- Warp/DSH：调用 `cs` 的文本或 `--json` 输出；v0 不做 HTTP 服务。

## 2. 仓库布局

```
portfolio/
├── Cargo.toml
├── Cargo.lock
├── src/
│   ├── main.rs
│   ├── cli.rs
│   ├── db.rs
│   ├── models.rs
│   ├── planner.rs
│   ├── render.rs
│   └── commands/
│       ├── mod.rs
│       ├── init.rs
│       ├── project.rs
│       ├── report.rs
│       ├── decisions.rs
│       ├── today.rs
│       ├── next.rs
│       ├── decide.rs
│       ├── defer.rs
│       ├── focus.rs
│       ├── audit.rs
│       ├── doctor.rs
│       ├── export.rs
│       └── demo.rs
├── migrations/001_init.sql
├── tests/cli.rs
├── snapshots/              # cs export 输出，进 git
├── data/                   # portfolio.db，忽略
├── .gitignore
├── README.md
└── .team/                  # 协调者文档
```

`[package] name = "portfolio"`，`[[bin]] name = "cs"`。

## 3. 依赖

```toml
[dependencies]
anyhow = "1"
chrono = { version = "0.4", features = ["serde"] }
clap = { version = "4", features = ["derive"] }
rusqlite = { version = "latest", features = ["bundled"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"

[dev-dependencies]
tempfile = "3"
```

用 `cargo add` 解析最新稳定版；Rust 1.99.1。

## 4. 路径与初始化

- 默认 DB：`$HOME/Projects/portfolio/data/portfolio.db`
- 覆盖：`--db <path>` 或 `PORTFOLIO_DB`
- `cs init`：创建目录/DB，执行 migration；已存在则幂等。
- `cs init --demo`：仅在无真实项目时种子 demo；已有真实项目则报错。
- `cs --db /tmp/x.db init --demo` 可用于测试。

## 5. SQLite Schema

`migrations/001_init.sql`，`include_str!` 嵌入二进制；`meta.schema_version = 1`。

```sql
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS meta (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS projects (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('active','paused','queued','archived')),
  phase TEXT NOT NULL CHECK (phase IN ('new','active','mature','maintenance')),
  goal TEXT NOT NULL,
  non_goals_json TEXT NOT NULL DEFAULT '[]',
  autonomy_level TEXT NOT NULL CHECK (autonomy_level IN ('L0','L1','L2','L3','L4')),
  risk_caps_json TEXT NOT NULL DEFAULT '{}',
  envelope_json TEXT NOT NULL DEFAULT '{}',
  attention_json TEXT NOT NULL DEFAULT '{}',
  state_json TEXT NOT NULL DEFAULT '{}',
  metrics_json TEXT NOT NULL DEFAULT '{}',
  memory_json TEXT NOT NULL DEFAULT '{}',
  is_demo INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS decisions (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  title TEXT NOT NULL,
  question TEXT NOT NULL,
  type TEXT NOT NULL CHECK (type IN ('approve','choose','prioritize','accept_risk','review')),
  status TEXT NOT NULL CHECK (status IN ('open','decided','deferred','expired','cancelled')),
  priority TEXT NOT NULL CHECK (priority IN ('P0','P1','P2','P3')),
  impact TEXT NOT NULL CHECK (impact IN ('low','medium','high','critical')),
  reversibility TEXT NOT NULL CHECK (reversibility IN ('reversible','costly','irreversible')),
  risk_class TEXT NOT NULL CHECK (risk_class IN ('R0','R1','R2','R3')),
  cost_of_delay TEXT NOT NULL CHECK (cost_of_delay IN ('low','medium','high')),
  delay_impact TEXT,
  created_at TEXT NOT NULL,
  deadline TEXT,
  batch_id TEXT,
  requested_by TEXT NOT NULL,
  decision_maker TEXT NOT NULL DEFAULT 'human' CHECK (decision_maker = 'human'),
  recommendation_json TEXT NOT NULL,
  options_json TEXT NOT NULL,
  evidence_json TEXT NOT NULL,
  default_action_json TEXT NOT NULL,
  decided_json TEXT,
  links_json TEXT NOT NULL DEFAULT '[]',
  display_json TEXT NOT NULL DEFAULT '{}',
  is_demo INTEGER NOT NULL DEFAULT 0,
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS batches (
  id TEXT PRIMARY KEY,
  date TEXT NOT NULL,
  window TEXT NOT NULL,
  type TEXT NOT NULL CHECK (type IN ('decision','audit')),
  status TEXT NOT NULL CHECK (status IN ('planned','active','done','skipped')),
  project_ids_json TEXT NOT NULL DEFAULT '[]',
  decision_ids_json TEXT NOT NULL DEFAULT '[]',
  human_minutes INTEGER,
  outcome_json TEXT,
  is_demo INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS audits (
  id TEXT PRIMARY KEY,
  date TEXT NOT NULL,
  type TEXT NOT NULL CHECK (type IN ('daily','weekly','incident')),
  summary TEXT NOT NULL,
  payload_json TEXT NOT NULL DEFAULT '{}',
  is_demo INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS actions (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  ts TEXT NOT NULL,
  actor TEXT NOT NULL,
  action TEXT NOT NULL,
  risk_class TEXT NOT NULL CHECK (risk_class IN ('R0','R1','R2','R3')),
  autonomy_level TEXT NOT NULL CHECK (autonomy_level IN ('L0','L1','L2','L3','L4')),
  envelope_allowed INTEGER NOT NULL,
  evidence_json TEXT NOT NULL DEFAULT '[]',
  result TEXT NOT NULL,
  reversible INTEGER NOT NULL,
  rollback TEXT,
  is_demo INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS attention_days (
  date TEXT PRIMARY KEY,
  windows_planned INTEGER NOT NULL,
  windows_used INTEGER NOT NULL DEFAULT 0,
  windows_skipped INTEGER NOT NULL DEFAULT 0,
  cards_used INTEGER NOT NULL DEFAULT 0,
  cards_by_project_json TEXT NOT NULL DEFAULT '{}',
  reserve_used INTEGER NOT NULL DEFAULT 0,
  p0_interrupts INTEGER NOT NULL DEFAULT 0,
  deferrals INTEGER NOT NULL DEFAULT 0,
  context_switches INTEGER NOT NULL DEFAULT 0,
  human_minutes INTEGER NOT NULL DEFAULT 0,
  budget_status TEXT NOT NULL DEFAULT 'ok' CHECK (budget_status IN ('ok','tight','over'))
);

CREATE TABLE IF NOT EXISTS promotions (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  from_level TEXT NOT NULL,
  to_level TEXT NOT NULL,
  evidence_json TEXT NOT NULL DEFAULT '[]',
  expected_attention_saved TEXT,
  risks TEXT,
  review_date TEXT,
  status TEXT NOT NULL DEFAULT 'proposed' CHECK (status IN ('proposed','approved','rejected','expired')),
  decided_at TEXT,
  is_demo INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS events (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  ts TEXT NOT NULL,
  type TEXT NOT NULL,
  entity TEXT NOT NULL,
  entity_id TEXT,
  payload_json TEXT NOT NULL DEFAULT '{}'
);

CREATE INDEX IF NOT EXISTS idx_decisions_project_status ON decisions(project_id, status);
CREATE INDEX IF NOT EXISTS idx_decisions_deadline ON decisions(deadline);
CREATE INDEX IF NOT EXISTS idx_batches_date_window ON batches(date, window);
CREATE INDEX IF NOT EXISTS idx_actions_project_ts ON actions(project_id, ts);
CREATE INDEX IF NOT EXISTS idx_events_ts ON events(ts);

INSERT OR IGNORE INTO meta(key, value) VALUES
  ('schema_version', '1'),
  ('owner', 'xuean'),
  ('timezone', 'Asia/Shanghai'),
  ('focus_until', ''),
  ('config_json', '{"touchpoints_per_day":5,"decision_windows":4,"audit_windows":1,"window_times":["09:30","11:30","14:00","16:00","17:30"],"max_cards_per_window":3,"target_cards_per_window":[1,2],"max_active_projects":3,"max_l1_projects":1,"reserve_windows":1,"review_cadence":"weekly"}');
```

约定：

- 时间统一 ISO 8601 字符串，带本地 offset，如 `2026-12-12T11:30:00+08:00`。
- JSON 列必须是合法 JSON；写入前 serde 校验。
- `is_demo=1` 标记 demo 数据；`cs demo reset` 按此删除。
- `events` 是 append-only；所有写操作追加一条。

## 6. CLI

全局参数（可放子命令前后）：

```
--db <path>    # 或 PORTFOLIO_DB
--json         # 机器可读输出；适用于所有命令
```

命令：

```bash
cs init [--demo]
cs project add --id <id> --name <name> --goal <goal> [--phase new|active|mature|maintenance] [--autonomy L0..L4] [--file <project.json>]
cs project list
cs project show <id>
cs report --project <id> --file <path|-> [--dry-run]
cs decisions --project <id> [--status open|decided|deferred|all] [--since <iso>]
cs today
cs next
cs decide <decision-id> <option-id> [--note <text>]
cs defer <decision-id> --until <iso> [--reason <text>]
cs focus <90m|2h|off>
cs audit [--close] [--note <text>]
cs doctor
cs export [--out <path>] [--compact]
cs demo reset
```

退出码：

- `0` 成功
- `1` 用户/校验错误
- `2` `doctor` 发现错误

所有命令失败时输出 `error: ...` 到 stderr；`--json` 时输出 `{"ok":false,"error":"..."}` 到 stdout。

## 7. `cs report` 协议

`--file -` 读 stdin；`--dry-run` 只校验不写。

```json
{
  "project_id": "demo-c",
  "status": "running",
  "summary": "迁移脚本已就绪；等待批准",
  "current_work": "订单表迁移",
  "next_human_action": "批准迁移窗口",
  "risks": [
    {"id": "R-1", "description": "回滚未演练", "severity": "high", "mitigation": "补回滚演练"}
  ],
  "decisions": [
    {
      "id": "D-DEMO-002",
      "title": "批准订单表迁移",
      "question": "是否在周六凌晨执行订单表迁移？",
      "type": "approve",
      "priority": "P1",
      "impact": "high",
      "reversibility": "costly",
      "risk_class": "R3",
      "cost_of_delay": "high",
      "delay_impact": "功能上线整体延后一周",
      "deadline": "2026-12-12T17:00:00+08:00",
      "requested_by": "backend",
      "recommendation": {
        "option_id": "approve",
        "rationale": "dry-run 通过；回滚已演练；窗口影响 20 分钟",
        "confidence": 80
      },
      "options": [
        {"id": "approve", "label": "批准", "description": "周六 02:00 执行", "tradeoffs": "需要值班 30 分钟"},
        {"id": "postpone", "label": "延期", "description": "下周六执行", "tradeoffs": "上线晚一周"},
        {"id": "reject", "label": "拒绝", "description": "重新设计", "tradeoffs": "返工 3 天"}
      ],
      "evidence": [
        {"type": "command", "ref": "make migrate-dry-run", "summary": "dry-run 0 errors", "verified": true},
        {"type": "test", "ref": "tests/migration/test_orders.py", "summary": "3 个集成测试通过", "verified": true}
      ],
      "default_action": {
        "option_id": "approve",
        "execute_at": "2026-12-12T17:00:00+08:00",
        "conditions": "未收到反对且迁移窗口不变",
        "requires_human": true
      },
      "links": [],
      "display": {"time_to_decide_minutes": 4, "context": "周六 02:00 执行；dry-run 通过；回滚已验证。"}
    }
  ]
}
```

校验：

- `payload.project_id == --project`。
- `summary` 非空；允许 0–3 张 decision（0 张只更新项目状态）。
- `id` 必须匹配 `^D-[A-Za-z0-9._-]+$` 且全局唯一；已 decided 的 ID 不允许覆盖；同 ID 且 open 则更新。
- options ≥ 2，id 唯一；`recommendation.option_id` 和 `default_action.option_id` 必须在 options 中。
- evidence 非空；每项有 `type/ref/summary`；`verified` 必须显式。
- `recommendation.rationale` 非空；`recommendation.confidence` 必填且为 0–100。
- `default_action.execute_at` 非空且为合法 ISO 8601。
- P0/P1 必须有 `deadline`。
- `risk_class=R3` 时 `default_action.requires_human` 必须为 true，否则拒绝并提示。
- 所有写入在一个事务里；任何一张卡失败，整次 report 不落库。
- `--dry-run` 返回 `{"ok":true,"would_accept":[...],"warnings":[...]}`。

> v0 实现细化：`confidence` 必填（0–100），用于后续校准；不接受省略。

响应：

```json
{"ok": true, "accepted": ["D-DEMO-002"], "updated": [], "warnings": []}
```

## 8. `cs decisions`

项目会话用来拿人类结果：

```bash
cs decisions --project demo-c --status decided
```

JSON：

```json
{
  "ok": true,
  "project_id": "demo-c",
  "decisions": [
    {
      "id": "D-DEMO-002",
      "status": "decided",
      "decided": {
        "option_id": "approve",
        "decided_at": "2026-12-12T14:05:00+08:00",
        "decided_by": "human",
        "rationale": "同意，注意回滚"
      }
    }
  ]
}
```

## 9. 批次规划 `cs next` / `cs today`

- 候选：`status IN ('open','deferred')` 且（deferred 的 deadline ≤ now 或 status=open）。
- 排序：priority（P0 最高）→ deadline 最早 → cost_of_delay（high 优先）→ created_at 最早。
- 取第一条的 project，再取该 project 最多 `max_cards_per_window`（3）条。
- 一批只装一个项目；跨项目决策留到下一批。
- `focus_until > now` 时只考虑 P0。
- 没有候选：返回 `{"quiet": true, "message": "No decisions; protect the time."}`。
- 有候选：upsert 一个 `batches` 行：
  - `type='decision'`，`status='planned'`
  - `date=today`，`window` 取下一个配置时间（都过了则 `"next"`）
  - `project_ids_json=[project]`，`decision_ids_json=[...]`
  - 同类 planned 批次已存在则复用，不重复创建。
- `cs today --json` 返回：

```json
{
  "ok": true,
  "date": "2026-12-12",
  "config": { "...": "..." },
  "attention": {
    "windows_planned": 4,
    "windows_used": 1,
    "windows_skipped": 0,
    "cards_used": 2,
    "cards_by_project": {"demo-c": 2},
    "deferrals": 0,
    "context_switches": 2,
    "human_minutes": 7,
    "budget_status": "ok"
  },
  "projects": [
    {
      "id": "demo-a",
      "name": "基础设施",
      "status": "active",
      "phase": "mature",
      "autonomy": "L3",
      "summary": "稳定运行",
      "next_human_action": null,
      "open_decisions": 0,
      "risks": [],
      "attention_minutes_this_week": 0
    }
  ],
  "next_batch": {
    "id": "B-20261212-01",
    "window": "11:30",
    "project_ids": ["demo-c"],
    "decisions": [ { "...": "完整 decision 对象" } ]
  },
  "warnings": []
}
```

`cs next --json` 只返回 `{"ok":true,"next_batch":...}` 或 `{"ok":true,"quiet":true,...}`。

## 10. Demo 数据

`cs init --demo` 种子：

| 项目 | 名称 | phase | autonomy | 状态 |
|---|---|---|---|---|
| `demo-a` | 基础设施 | mature | L3 | active，无待办 |
| `demo-b` | 缓存优化 | active | L2 | waiting，1 张 P1 decision：Redis vs 本地缓存 |
| `demo-c` | 订单迁移 | new | L1 | blocked，2 张 decision：P1 R3 迁移审批、P2 重试策略 |

- 所有 demo 行 `is_demo=1`；decision id 用 `D-DEMO-001..003`。
- demo decision 必须带 recommendation/options/evidence/default_action，能通过 `cs doctor`。
- `cs init --demo` 若已存在非 demo 项目则报错。
- `cs demo reset` 删除 `is_demo=1` 的项目（级联 decisions/actions/promotions）、batches、audits；events 保留。

## 11. `cs doctor` 校验

错误（退出码 2）：

- schema_version != 1；
- L1 项目 > 1；
- 任何 R3 decision 的 `default_action.requires_human != true`；
- open/deferred decision 缺 recommendation/options/evidence/default_action；
- evidence 为空或字段缺失；
- recommendation/default 指向不存在的 option；
- P0/P1 缺 deadline；
- 一个 batch 的卡数 > 3 或包含多个项目；
- decision.project_id 不存在；
- active 项目 `state.summary` 为空（demo 除外）；
- `is_demo=0` 的项目数 > `max_active_projects`。

警告（退出码 0/2 取决于是否同时有错误）：

- 今日 attention `windows_used > decision_windows`；
- 有 overdue 的 open/deferred decision；
- 今日已过 17:30 但还没有 `audit --close`；
- focus_until 激活中；
- 存在 demo 数据。

## 12. 测试

`tests/cli.rs` 集成测试（`CARGO_BIN_EXE_cs` + `tempfile`）：

1. `init` 建表；`init --demo` 3 个项目。
2. `project add/list/show`。
3. `today --json` 合法；3 个项目；next_batch ≤3 张、单项目。
4. `report` 新增 0–3 张；第 4 张拒绝；缺 evidence、缺 default、R3 自动默认、空 summary/rationale、confidence 越界、缺 execute_at 拒绝。
5. `report` 同 ID open 更新；decided 后拒绝覆盖。
6. `next` 排序与 quiet 分支；focus 只留 P0。
7. `decide` 记录、非法 option 拒绝、attention 更新。
8. `defer` 后到期重新进入候选。
9. `audit --close` 写 audit；重复 close 报错。
10. `doctor` demo 通过；构造 >1 L1 / R3 自动默认 / 4 张批 等违规并报错。
11. `export` 输出合法 JSON 并写文件。
12. `demo reset` 只删 demo 行。

单元测试覆盖 planner、validation、ID 生成。

## 13. README

必须包含：架构图、安装（build + symlink）、`cs init --demo` 走查、命令表、`cs report` 示例、数据/git 策略、v0 非目标、下一步 `/portfolio` skill。

## 14. `.gitignore`

```
/target/
/data/
*.db
*.db-shm
*.db-wal
.DS_Store
```

`Cargo.lock`、`migrations/`、`snapshots/` 进 git。

## 15. 非目标

- 不调用 LLM；不做 `/portfolio` skill。
- 不自动分派/执行默认动作。
- 不做通知、daemon、HTTP、Web UI。
- 不做多用户/云同步。
- 不接真实项目；先 demo。
