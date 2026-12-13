# Backend handoff — 20261213-m1-reminders

## 结论

done。M1 提醒层按 `contracts/due-spec.md` 实现完毕；契约无变更，未改 schema，未 commit，未安装 launchd。

## 产出

- `src/commands/due.rs`（新增）：只读 due 计算；纯函数 `window_slot`（before/decision/audit/after + next_window/date）。
- `src/commands/notify.rs`（新增）：调用 due；quiet / dry-run / meta 去重 / force / osascript 发送。
- `src/cli.rs`、`src/commands/mod.rs`：新增 `cs due`、`cs notify [--dry-run] [--force]` 子命令。
- `src/commands/serve.rs`：新增只读 `GET /api/due`（等价 `cs due --json`）。
- `src/db.rs`：`now()` 支持 `PORTFOLIO_NOW`（RFC 3339）注入，仅测试/排查用；未设置走真实时钟。
- `src/render.rs`：`due` 人类可读一行摘要。
- `scripts/install-reminders.sh`、`scripts/uninstall-reminders.sh`（新增，可执行）：launchd 5 窗口 09:30/11:30/14:00/16:00/17:30 调用 `cs notify`；plist 用 cs 绝对路径；手动安装。
- `README.md`、`ROADMAP.md`：M1 用法、命令表、API、测试说明；M1 标记已完成。
- `tests/cli.rs`：新增 due 只读/窗口组合、notify quiet/dry-run/去重/force、`/api/due` 200 只读测试。
- 去重状态仅写 meta `notify.last_key`；无 schema 变更。

## 证据

```
$ cargo test
unittests src/main.rs: 30 passed; 0 failed
tests/cli.rs:          52 passed; 0 failed
（共 82 tests；原有 71 tests 全部保留通过）

$ cargo clippy --all-targets -- -D warnings
Finished `dev` profile ... （无警告）

$ cargo build --release
Finished `release` profile [optimized] ...

$ HOME=$(mktemp -d) PORTFOLIO_REMINDERS_NO_LOAD=1 scripts/install-reminders.sh
wrote .../com.hicooper.portfolio.reminders.plist (skipped launchctl)
$ plutil -lint .../com.hicooper.portfolio.reminders.plist
...: OK

$ PORTFOLIO_NOW=2026-12-13T11:35:00+08:00 cs --db <tmp> due
due 2026-12-13 window 11:30 (decision); pending 2; open 3; p0 0; audit no;
next 14:00 2026-12-13; notify: 当前批有 2 张决策卡

$ PORTFOLIO_NOW=...11:35... CS_NOTIFY_OSASCRIPT=/nonexistent cs notify --dry-run --json
{"dry_run":true,"sent":false,"notify_key":"2026-12-13:11:30:decision",
 "title":"组合驾驶舱","body":"当前批 2 张决策，共 3 个待决策；打开 http://127.0.0.1:8765/"}
（meta 无 notify.last_key）

$ PORTFOLIO_NOW=...18:00... cs due --json      # 无 audit 行
window_kind=audit, audit_due=true, should_notify=true, key=2026-12-13:17:30:audit
$ cs audit --close && cs due --json
window_kind=after, audit_closed=true, audit_due=false, should_notify=false
# P0 在 after 仍 should_notify=true，key=...:17:30:p0
```

`GET /api/due`：`serve_due_endpoint_is_read_only` 断言 200、`ok=true`、前后 batches/attention/events/meta 计数不变。

## 契约变更

无。按冻结 spec 实现；`window_kind=after` 的触发条件为「已过审计窗且今日 audit 已关闭」（spec 只列枚举，这是唯一能到达 after 的读法），已在 README 写明。

## 未决与风险

- 真实通知只在本机 macOS 验证过 dry-run 后手工触发过一次；自动化测试用 `CS_NOTIFY_OSASCRIPT=/usr/bin/true` 替代，不产生真实通知。
- launchd 未实际安装（按约束）；安装脚本只生成 plist 并 lint，launchctl 分支未在真实会话执行。
- 通知 URL 固定 `http://127.0.0.1:8765/`，与 spec 一致；若改端口需同步文案。
- P0 与审计同时到期时 key 取 `audit`（审计优先），P0 仍会在 `should_notify`/reason 链中体现在下一窗口或 force。

## 知识候选

1. 测试时用环境变量注入时钟（`PORTFOLIO_NOW`）比在业务函数里到处传 now 更小改动；只影响 CLI 入口且未设置时行为不变。
2. 去重状态落 meta 后，「只读」断言必须把 meta 计数也纳入（R-016 的扩展：写状态放到 meta 不等于只读）。
3. macOS 上 `/bin/true` 不存在，脚本/测试用 `/usr/bin/true`。
