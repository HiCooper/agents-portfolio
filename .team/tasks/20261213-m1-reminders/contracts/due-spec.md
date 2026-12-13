# M1 Due/Notify Spec（冻结）

## 1. `cs due [--json]`

只读；不写 batches/attention/events/meta。

输出：

```json
{
  "ok": true,
  "now": "2026-12-13T11:35:00+08:00",
  "date": "2026-12-13",
  "window": "11:30",
  "window_kind": "decision",          // before|decision|audit|after
  "next_window": "14:00",
  "next_window_date": "2026-12-13",
  "pending_batch": 2,                 // 当前批剩余卡
  "open_decisions": 4,                // active 项目全部 open
  "p0": 0,
  "audit_due": false,
  "audit_closed": false,
  "should_notify": true,
  "notify_key": "2026-12-13:11:30:decision",
  "reason": "当前批有 2 张决策卡"
}
```

规则：

- 用 `today --peek` 的 current batch（不写库）；`pending_batch` 为其 decisions 数。
- `open_decisions`：active 项目 status=open 的决策总数（不含 deferred 未到期）。
- `p0`：active 项目 open 决策中 priority=P0 的数量。
- 窗口：`config.window_times` 前 `decision_windows` 个是决策窗；最后一个是审计。
  - 当前时间 < 第一窗 → `before`
  - 在第一/二/三/四决策窗之间 → `decision`，window=最近已到的时间
  - ≥ 审计窗 → `audit`
  - `next_window` 为下一个未来窗口；当天没有则明天的第一窗，`next_window_date` 对应。
- `audit_due`：当前 ≥ 审计窗且今日无 audit 行。
- `audit_closed`：今日已有 audit 行。
- `should_notify`：
  - `audit_due && !audit_closed` → true，kind=audit
  - `pending_batch > 0 && window_kind == decision` → true
  - `p0 > 0` → true（即使 quiet/after）
  - 否则 false
- `notify_key`：`<date>:<window>:<decision|audit|p0>`；P0 的 key 用 `p0`。
- `reason` 中文，一句话。
- `--json` 输出；人类输出一行摘要。
- 只读：调用前后 batches/attention/events/meta 不变。

## 2. `cs notify [--dry-run] [--force] [--json]`

- 调用 due。
- `should_notify=false` → 输出 `quiet`，exit 0；不写 meta。
- 去重：meta key `notify.last_key`；与 `notify_key` 相同 → skip（除非 `--force`）。
- `--dry-run`：不写 meta、不调用 osascript；输出将要发的标题/正文/key。
- 发送（macOS）：
  - `osascript -e 'display notification "<body>" with title "组合驾驶舱" sound name "Glass"'`
  - body 示例：`当前批 2 张决策，共 4 个待决策；打开 http://127.0.0.1:8765/`
  - 审计：`今日审计待关闭；打开 http://127.0.0.1:8765/ 处理`
  - P0：`有 1 个 P0 待决策；打开 http://127.0.0.1:8765/`
- 非 macOS / osascript 缺失：输出说明，exit 0，不改 meta。
- 发送成功后才写 `notify.last_key`；失败不写，便于重试。
- 不执行任何决策/默认动作。
- `--json` 输出 `{ok, sent, skipped, reason, notify_key}`。

## 3. `GET /api/due`

- 等价 `cs due --json`；只读；200；错误 500。
- 不加 CSRF（GET 只读）。

## 4. 提醒脚本

`scripts/install-reminders.sh`：

- 找 `cs`：优先 `command -v cs`，否则 `~/Projects/portfolio/target/release/cs`；不存在则报错。
- 生成 `~/Library/LaunchAgents/com.hicooper.portfolio.reminders.plist`：
  - `Label` 同上
  - `ProgramArguments` = [<cs 绝对路径>, "notify"]
  - `StartCalendarInterval` = 09:30/11:30/14:00/16:00/17:30
  - `RunAtLoad` false
  - `StandardOutPath/StandardErrorPath` = `~/Library/Logs/portfolio-reminders.log`
- `launchctl bootout gui/$UID/<label>` 忽略错误；`launchctl bootstrap gui/$UID <plist>`；`launchctl enable gui/$UID/<label>`。
- 打印安装结果与日志路径。

`scripts/uninstall-reminders.sh`：`bootout` + 删 plist；不删 cs/DB。

脚本可执行；`plutil -lint` 通过；不自动安装（用户手动运行）。

## 5. README / ROADMAP

- README：`cs due`、`cs notify`、安装/卸载提醒、`/api/due`、只提醒不决策。
- ROADMAP M1 标为进行中/完成。

## 6. 测试

1. due 窗口判断（before/decision/audit/after）+ next_window（纯函数/注入 now）。
2. due 只读：前后 counts 不变。
3. pending/open/p0/audit_due/should_notify 组合。
4. notify dry-run 不写 meta；should_notify=false quiet。
5. notify 去重与 force：mock 发送或注入 dry-run；meta 只写一次。
6. `/api/due` 200。
7. install plist 生成 + plutil（脚本测试可选，手动验收）。
8. 原有 71 tests 全绿。

## 7. 非目标

- 不自动决策/不执行默认动作
- 不做通知中心/历史/远程
- 不改 schema
