# Task 20261213-m1-reminders — M1 提醒层

## 目标

从 pull 到 push：只在有待决策/审计到期时提醒，不要求人记着打开 cockpit。

## 范围

做：

- `cs due [--json]`：只读判断当前窗口、当前批卡片数、open decisions、P0、audit 是否到期、should_notify、下一窗口。
- `cs notify [--dry-run] [--force] [--json]`：调用 due；去重后发 macOS 通知；不决策、不执行默认动作。
- `GET /api/due`：给 Warp/DSH badge 使用。
- `scripts/install-reminders.sh` / `scripts/uninstall-reminders.sh`：launchd 在 5 个窗口调用 `cs notify`。
- README + ROADMAP 同步。
- 测试。

不做：

- 不自动决策/不执行默认动作
- 不做远程/多用户
- 不改 schema（去重状态放 meta）
- 不做通知中心/历史

## 验收标准

- [ ] `cs due --json` 只读：前后 batches/attention/events 不变
- [ ] 窗口判断：before/decision/audit/after；next_window 正确
- [ ] 当前批卡片数、open decisions、P0、audit_due 正确
- [ ] 只有决策窗有待决策、或审计到期、或 P0 时 `should_notify=true`；quiet 为 false
- [ ] `cs notify --dry-run` 不写状态、不发通知
- [ ] `cs notify` 同一 `notify_key` 只发一次；`--force` 可重发；meta 记录
- [ ] 通知文案中文，不含“已自动决策/已执行”
- [ ] `GET /api/due` 200 JSON
- [ ] install/uninstall reminders 脚本可执行；plist `plutil -lint` 通过
- [ ] 71 tests + 新测试全绿；release/clippy 通过

## 约束

- Rust 1.99；只改 `src/`、`tests/`、`scripts/`、`README.md`、`ROADMAP.md`、handoff、inbox
- macOS 通知用 `osascript`；非 macOS 只输出说明
- 不改 `.team` 契约/task/plan；不 commit/安装到 launchd（用户手动执行脚本）
- 测试用临时 DB；默认 DB 不动

## 角色

- backend 实现；coordinator 验收
