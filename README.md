# portfolio — `cs` CLI (v0)

确定性的「组合状态 + 决策管理 + 审计」命令行工具。Rust + SQLite，单 binary `cs`，不调用 LLM，不做自动执行。

## 架构

```
项目会话 (team-mode)  --cs checkpoint / cs report-->  [cs CLI]  --SQLite-->  [cs today/next --json]  -->  Warp / DSH
                                         ^
                          幕僚长 LLM (/portfolio)  --cs decide / cs defer / cs audit--
```

- `cs` 负责状态、校验、批次规划、渲染和审计，是唯一事实源。
- 项目会话在检查点用 `cs checkpoint` 上报状态/当前工作/运行的智能体；需要人拍板时用 `cs report` 附带 0–3 张决策卡，再用 `cs decisions` 取人类结果。
- `cs` 不持有 LLM 状态，不自动执行默认动作；R3 永远需要人工。

## 安装

要求：Rust 1.99.1（aarch64-apple-darwin），Apple clang。

```bash
cd ~/Projects/portfolio
cargo build --release
mkdir -p ~/.local/bin
ln -sf "$PWD/target/release/cs" ~/.local/bin/cs
cs --help
```

`rusqlite` 使用 `bundled` SQLite，不依赖系统库。运行时不联网。

## 快速开始（demo）

```bash
cs init --demo
cs project list
cs today
cs next --json
cs checkpoint --project demo-c --status running --summary "实现中" \
  --current-work "订单查询接口" --agent backend=running:接口实现 --agent qa=idle
cs agent start --project demo-c --role architect --task "冻结契约"
cs agent list --project demo-c
cs agent finish --project demo-c --role architect
cs report --project demo-c --file snapshots/report-example.json --dry-run
cs decide D-DEMO-003 backoff --note "先上指数退避"
cs defer D-DEMO-001 --until 2026-12-13T10:00:00+08:00 --reason "等压测复测"
cs focus 2h
cs audit --close --note "demo 走查"
cs doctor
cs export --out snapshots/demo.json
cs demo reset
```

## 本地 cockpit（`cs serve`）

```bash
cs serve            # http://127.0.0.1:8765/
cs serve --port 9000
cs serve --open     # macOS：启动后打开默认浏览器
```

- 只绑定 `127.0.0.1`，前台运行，Ctrl-C 退出。没有登录、多用户、远程访问、HTTPS 或 CORS。
- 单页 `assets/index.html`：高密度组合驾驶舱（左列 360px 项目列表 + 详情，右侧当前批决策队列，底部审计条），内联 CSS/JS，无 CDN、无外部字体、无构建步骤；跟随系统浅色/深色，移动端单列、详情在选中行下展开。
- 页面读取 `cs today --peek`（只读，不创建 planned batch / attention / events）、`cs audit`、`cs doctor`。30 秒自动刷新，页面不可见时暂停；刷新只用 peek，不自动拍板、不自动执行默认动作。
- 项目行显示目标/当前工作/运行智能体/待决策/最高风险/上报时间；详情补 goal、current_work、agents（role/status/task）、risks、open_decisions、next_human_action、reported_at。
- 键盘：`j`/`k` 切换项目，`1`–`3` 选中项目，`n`/`p` 聚焦决策卡（不拍板），`r` 刷新，`?` 快捷键帮助，`Esc` 分层关闭；输入框聚焦时单字母快捷键失效。
- 页面上可批准/拒绝（选择选项）、延期决策，日终关闭审计；写操作复用与 CLI 相同的 `cs decide` / `cs defer` / `cs audit --close` 语义。
- 安全边界：启动时生成随机 CSRF token 并注入 `<meta name="csrf-token">`；所有 POST 必须带 `X-CSRF-Token`，否则 403。`Host` 只接受 `127.0.0.1:<port>` / `localhost:<port>`，否则 403。请求体上限 64 KiB，`Cache-Control: no-store`。
- R3：页面点击需二次确认，POST 必须带 `{"confirm_r3":true}`，否则 400；默认动作永远不会自动执行。
- 全局 `--db` 透传给所有子命令；cockpit 与 CLI 使用同一个数据库。`PORTFOLIO_DB` 同样有效。
- 状态：无项目时提示 `/portfolio new` 或 `cs project add`；无当前批显示「当前没有需要你处理的事」；doctor 报错时顶部红色 banner 并禁用拍板与关闭审计；接口失败保留上次数据并标记可能过期；审计已关闭显示 audit id 且不可重复关闭。
- 数据来源：项目会话需要用 `cs report` 上报状态和决策卡，页面才有内容。

> `report-example.json` 使用固定日期；真正写入时请把 `deadline` / `execute_at` 改成未来时间。demo 走查建议加 `--dry-run`，只校验、不覆盖 demo 数据。

数据库默认在 `~/Projects/portfolio/data/portfolio.db`。覆盖顺序：`--db <path>` > `PORTFOLIO_DB` > 默认路径。

## 提醒（M1，`cs due` / `cs notify`）

```bash
cs due                       # 一行摘要
cs due --json                # 窗口、当前批卡片数、open/P0、审计、should_notify、notify_key
cs notify --dry-run --json   # 查看将要发送的标题/正文/key，不发送、不写状态
cs notify                    # 到点且本窗口未提醒过才发 macOS 通知
cs notify --force            # 同一 notify_key 强制重发
```

- `cs due` 只读：不写 batches / attention / events / meta。当前 M1 基础实现按 `config.window_times` 判断窗口；V1.1 将改为按决策 deadline/逾期/P0/审计提醒，固定窗口只作可选安静时段。输出 `window_kind`（`before|decision|audit|after`）与 `next_window`。
- `should_notify` 当前只在三种情况为 true：审计到期未关闭、决策窗内当前批还有卡、存在 P0；V1.1 改为决策驱动。`notify_key` 形如 `2026-12-13:11:30:decision`（P0 用 `p0`，审计用 `audit`）。
- `cs notify` 先调用 `due`：`should_notify=false` 输出 `quiet`；同一 `notify_key` 已发送过则跳过；`--dry-run` 不发送也不写状态；只有发送成功后才把 key 写入 meta `notify.last_key`，失败可重试。
- macOS 通过 `osascript` 发中文通知（标题「组合驾驶舱」）；非 macOS 或缺少 `osascript` 只输出说明并以 0 退出。通知文案只提示去 cockpit 处理，不包含“已自动决策/已执行”，也不会执行任何默认动作。
- 非交互检查：`GET /api/due`（`cs serve`）等价 `cs due --json`，供 Warp/DSH badge 轮询。

### launchd 定时提醒（手动安装）

```bash
scripts/install-reminders.sh     # 生成并加载 launchd agent
scripts/uninstall-reminders.sh   # 卸载并删除 plist
```

- 安装脚本优先使用 `command -v cs`，否则回退 `~/Projects/portfolio/target/release/cs`；plist 写入 cs 绝对路径。
- 五个窗口 09:30 / 11:30 / 14:00 / 16:00 / 17:30 各调用一次 `cs notify`；日志在 `~/Library/Logs/portfolio-reminders.log`。
- 脚本不会自动运行；需要你自己执行。卸载不会删除 `cs` 或数据库。
- 测试/排查可用 `PORTFOLIO_REMINDERS_NO_LOAD=1 scripts/install-reminders.sh` 只生成 plist（再用 `plutil -lint` 校验）。

## 命令

| 命令 | 说明 |
|---|---|
| `cs init [--demo]` | 建库并执行 migration；`--demo` 种子 3 个 demo 项目（A L3 / B L2 / C L1） |
| `cs project add --id --name --goal [--phase] [--autonomy] [--file]` | 新增项目；`--file` 可补 `phase`/`autonomy`（也接受 `autonomy_level` 别名）以及 `non_goals/risk_caps/envelope/state/...`；status=active 时检查 WIP/L1 上限 |
| `cs project update <id> [--name] [--goal] [--phase] [--autonomy] [--status] [--file]` | 修改项目；id 不可改；`--file` 可合并 `name/goal/phase/autonomy/status/non_goals/risk_caps/envelope/attention/state/metrics/memory`，flag 覆盖 file；无变更报错；写 `project.update` event |
| `cs project pause <id>` / `cs project resume <id>` | 暂停 / 恢复为 active；幂等；resume 检查 3 个 active real 与 L1 上限 |
| `cs project list` / `cs project show <id>` | 项目列表 / 详情 |
| `cs checkpoint --project <id> --status <running\|waiting\|blocked\|done> --summary <text> [--current-work <text>] [--next-human-action <text>] [--agent role=status[:task]]... [--clear-agents]` | 轻量检查点：只更新项目状态/agents，不创建 decision；`--agent` 最多 20 个、重复 role 后者覆盖、缺省保留旧值 |
| `cs agent start --project <id> --role <role> [--task <text>]` | 标记 role 为 running（upsert），不改 `reported_at` |
| `cs agent finish --project <id> --role <role>` | 移除 role；不存在时幂等 noop |
| `cs agent list --project <id>` | 输出项目当前 agents |
| `cs report --project <id> --file <path\|-> [--dry-run]` | 上报项目状态 + 可选 `agents` + 0–3 张决策卡（0 张即状态-only），全量校验、单事务 |
| `cs decisions --project <id> [--status open\|decided\|deferred\|all] [--since <iso>]` | 项目会话查询决策结果 |
| `cs today [--peek]` | 组合视图 + 今日 attention + 下一批；每个项目含 `goal/current_work/agents/agents_running/reported_at`；`--peek` 只读，不写 batches/attention/events |
| `cs next [--peek]` | 规划/复用下一批决策卡（1–3 张、只装一个项目）；`--peek` 只读规划 |
| `cs due [--json]` | 只读提醒状态：窗口、当前批卡片数、open/P0、审计、should_notify、notify_key |
| `cs notify [--dry-run] [--force] [--json]` | 到点提醒：去重后发 macOS 通知；`--dry-run` 只输出文案；不决策、不执行默认动作 |
| `cs serve [--port 8765] [--open]` | 在 `127.0.0.1` 启动本地 cockpit（见上） |
| `cs decide <decision-id> <option-id> [--note]` | 记录人工决策 |
| `cs defer <decision-id> --until <iso> [--reason]` | 延期，到期后重新进入候选 |
| `cs focus <90m\|2h\|off>` | focus 窗口内只规划 P0 |
| `cs audit [--close] [--note]` | 日终审计；`--close` 落库，重复 close 报错 |
| `cs doctor` | 校验不变量；有错误退出码 2 |
| `cs export [--out <path>] [--compact]` | 导出 JSON 快照到文件或 stdout |
| `cs demo reset` | 删除所有 `is_demo=1` 行；events 保留 |

全局参数 `--db <path>` 和 `--json` 可放在子命令前后。所有失败输出 `error: ...` 到 stderr；`--json` 时输出 `{"ok":false,"error":"..."}`。退出码：`0` 成功、`1` 用户/校验错误、`2` doctor 发现错误。

## 项目生命周期与 WIP

- `status` 取值 `active` / `paused` / `queued` / `archived`；只有 `active` 项目参与 WIP 计数和批次规划。
- WIP 只统计 `is_demo=0 AND status='active'` 的项目；L1 上限只统计 `is_demo=0 AND status='active' AND autonomy_level='L1'`。demo 项目不占名额，也不阻塞真实项目。
- 把项目变成 active（`add`、`update --status active`、`resume`）时检查上限并拒绝第 4 个 active real / 第 2 个 active real L1；`paused`/`queued` 不占 active 名额。
- `pause` / `resume` 幂等；`resume` 在已达上限时拒绝，需先 pause/archive 一个 active 项目。
- paused/queued/archived 项目的 open decisions 保留在库中，但不进入 `today`/`next`；`resume` 后重新成为候选。
- `doctor` 按 active-only 统计上限；inactive 项目仍有 open decisions 时给 warning，不阻断。

## `cs report` 示例

```json
{
  "project_id": "demo-c",
  "status": "running",
  "summary": "迁移脚本已就绪；等待批准",
  "current_work": "订单表迁移",
  "next_human_action": "批准迁移窗口",
  "agents": [
    {"role": "backend", "status": "running", "task": "订单表迁移"},
    {"role": "architect", "status": "idle", "task": null}
  ],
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
        "rationale": "dry-run 通过；回滚已演练",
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
      "display": {"time_to_decide_minutes": 4, "context": "周六 02:00 执行；dry-run 通过。"}
    }
  ]
}
```

校验要点：一次 0–3 张（0 张只更新项目状态）；`summary` 非空；ID 形如 `D-...` 且全局唯一（open 可更新，decided/deferred 不可覆盖）；options ≥ 2 且 id 唯一；recommendation/default 必须指向合法 option；`recommendation.rationale` 非空、`confidence` 为 0–100；`default_action.execute_at` 非空且为合法 ISO 8601；evidence 非空且每项含 `type/ref/summary/verified`；P0/P1 必须有 deadline；R3 的 `default_action.requires_human` 必须为 `true`。`agents` 可选，最多 20 条；每条 `role` 非空、`status` ∈ `running|idle|blocked`、`task` 可选。所有写入在一个事务内，任一卡失败整次不落库；`--dry-run` 只校验不写。

响应：

```json
{"ok": true, "accepted": ["D-DEMO-002"], "updated": [], "warnings": []}
```

`--dry-run` 返回 `{"ok":true,"would_accept":[...],"warnings":[...]}`。

## Agent 驱动上报（M2，`cs checkpoint` / `cs agent`）

日常检查点不再需要写 JSON 文件：`cs checkpoint` 用 flags 更新 `state.status/summary/current_work/next_human_action/agents/reported_at`，**不创建 decision、不写 attention**。需要人拍板时仍用 `cs report` 的决策卡，两者可以在同一 checkpoint 先后调用。

```bash
# 任务开始/完成
cs checkpoint --project <id> --status running --summary "实现中" \
  --current-work "订单查询接口" --next-human-action "无" \
  --agent backend=running:接口实现 --agent architect=idle --json

# 阻塞/需要决策：可先 checkpoint 状态，再用 cs report 上报决策卡
cs checkpoint --project <id> --status blocked --summary "等待批准契约" --json

# 任务完成：清空 agents，避免残留“运行中”
cs checkpoint --project <id> --status done --summary "已验收" --clear-agents --json

# 子 agent 生命周期（不改 reported_at）
cs agent start --project <id> --role backend --task "接口实现" --json
cs agent finish --project <id> --role backend --json
cs agent list --project <id> --json
```

规则：

- `--status` ∈ `running|waiting|blocked|done`；`--summary` 非空。
- `--agent role=status[:task]`：`status` ∈ `running|idle|blocked`；task 可空，含冒号时保留剩余部分；同一 role 重复时后者覆盖；最多 20 个。
- `--clear-agents` 与 `--agent` 互斥；未提供 `--agent` 且未 clear 时保留旧 agents；提供 `--agent` 时整体替换。
- `--current-work` / `--next-human-action` 缺省写 `null`（与 `cs report` 一致）。
- 失败（项目不存在、非法 status/role/格式、>20、互斥）exit 1，不写库。
- `cs agent start` upsert 为 `running/task`，最多 20 个；`finish` 不存在时幂等 noop；`list` 只读。agent 活动只改 `state.agents` 与 `updated_at`，不改 `reported_at`。
- `cs doctor` 新增：`state.status=done` 且仍有 running agent → warning；`reported_at` 超过 24h → warning；agents >20 → error；同一 role 重复 → error。

### 项目详情字段（`cs today --json`）

`today` / `today --peek` / `/api/today` 的每个 project 除原有字段外还包含：

| 字段 | 来源 | 缺失时 |
|---|---|---|
| `goal` | `projects.goal` | —（项目必有） |
| `current_work` | `state_json.current_work` | `null` |
| `agents` | `state_json.agents` | `[]` |
| `agents_running` | `agents` 中 `status=running` 的数量 | `0` |
| `reported_at` | `state_json.reported_at`（最近一次 `cs report` / `cs checkpoint`） | `null` |

`agents` 的更新语义：`cs report` JSON 里**有该字段**就整体替换（`[]` 表示清空），**缺省**则保留；`cs checkpoint` 提供 `--agent` 时整体替换、`--clear-agents` 写 `[]`、两者都缺省时保留；`cs agent start/finish` 按 role 增量维护。任务完成 checkpoint 应主动清空 agents，避免残留“运行中”。这些数据全部来自 CLI，没有 schema 变更，也不自动探测进程。

## 批次规划

候选：所属项目 `status='active'` 的 `open` 决策 + 已到期的 `deferred` 决策。排序：priority（P0 最高）→ deadline 最早（无 deadline 靠后）→ cost_of_delay（high 优先）→ created_at 最早。

取排第一的项目，再取该项目的卡片，最多 `max_cards_per_window`（3）张；一批只装一个项目。`focus_until > now` 时只考虑 P0。没有候选返回 `{"ok":true,"quiet":true,"message":"No decisions; protect the time."}`。有候选时按 `date + 下一个窗口` upsert 一条 `planned` 批次，同窗口的 planned 批次会复用。

批次连续性：`today` / `next` 先恢复进行中的批次，返回它的剩余 `open`/`deferred` 卡和真实 batch id；只有没有进行中批次时才规划新批。选择规则确定：`active` 优先于 `planned`；同状态下按 `date`、`window`、`id` 降序取最新。一张卡只归属于 `decisions.batch_id` 指向的批次，因此旧 planned 行不会把旧卡带回页面。focus 生效时，含非 P0 卡的批次不再算当前批，由 planner 重建。`--peek` 使用同一选择规则但全程只读；非 peek 复用当前批时只回写归属、清理重复 planned 行，不新建批次。

批次里每张卡会回写 `decisions.batch_id`。跨窗口重新规划时，卡会从其它 planned 批的 `decision_ids_json` 中移除；空掉的旧批标为 `skipped`。`decide`/`defer` 只按卡片当前 `batch_id` 结算窗口，一次人工操作最多消耗 1 个注意力窗口。

## 数据与 git 策略

- 数据库在 `data/`，**不进 git**；`.gitignore` 覆盖 `/target/`、`/data/`、`*.db*`、`.DS_Store`。
- `Cargo.lock`、`migrations/`、`tests/`、`snapshots/` 的导出示例进 git。
- 历史与跨机备份依赖 `cs export` 快照（JSON），SQLite 本身是本地单用户状态。
- 时间统一 ISO 8601 带 `+08:00`；JSON 列写入前由 serde 校验。

## 测试

```bash
cargo test
cargo build --release
```

- 单元测试：planner 排序/窗口/focus、due 窗口分类（before/decision/audit/after）、report 校验、checkpoint/agent 参数解析、ID 生成、attention 预算。
- 集成测试 `tests/cli.rs`：`CARGO_BIN_EXE_cs` + `tempfile`，覆盖 init/demo、project、report（含事务与 dry-run）、checkpoint（状态/agents/clear/重复 role/任务含冒号/非法/>20）、agent start/finish/list（含幂等与 20 上限）、next/today（含 `--peek` 只读）、decide/defer/focus、audit、doctor（构造 >1 L1、R3 自动默认、4 张批、done+running、过期上报、agents 损坏）、export、demo reset、`PORTFOLIO_DB`、due 只读与窗口、notify quiet/dry-run/去重/force。
- cockpit 测试：临时 DB + 随机端口启动 `cs serve`，覆盖 HTML/JSON、`/api/due` 只读、CSRF 403、错误 Host 403、R3 400/200、decide/defer/audit close、空项目状态。
- 提醒测试用 `PORTFOLIO_NOW`（ISO 8601）固定时钟、`CS_NOTIFY_OSASCRIPT=/usr/bin/true` 替代真实通知；两者都只用于测试/排查，未设置时走真实时钟与 `osascript`。

## v0 非目标

- 不调用 LLM；`/portfolio` skill 只通过 `cs --json` 读写。
- 不自动分派、不自动执行默认动作；提醒由 M1 的 `cs notify` 提供，但只提醒，不决策、不执行。
- 不做多用户、登录、HTTPS、云同步；`cs serve` 仅本机 `127.0.0.1` 单用户。
- 不接真实项目，先用 demo 数据验证决策/批次流程；不设每日批次硬上限。

## 相关

- `/portfolio` Claude Code skill 已包含在 [agents-guild](https://github.com/HiCooper/agents-guild) 的 `skills/portfolio/`
- 本地 cockpit：`cs serve`
- V1 路线图：[ROADMAP.md](ROADMAP.md)

## License

MIT. See [LICENSE](LICENSE).
