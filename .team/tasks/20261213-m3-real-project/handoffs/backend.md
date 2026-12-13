# 交付单 — M3 后端（workspace / open / backlog / outcome artifacts）

- 结论：**done**
- 任务：`.team/tasks/20261213-m3-real-project/task.md`
- 契约：`.team/tasks/20261213-m3-real-project/contracts/m3.md`（冻结，未变更）

## 1. 产出

### 迁移

- `migrations/003_project_workspace.sql`（新增）
  - `ALTER TABLE projects ADD COLUMN workspace TEXT;`
  - `UPDATE meta SET value='3' WHERE key='schema_version';`
- `src/db.rs`
  - `MIGRATION_003` + `PENDING_MIGRATIONS` 列表；`apply_pending` 改成循环：每次重读 `meta.schema_version`，找到第一个尚未应用的版本，单独事务执行，提交后再读，直到没有待应用版本。
  - `init`（001 + 待应用）与 `open`（待应用）都会升级；版本号守护 + 事务，重复执行 no-op。
- `src/commands/doctor.rs`：schema 期望 3。
- `src/commands/export.rs`：`schema_version` 从 meta 动态读，缺省 3。

### workspace

- `src/cli.rs`
  - `cs project add --workspace <ABS_PATH>`
  - `cs project update <id> --workspace <ABS_PATH>`（空串清空）
- `src/commands/project.rs`
  - `normalize_workspace`：绝对路径、存在、`is_dir`，返回 `canonicalize` 后的路径；不创建目录。
  - add：flag 或 JSON `"workspace"`；null/缺省为未配置。
  - update：outer `None` 保留、`Some(None)` 清空、`Some(Some(path))` 覆盖；flag 覆盖 file；`"workspace": null` 与 `--workspace ""`（及文件空串）清空；非法值整次拒绝且不写库。
  - 写入走单事务；`changed` 事件字段含 `workspace`。
- `src/models.rs`：`project_from_row` 带出 `workspace`（NULL → JSON null）。
- `src/commands/today.rs`：`today.projects[]` 带出 `workspace`。
- `project list/show/export` 自动带出（list/show 走 `project_from_row`，export SELECT *）。

### `cs open`

- `src/commands/open.rs`（新增）+ `src/cli.rs` + `src/commands/mod.rs`
  - 无 workspace：`project <id> has no workspace; run cs project update <id> --workspace <path>`。
  - 默认输出 `cd '<workspace>' && dsh web`，单引号按 `'` → `'\''` 转义。
  - `--exec`：`cwd=workspace`、参数 `web`、`CS_DSH_BIN` 覆盖二进制（默认 `dsh`）；stdio 全部 null，spawn 后立即返回，不等待、不杀进程。
  - JSON：`{ok, project_id, workspace, command, executed}`，exec 时加 `pid`。

### `cs backlog` / `GET /api/backlog`

- `src/commands/backlog.rs`（新增）
  - open：`status IN ('open','deferred')` + `projects.status='active'`，全量。
  - history：`status IN ('decided','expired','cancelled')` + 项目非 archived。
  - 排序：open priority → deadline（null 最后；deferred 用延期时间）→ created_at；history `decided.decided_at` 倒序，缺失用 `updated_at`。
  - limit 1..=100（默认 20）；`counts.open/deferred/history/returned_history`。
  - 每条 decision 追加 `project_name/project_status/workspace`；只读（无 INSERT/UPDATE，无 meta）。
- `src/commands/serve.rs`
  - `GET /api/backlog?project=&limit=`：复用 CLI；非法 project/limit → 400，只读、无 CSRF。
- `src/render.rs`：backlog 人类输出。

### outcome artifacts

- `src/commands/outcome.rs`
  - `--task/--pr/--commit/--link`（`--link` 可重复，最多 20）。
  - 字符串 trim 后为空 → `null`（links 过滤空值）。
  - 新写入始终带 `artifacts: {task, pr, commit, links}`；超 20 条在事务前拒绝，不覆盖旧 outcome。
  - 旧 outcome 无 `artifacts` 时原样读取（`decisions`/`backlog` 直接透传 `outcome`）。

### 文档

- `README.md`：命令表、workspace/open/backlog/artifacts 章节、项目详情 workspace 字段、测试数 110。
- `ROADMAP.md`：M3 标记完成并记录实现。

## 2. 证据

### 测试

```text
$ cargo test
running 31 tests
test result: ok. 31 passed; 0 failed; ...
running 79 tests
test result: ok. 79 passed; 0 failed; ...
```

合计 **110 tests（31 单元 + 79 集成）**，原 102 项保持通过（仅把 schema 断言从 2 更新为 3）。

新增覆盖：

- `schema_v2_database_auto_migrates_to_v3_with_null_workspace`：v2 旧库任意命令升级、workspace=NULL、二次执行幂等。
- `project_workspace_add_update_views_and_validation`：add flag/file、list/show/today、相对/不存在/文件路径拒绝且不创建、update 设置/保留/`""` 清空/JSON null 清空/非法保留旧值。
- `open_prints_quoted_command_and_rejects_missing_workspace`：无 workspace、项目不存在、单引号转义、人类输出。
- `open_exec_spawns_dsh_in_workspace_and_returns_immediately`：stub `dsh` 验证 `cwd`、参数 `web`、2 秒 sleep 下命令 <1s 返回、缺失 executable 报错。
- `backlog_lists_open_deferred_history_filters_and_is_read_only`：当前批之外的 open/deferred、排序、counts、project 过滤、limit、history artifacts、只读（batches/attention/events/meta 不变）。
- `outcome_artifacts_round_trip_and_legacy_outcomes_still_read`：artifacts 写入/读取、>20 拒绝且不覆盖、无 flag 仍写对象、legacy outcome 兼容。
- `serve_backlog_endpoint_matches_cli_and_is_read_only`：API 与 CLI counts 一致、project/limit、400、只读。

### 手工验收（临时库）

```text
$ cs project show p1 --json
workspace = /private/tmp/cs-m3-.../repo one        # canonicalize

$ cs open p1 --json
{"command":"cd '/private/tmp/cs-m3-.../repo one' && dsh web",
 "executed":false,"ok":true,"project_id":"p1",
 "workspace":"/private/tmp/cs-m3-.../repo one"}

$ CS_DSH_BIN=<stub> CS_DSH_OUT=<file> cs open p1 --exec --json
{"executed":true,"ok":true,"pid":57001,...}
$ cat <file>
/private/tmp/cs-m3-.../repo one
web

$ cs backlog --json
counts {'deferred': 1, 'history': 1, 'open': 1, 'returned_history': 1}
open ids ['D-M3-1', 'D-M3-2']
history [('D-M3-3', 'T-42')]
p1 workspace /private/tmp/cs-m3-.../repo one

$ cs outcome D-M3-3 ... --task T-42 --pr ... --commit deadbeef --link ...
artifacts {'commit': 'deadbeef', 'links': ['https://example.test/log'],
           'pr': '...', 'task': 'T-42'}

$ cs doctor --json
ok True errors []

$ sqlite3 <db> "SELECT value FROM meta WHERE key='schema_version';"
3
PRAGMA table_info(projects) -> workspace TEXT
```

## 3. 契约变更

无。实现与冻结契约一致；未改 `assets/index.html`（前端任务）。

## 4. 未决与风险

- 真实 `dsh` 未启动（按约束用 `CS_DSH_BIN` stub）；真实二进制路径/参数兼容性需在前端/集成冒烟时确认。
- `cs open --exec` 主动把子进程 stdio 设为 null，避免父进程管道被占用导致 CLI 输出阻塞；若未来需要把 DSH 输出回显，需要另设计日志落盘。
- workspace canonicalize 在 macOS 上会把 `/var/...` 解析为 `/private/var/...`；调用方比较路径时应用 canonical 值（已有测试覆盖）。
- `--link` 上限按 trim 后的非空值计数；空字符串不占名额。

## 5. 知识候选

见 `agents-guild/memory/backend/inbox.md`（3 条：迁移器逐版本循环、exec 子进程 stdio、canonicalize 路径断言）。
