# portfolio — `cs` CLI (v0)

确定性的「组合状态 + 决策管理 + 审计」命令行工具。Rust + SQLite，单 binary `cs`，不调用 LLM，不做自动执行。

> **船长的定位（M5 v1 已实现）**：会话托管。DSH 会话支持 L1 观察 / L2 低风险问答；Claude Code 会话通过 hook 接入，L1 只读、L2 代答低风险问题并可按显式工具 allowlist 批准单次权限。`cs` 仍是确定性的状态与决策层。Claude Code 的任意内容写回、计划审批写回仍未实现。

## 架构

```
项目会话 (team-mode)  --cs checkpoint / cs report-->  [cs CLI]  --SQLite-->  [cs today/next --json]  -->  Warp / DSH
                                         ^
                          船长 LLM (/portfolio)  --cs decide / cs defer / cs audit--
```

- `cs` 负责状态、校验、批次规划、渲染和审计，是唯一事实源。
- 项目会话在检查点用 `cs checkpoint` 上报状态/当前工作/运行的智能体；需要人拍板时用 `cs report` 附带 0–3 张决策卡，再用 `cs decisions` 取人类结果。
- V1.1 每张决策卡带 `class`；已决策卡可用 `cs outcome` 记录结果，用 `cs calibration` 按类别/置信度校准准确率与推翻率。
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
cs outcome D-DEMO-003 --status success --evidence "上线后无重试风暴" --correct yes
cs calibration --json
cs defer D-DEMO-001 --until 2026-12-13T10:00:00+08:00 --reason "等压测复测"
cs focus 2h
cs audit --close --note "demo 走查"
cs doctor
cs export --out snapshots/demo.json
cs demo reset
```

## DSH 插件（日常入口）

`dsh-plugin/` 是 `@local/portfolio`，把“现在该推进什么”嵌进 DSH Web：

- 左侧导航新增“船长”菜单；点击后主内容区展示船长页面，不是底部条或弹窗。
- 页面：待决策/已决策/到期/当前批概览；当前批 / 全部待决策 / 历史；非当前批卡也能打开、拍板、延期；R3 二次确认。
- 数据通过 Host `POST /api/portfolio` 调 `cs`（`today --peek` / `backlog` / `decide` / `defer`），不依赖 `cs serve` 或 8765。
- 历史显示 outcome 与 `task` / `PR` / `commit` / links；没有证据不写，不自动执行。
- 自动发现 DSH 中 `pendingInput` 为 approval/question/other 的会话：页面列出「需要你处理的会话」，侧栏船长图标带红点；点击打开原会话。发现层不读会话正文、不写 `cs`。
- 会话托管（Custody 页签）：attach / release DSH 会话；L1 只提醒，L2 用该会话自己的模型路由自动回答低风险提问，审批默认升级；每次回答/升级写入 `~/.dsh/portfolio/custody-log.jsonl`；升级时发 macOS 通知（按会话/类型 5 分钟去重，可在 Custody 行关闭）。托管注册表在 `~/.dsh/portfolio/custody.json`（`PORTFOLIO_CUSTODY_FILE` 可覆盖）。
- Claude Code 接入：`scripts/install-claude-hooks.mjs` 安装 PermissionRequest / AskUserQuestion / ExitPlanMode / Stop 等 hook，事件写入 `~/.dsh/portfolio/claude-events.jsonl`；DSH「Claude Code」页签展示并可 attach。L1 只读；L2 通过本地 broker（`~/.dsh/portfolio/captain.sock`）代答低风险问题，并只对 custody 条目显式 `auto_approve_tools` 中的工具批准单次权限。计划审批仍只通知。

安装到 DSH web profile（本地 link，重启 DSH 后生效）：

```bash
dsh plugin --profile web add link:$(pwd)/dsh-plugin
# 确认 ~/.dsh/profiles/web/package.json 的 dsh.profile.bundles 含 "@local/portfolio"
```

`CS_BIN` 可指定 `cs` 二进制；`PORTFOLIO_DB` 可指向测试库。插件不自动打开工作区、不自动拍板。

## 本地 cockpit（`cs serve`，走查/备用）

> 日常优先用 DSH 插件；独立 cockpit 保留为本地走查和没有 DSH 时的备用界面，M3 不再扩展它。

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

## 提醒（V1.1，决策驱动：`cs due` / `cs notify`）

```bash
cs due                       # 一行摘要
cs due --json                # lead_hours、due/overdue/P0/审计、should_notify、notify_key
cs notify --dry-run --json   # 查看将要发送的标题/正文/key，不发送、不写状态
cs notify                    # 有逾期/临期/P0/审计到期且本 key 未提醒过才发 macOS 通知
cs notify --force            # 同一 notify_key 强制重发
```

- 提醒只统计 `active` 项目下的 `open` 决策。`lead_hours` 读 `config.due_lead_hours`（缺省 4，限制 0..=72）。
- `due_decisions`：`deadline <= now + lead_hours`（含已逾期）；`overdue`：`deadline < now`；`p0`：所有 open P0（不要求 deadline）；`audit_due`：审计 touchpoint 已过且当天无 audit 记录。
- `should_notify = audit_due || p0 > 0 || due_decisions > 0`。不再要求落在某个固定窗口；`window`/`window_kind`/`next_window` 仅保留兼容，不参与判断。
- `reason` 优先级：审计 → P0 → 逾期 → 临期。`notify_key` 形如 `2026-12-13:overdue:8f3a1c2d`，对排序后的 due/P0 ID 集合 + audit flag + kind 做稳定 FNV-1a；集合不变 key 不变，集合变化 key 变化。
- `cs notify` 先调用 `due`：`should_notify=false` 输出 `quiet`；同一 `notify_key` 已发送过则跳过；`--dry-run` 不发送也不写状态；只有发送成功后才把 key 写入 meta `notify.last_key`，失败可重试。
- macOS 通过 `osascript` 发中文通知（标题「组合驾驶舱」）；非 macOS 或缺少 `osascript` 只输出说明并以 0 退出。文案体现真实原因（如「组合有 1 个逾期、2 个 4 小时内到期决策」），只提示去 cockpit 处理，不包含“已自动决策/已执行”，也不会执行任何默认动作。
- 非交互检查：`GET /api/due`（`cs serve`）等价 `cs due --json`，供 Warp/DSH badge 轮询。
- `cs due` 只读：不写 batches / attention / events / meta。

### launchd 定时提醒（手动安装）

```bash
scripts/install-reminders.sh     # 生成并加载 launchd agent
scripts/uninstall-reminders.sh   # 卸载并删除 plist
```

- 安装脚本优先使用 `command -v cs`，否则回退 `~/Projects/portfolio/target/release/cs`；plist 写入 cs 绝对路径。
- 五个时间点 09:30 / 11:30 / 14:00 / 16:00 / 17:30 各调用一次 `cs notify`；这只是可选的轮询基础设施，是否提醒由决策 deadline/逾期/P0/审计决定，固定时间不再代表配额。日志在 `~/Library/Logs/portfolio-reminders.log`。
- 脚本不会自动运行；需要你自己执行。卸载不会删除 `cs` 或数据库。
- 测试/排查可用 `PORTFOLIO_REMINDERS_NO_LOAD=1 scripts/install-reminders.sh` 只生成 plist（再用 `plutil -lint` 校验）。

## 命令

| 命令 | 说明 |
|---|---|
| `cs init [--demo]` | 建库并执行待应用 migration（新库 001→002→003）；`--demo` 种子 3 个 demo 项目（A L3 / B L2 / C L1）与带 class 的 3 张卡 |
| `cs project add --id --name --goal [--phase] [--autonomy] [--workspace] [--file]` | 新增项目；`--file` 可补 `phase`/`autonomy`（也接受 `autonomy_level` 别名）以及 `workspace/non_goals/risk_caps/envelope/state/...`；workspace 必须已存在的绝对目录；status=active 时检查 WIP/L1 上限 |
| `cs project update <id> [--name] [--goal] [--phase] [--autonomy] [--status] [--workspace] [--file]` | 修改项目；id 不可改；`--file` 可合并 `name/goal/phase/autonomy/status/workspace/non_goals/risk_caps/envelope/attention/state/metrics/memory`，flag 覆盖 file；workspace 缺省保留，`--workspace ""` 或文件 `"workspace": null` 清空；无变更报错；写 `project.update` event |
| `cs project pause <id>` / `cs project resume <id>` | 暂停 / 恢复为 active；幂等；resume 检查 3 个 active real 与 L1 上限 |
| `cs project list` / `cs project show <id>` | 项目列表 / 详情 |
| `cs checkpoint --project <id> --status <running\|waiting\|blocked\|done> --summary <text> [--current-work <text>] [--next-human-action <text>] [--agent role=status[:task]]... [--clear-agents]` | 轻量检查点：只更新项目状态/agents，不创建 decision；`--agent` 最多 20 个、重复 role 后者覆盖、缺省保留旧值 |
| `cs agent start --project <id> --role <role> [--task <text>]` | 标记 role 为 running（upsert），不改 `reported_at` |
| `cs agent finish --project <id> --role <role>` | 移除 role；不存在时幂等 noop |
| `cs agent list --project <id>` | 输出项目当前 agents |
| `cs report --project <id> --file <path\|-> [--dry-run]` | 上报项目状态 + 可选 `agents` + 0–3 张决策卡（0 张即状态-only），全量校验、单事务 |
| `cs decisions --project <id> [--status open\|decided\|deferred\|all] [--since <iso>]` | 项目会话查询决策结果；含 `class` 与 `outcome` |
| `cs outcome <decision-id> --status success\|failure\|partial\|reverted --evidence <text> [--correct yes\|no\|unknown] [--note <text>] [--task <ref>] [--pr <url>] [--commit <sha>] [--link <url>...]` | 对已决策卡记录结果；`artifacts` 记录 task/PR/commit/links（`--link` 可重复，最多 20）；覆盖最新结果并写 `outcome` event；open 卡报错 |
| `cs backlog [--project <id>] [--limit <n>] [--json]` | 只读：全部 open+deferred（active 项目，不截断）+ 历史 decided/expired/cancelled（非 archived，默认 20，limit 1..=100）；带出 project_name/status/workspace 与 outcome |
| `cs open <project-id> [--exec] [--json]` | 无 workspace 报错；默认打印 `cd '<workspace>' && dsh web`；`--exec` 在 workspace 中以 `dsh web` 启动并立即返回（`CS_DSH_BIN` 可覆盖二进制，测试用） |
| `cs today [--peek]` | 组合视图 + 今日 attention + 下一批；每个项目含 `goal/current_work/agents/agents_running/reported_at`；`--peek` 只读，不写 batches/attention/events |
| `cs next [--peek]` | 规划/复用下一批决策卡（1–3 张、只装一个项目）；`--peek` 只读规划 |
| `cs calibration [--project <id>] [--json]` | 只读校准：overall / classes / confidence_buckets 的 decided、outcome 分布、accuracy、override_rate |
| `cs due [--json]` | 只读提醒状态：lead_hours、due/overdue/P0、审计、should_notify、notify_key；窗口字段仅兼容 |
| `cs notify [--dry-run] [--force] [--json]` | 决策驱动提醒：逾期/临期/P0/审计到期才发；按稳定 key 去重；`--dry-run` 只输出文案；不决策、不执行默认动作 |
| `cs serve [--port 8765] [--open]` | 在 `127.0.0.1` 启动本地 cockpit（见上） |
| `cs decide <decision-id> <option-id> [--note]` | 记录人工决策 |
| `cs defer <decision-id> --until <iso> [--reason]` | 延期，到期后重新进入候选 |
| `cs focus <90m\|2h\|off>` | focus 窗口内只规划 P0 |
| `cs audit [--close] [--note]` | 日终审计；`--close` 落库，重复 close 报错 |
| `cs doctor` | 校验不变量；有错误退出码 2；不再把 `windows_used > decision_windows` 当 warning |
| `cs export [--out <path>] [--compact]` | 导出 JSON 快照到文件或 stdout |
| `cs demo reset` | 删除所有 `is_demo=1` 行；events 保留 |

全局参数 `--db <path>` 和 `--json` 可放在子命令前后。所有失败输出 `error: ...` 到 stderr；`--json` 时输出 `{"ok":false,"error":"..."}`。退出码：`0` 成功、`1` 用户/校验错误、`2` doctor 发现错误。

人类输出（不带 `--json`）以决策队列为主，不展示固定窗口/预算配额：

```text
$ cs today
Portfolio 2026-12-13
queue: 5 open · 2 decided today
projects:
  ...
next batch B-20261213-01 (demo-c)

$ cs due
due 2026-12-13 · open 5 · due 2 (overdue 0) · P0 0 · audit none · notify: 有 2 个 4 小时内到期

$ cs next
Next batch B-20261213-01 (demo-c)
```

## 项目生命周期与 WIP

- `status` 取值 `active` / `paused` / `queued` / `archived`；只有 `active` 项目参与 WIP 计数和批次规划。
- WIP 只统计 `is_demo=0 AND status='active'` 的项目；L1 上限只统计 `is_demo=0 AND status='active' AND autonomy_level='L1'`。demo 项目不占名额，也不阻塞真实项目。
- 把项目变成 active（`add`、`update --status active`、`resume`）时检查上限并拒绝第 4 个 active real / 第 2 个 active real L1；`paused`/`queued` 不占 active 名额。
- `pause` / `resume` 幂等；`resume` 在已达上限时拒绝，需先 pause/archive 一个 active 项目。
- paused/queued/archived 项目的 open decisions 保留在库中，但不进入 `today`/`next`；`resume` 后重新成为候选。
- `doctor` 按 active-only 统计上限；inactive 项目仍有 open decisions 时给 warning，不阻断。
- `attention.windows_used` / `cards_used` 仍作为节律指标输出，但不再有每日配额：`doctor` 不因 `windows_used > decision_windows` 报 warning，任何命令也不以“窗口/批次用完”拒绝决策。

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
      "class": "production",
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

校验要点：一次 0–3 张（0 张只更新项目状态）；`summary` 非空；`class` 可选（插入缺省 `general`，更新已有卡缺省保留原值、显式值覆盖，非法值整单拒绝）；ID 形如 `D-...` 且全局唯一（open 可更新，decided/deferred 不可覆盖）；options ≥ 2 且 id 唯一；recommendation/default 必须指向合法 option；`recommendation.rationale` 非空、`confidence` 为 0–100；`default_action.execute_at` 非空且为合法 ISO 8601；evidence 非空且每项含 `type/ref/summary/verified`；P0/P1 必须有 deadline；R3 的 `default_action.requires_human` 必须为 `true`。`agents` 可选，最多 20 条；每条 `role` 非空、`status` ∈ `running|idle|blocked`、`task` 可选。所有写入在一个事务内，任一卡失败整次不落库；`--dry-run` 只校验不写。

响应：

```json
{"ok": true, "accepted": ["D-DEMO-002"], "updated": [], "warnings": []}
```

`--dry-run` 返回 `{"ok":true,"would_accept":[...],"warnings":[...]}`。

## 决策质量（V1.1：class / outcome / calibration）

### `class`

允许值：`general`、`local_code`、`tests_docs`、`dep_patch`、`dev_config`、`architecture`、`schema`、`external`、`production`。`cs report` 插入新卡时缺省写 `general`；更新已有 open 卡时缺省**保留原 class**，显式值才覆盖；非法值在 `validate_decision` 阶段拒绝，整次 report 不落库。`cs today`、`cs next`、`cs decisions`、`cs export` 都带出 `class`。含义用于后续渐进授权，本阶段不自动执行。

Schema migration 002 增加 `decisions.class`（NOT NULL DEFAULT `general`）与 `decisions.outcome_json`；migration 003 增加 `projects.workspace`。`cs init` 和任意 `cs` 命令打开旧库时都会按版本逐条应用待迁移脚本；`schema_version` 1→2→3，旧行自动得到 `class='general'`、`outcome_json=NULL`、`workspace=NULL`。每个迁移在独立事务内执行，版本号守护，只能应用一次。

### `cs outcome`

```bash
cs outcome D-xxx --status success --evidence "CI 通过，回滚演练完成" --correct yes
cs outcome D-xxx --status reverted --evidence "灰度回滚" --correct no --note "改回旧方案"
```

- 只允许 `status='decided'` 的卡；open/deferred/expired/cancelled 返回错误且不写。
- `--evidence` 必填且 trim 非空；`--correct` 缺省 `unknown`，只接受 `yes|no|unknown`。
- 同一张卡可重复记录（如 success→reverted），覆盖 `decisions.outcome_json` 并写 `event type=outcome`，全部在一个事务内。
- `outcome_json` 含 `status/recorded_at/evidence/recommendation_correct/correctness_source/note/option_id/recommended_option_id/human_override/auto_applied`。`human_override` 在“人工选择 ≠ 推荐选项”时为 true；任一侧缺失为 null。`auto_applied` 固定 false（V1.1 不自动执行）。

### `cs calibration`

统计所有 `status='decided'` 的决策（`--project` 可过滤），历史累计。输出 `overall`、`classes`（按 class 字典序）、`confidence_buckets`（固定顺序 `0-59`、`60-79`、`80-100`、`unknown`）。

每个分组包含：`decided`、`with_outcome`、`success/failure/partial/reverted`、`correct/incorrect/unknown`、`accuracy`、`override_rate`、`rework_rate`、`auto_applied`。

- `accuracy = correct / (correct + incorrect)`；分母为 0 时是 `null`，不是 0。
- `override_rate = human_override=true / 有 non-null human_override 的 outcome`；分母为 0 时 `null`。
- `rework_rate = reverted / with_outcome`；分母为 0 时 `null`。
- 比率保留 3 位小数；人类输出用百分比。
- `GET /api/calibration[?project=<id>]` 返回同一 JSON，只读、无 CSRF 要求。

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
| `workspace` | `projects.workspace`（canonicalize 后的绝对路径） | `null` |
| `current_work` | `state_json.current_work` | `null` |
| `agents` | `state_json.agents` | `[]` |
| `agents_running` | `agents` 中 `status=running` 的数量 | `0` |
| `reported_at` | `state_json.reported_at`（最近一次 `cs report` / `cs checkpoint`） | `null` |

`agents` 的更新语义：`cs report` JSON 里**有该字段**就整体替换（`[]` 表示清空），**缺省**则保留；`cs checkpoint` 提供 `--agent` 时整体替换、`--clear-agents` 写 `[]`、两者都缺省时保留；`cs agent start/finish` 按 role 增量维护。任务完成 checkpoint 应主动清空 agents，避免残留“运行中”。这些数据全部来自 CLI，没有 schema 变更，也不自动探测进程。

## 真实项目闭环（M3：workspace / open / backlog / artifacts）

Migration 003 增加 `projects.workspace TEXT NULL`。迁移器按版本逐条应用：旧库在 `init` 或任意 `cs` 命令打开时 1→2→3；每个脚本在事务内执行并由 `meta.schema_version` 守护，重复执行是 no-op。旧项目 `workspace=NULL`。

### workspace

```bash
cs project add --id p1 --name "试点" --goal "完成首个闭环" --workspace /abs/path/repo
cs project update p1 --workspace /abs/path/other     # 设置/更换
cs project update p1 --workspace ""                  # 清空
```

- 只接受绝对路径、已存在、`is_dir`；否则整次拒绝且不写库。存的是 `canonicalize` 后的真实目录。
- 不自动创建目录、不 `git init`、不写项目文件。
- JSON 文件同样接受 `"workspace": "/abs/path"`；`project update --file` 里 `"workspace": null` 清空，字段缺省保留。
- `project list/show`、`today.projects[]`、`export` 都带出 `workspace`（null 表示未配置）。

### `cs open`

```bash
cs open p1          # 输出: cd '/abs/path/repo' && dsh web
cs open p1 --exec   # 在 workspace 内启动 dsh web 后立即返回
```

JSON 形状：

```json
{"ok":true,"project_id":"p1","workspace":"/abs/path/repo",
 "command":"cd '/abs/path/repo' && dsh web","executed":false}
```

`--exec` 额外返回 `"executed":true,"pid":123`；子进程 stdout/stderr/stdin 均脱离，不等待、不杀进程。路径中的单引号按 POSIX 规则转义（`'` → `'\''`）。`CS_DSH_BIN` 可覆盖二进制（测试 seam）；找不到 executable 报错。

### `cs backlog` / `GET /api/backlog`

- `open`：`status IN ('open','deferred')` 且项目 `active`，全量不截断；排序 priority P0..P3 → deadline（null 最后；deferred 用延期时间）→ created_at 升序。
- `history`：`status IN ('decided','expired','cancelled')` 且项目非 `archived`；按 `decided.decided_at` 倒序，缺失用 `updated_at`；默认 20，`--limit` 1..=100。
- 每条决策是完整 decision 字段，再加 `project_name` / `project_status` / `workspace`。
- `counts`：`open` 只计 open，`deferred` 只计 deferred，`history` 为 limit 前总数，`returned_history` 为数组长度。
- 只读：不写 batches/attention/events/meta。`GET /api/backlog?project=&limit=` 语义相同，非法 project/limit 返回 400。

### outcome artifacts

```bash
cs outcome D-xxx --status success --evidence "CI 通过" \
  --task T-123 --pr https://example.test/pr/9 --commit abc123 \
  --link https://example.test/log --link https://example.test/trace
```

`outcome_json` 增加 `artifacts: {task, pr, commit, links}`；字符串 trim 后为空写 `null`，`--link` 最多 20 条，新写入始终带 `artifacts` 对象。旧 outcome 没有 `artifacts` 时原样读取（字段缺省），`cs decisions` / `cs backlog` 原样带出 `outcome`。calibration 语义不变。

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
- 集成测试 `tests/cli.rs`：`CARGO_BIN_EXE_cs` + `tempfile`，覆盖 init/demo（含 demo class）、project（含 workspace add/update/清空/非法路径）、report（含事务与 dry-run、class 缺省/非法）、checkpoint（状态/agents/clear/重复 role/任务含冒号/非法/>20）、agent start/finish/list（含幂等与 20 上限）、next/today（含 `--peek` 只读）、decide/defer/focus、outcome（open 报错、覆盖更新、override、event、artifacts、旧 outcome 兼容）、calibration（overall/classes/buckets、accuracy=null）、migration 001→002→003 自动升级与幂等、backlog（open/deferred/history/排序/filter/limit/只读）、open（打印/转义/exec stub cwd 与 web 参数/不阻塞）、audit、doctor（构造 >1 L1、R3 自动默认、4 张批、done+running、过期上报、agents 损坏、窗口超额不再 warning）、export、demo reset、`PORTFOLIO_DB`、due 决策驱动与稳定 key、notify quiet/dry-run/去重/force。
- cockpit 测试：临时 DB + 随机端口启动 `cs serve`，覆盖 HTML/JSON、`/api/due` 只读、`/api/calibration` 只读与 project 过滤、`/api/backlog` 只读/过滤/非法参数 400、CSRF 403、错误 Host 403、R3 400/200、decide/defer/audit close、空项目状态。当前 110 tests（31 单元 + 79 集成）。
- 提醒测试用 `PORTFOLIO_NOW`（ISO 8601）固定时钟、`CS_NOTIFY_OSASCRIPT=/usr/bin/true` 替代真实通知；两者都只用于测试/排查，未设置时走真实时钟与 `osascript`。

## v0 非目标

- 不调用 LLM；`/portfolio` skill 只通过 `cs --json` 读写。
- 不自动分派、不自动执行默认动作；提醒由 M1 的 `cs notify` 提供，但只提醒，不决策、不执行。
- 不做多用户、登录、HTTPS、云同步；`cs serve` 仅本机 `127.0.0.1` 单用户。
- 不接真实项目，先用 demo 数据验证决策/批次流程；不设每日批次硬上限。
- V1.1 不自动执行 default_action；提醒是异常机制，不是节拍器。

## 相关

- `/portfolio` Claude Code skill 已包含在 [agents-guild](https://github.com/HiCooper/agents-guild) 的 `skills/portfolio/`
- 本地 cockpit：`cs serve`
- V1 路线图：[ROADMAP.md](ROADMAP.md)

## License

MIT. See [LICENSE](LICENSE).
