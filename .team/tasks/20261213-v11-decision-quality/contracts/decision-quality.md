# V1.1 契约：class / outcome / calibration / due

状态：**冻结**。后端与前端以此为准；改动先改契约。

## 1. Schema migration 002

`migrations/002_decision_quality.sql`：

```sql
ALTER TABLE decisions ADD COLUMN class TEXT NOT NULL DEFAULT 'general';
ALTER TABLE decisions ADD COLUMN outcome_json TEXT;
UPDATE meta SET value = '2' WHERE key = 'schema_version';
```

- `db::init` 与 `db::open` 都执行待应用迁移；旧库打开后自动到 version 2。
- 新建库：001 后紧接 002。
- 002 只能应用一次，由 `schema_version` 守护；失败回滚。
- 旧行：`class='general'`、`outcome_json=NULL`。

## 2. Decision class

允许值：

```
general, local_code, tests_docs, dep_patch, dev_config,
architecture, schema, external, production
```

- `DecisionInput.class` 可选，缺省 `"general"`；反序列化向后兼容。
- 插入新卡时缺省写 `general`；更新已有卡时缺省保留原值，显式值覆盖。
- 非法值在 `validate_decision` 阶段拒绝，整个 report 不写入。
- `decision_from_row` 输出 `"class"`；`cs today`、`cs next`、`cs decisions`、`cs export` 自动带出。
- 含义（用于后续渐进授权，不在本阶段执行）：
  - `local_code` 本地代码；`tests_docs` 测试/文档；`dep_patch` 依赖补丁；`dev_config` 开发环境配置。
  - `architecture`/`schema`/`external`/`production` 为高风险或对外类别。

## 3. `cs outcome`

```
cs outcome <decision_id> --status success|failure|partial|reverted \
  --evidence <text> [--correct yes|no|unknown] [--note <text>] [--json]
```

规则：

- 只允许 `status='decided'` 的卡；open/deferred/expired/cancelled 报错。
- `--evidence` 必填且 trim 后非空。
- `--correct` 缺省 `unknown`；只接受 yes/no/unknown。
- 同一张卡可再次记录（用于 success→reverted 等修正）；覆盖最新结果并写 `event type=outcome`。
- 写入 `decisions.outcome_json`，同时更新 `updated_at`；全部在一个事务内。
-`auto_applied` 固定 `false`（V1.1 不自动执行）。
- `human_override`：`decided.option_id != recommendation.option_id`；任一侧缺失则为 `null`。

`outcome_json`：

```json
{
  "status": "success",
  "recorded_at": "2026-12-13T15:00:00+08:00",
  "evidence": "CI 通过，回滚演练完成",
  "recommendation_correct": true,
  "correctness_source": "human",
  "note": null,
  "option_id": "approve",
  "recommended_option_id": "approve",
  "human_override": false,
  "auto_applied": false
}
```

`--json` 输出：

```json
{"ok": true, "decision_id": "D-...", "outcome": { ... }}
```

## 4. `cs calibration`

```
cs calibration [--project <id>] [--json]
```

统计范围：`status='decided'` 的决策（可选项目过滤）；不按日期截断，历史累计。

- `decided`：已决策总数。
- `with_outcome`：有 outcome 的数量。
- `success/failure/partial/reverted`：outcome.status 分布。
- `correct/incorrect/unknown`：`recommendation_correct` 分布。
- `accuracy`：`correct / (correct + incorrect)`；分母 0 时为 `null`（不是 0）。
- `override_rate`：`human_override=true / 有 non-null human_override 的 outcome`；分母 0 为 `null`。
- `rework_rate`：`reverted / with_outcome`；分母 0 为 `null`。
- `auto_applied`：true 的数量（V1.1 应为 0）。
- `classes`：按 class 分组，字段同上（含 `class`）。
- `confidence_buckets`：按 `recommendation.confidence` 分 `0-59`、`60-79`、`80-100`、`unknown`；字段同上（含 `bucket`）。
- 输出顺序：overall、classes 按 class 字典序、buckets 固定顺序。

```json
{
  "ok": true,
  "overall": {
    "decided": 12,
    "with_outcome": 9,
    "success": 7,
    "failure": 1,
    "partial": 1,
    "reverted": 0,
    "correct": 6,
    "incorrect": 1,
    "unknown": 2,
    "accuracy": 0.857,
    "override_rate": 0.111,
    "rework_rate": 0.0,
    "auto_applied": 0
  },
  "classes": [
    {"class": "local_code", "...": "同 overall 字段"}
  ],
  "confidence_buckets": [
    {"bucket": "0-59", "...": "同 overall 字段"}
  ]
}
```

`accuracy`/`override_rate`/`rework_rate` 保留 3 位小数；人类输出用百分比。

`GET /api/calibration` 返回同一 JSON（可选 `?project=<id>`），只读，无 CSRF 要求。

## 5. `cs due` / `cs notify`：决策驱动

只统计 `active` 项目下的 `open` 决策。

- `lead_hours`：config `due_lead_hours`，缺省 4，限制 0..=72。
- `due_decisions`：`deadline <= now + lead_hours` 的数量（含已逾期）。
- `overdue`：`deadline < now` 的数量。
- `p0`：所有 open P0 数量（不要求 deadline）。
- `audit_due`：审计 touchpoint 已过且当天无 audit 记录（保留现状；`window_times[decision_windows]`）。
- `should_notify = p0 > 0 || due_decisions > 0 || audit_due`。
- 不再要求 `window_kind == decision` 或当前处于某窗口。
- `reason` 优先级：audit_due → p0 → overdue → due_decisions → 静默。
- 新增/保留字段：

```json
{
  "ok": true,
  "now": "...",
  "date": "2026-12-13",
  "lead_hours": 4,
  "due_decisions": 2,
  "overdue": 1,
  "p0": 1,
  "due_decision_ids": ["D-..."],
  "overdue_ids": ["D-..."],
  "p0_ids": ["D-..."],
  "oldest_open_age_hours": 30,
  "pending_batch": 2,
  "open_decisions": 5,
  "audit_due": false,
  "audit_closed": false,
  "should_notify": true,
  "notify_key": "2026-12-13:overdue:8f3a1c2d",
  "notify_kind": "overdue",
  "reason": "有 1 个逾期、2 个 4 小时内到期",
  "window": "14:00",
  "window_kind": "decision",
  "next_window": "16:00",
  "next_window_date": "2026-12-13"
}
```

- `notify_key` 稳定：同一天、同一组 due/p0/audit 状态 → 同 key；集合变化 → 新 key。实现用简单稳定 hash（如 FNV-1a）对排序后的 ID 集合 + audit flag + kind 计算，不引入依赖。
- `cs notify`：
  - `--dry-run` 只打印消息，不写 meta、不发通知。
  - 正常：`should_notify=false` → 静默成功；已发过同 key 且未 `--force` → 静默成功；否则发 macOS 通知并记录 key。
  - 文案必须体现原因，例如 `组合有 1 个逾期、2 个 4 小时内到期决策` / `有 1 个 P0 待决策` / `今日审计待关闭`；不得以“未到决策窗口”作为不提醒理由。
- `window`/`next_window` 字段保留兼容，但不再决定是否提醒。

## 6. 移除硬上限表达

- `doctor` 不再因 `attention.windows_used > config.decision_windows` 产生 warning/error。批次卡数、单项目、R3、残留、陈旧检查不变。
- 后端不新增“每日最多 N 批/窗”的判断。
- `attention` 仍可作为节律指标输出，但不得被任何命令当作拒绝理由。
- `assets/index.html` 的 “决策窗 0/4” 与审计里的 “窗口 x/y” 由前端任务移除；后端只需保证 API 有足够字段（open_decisions、today decided 可从 audit 或新增字段取）。若后端今日视图能提供 `decisions_today`（当天 decided 数）更好，非阻塞。

## 7. 兼容与失败

- 所有现有命令的 JSON 字段只增不删；`due` 的 `should_notify` 语义变化是本次有意破坏，需同步测试/文档。
- 非法 class/outcome/status 返回 `ok:false`（CLI error），退出码 1。
- 事务失败回滚；不得写半条 outcome 或半张决策卡。
