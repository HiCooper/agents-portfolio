# Run 20261213-m1-reminders

- 结果：done（代码级 + 独立 CLI/API/plist 验证；launchd 未安装）
- 角色与轮次：backend 1 轮；coordinator 1 次验收
- 验收一次通过：是

## 证据

- `cargo test` → 82 tests（30 单元 + 52 集成）全绿；clippy `-D warnings`、release 通过
- 独立 due：
  - 08:00 → before，next 09:30，pending 2，should_notify=false
  - 11:35 → decision 11:30，pending 2，should_notify=true，key `...:11:30:decision`
  - 18:00 → audit 17:30，audit_due=true，should_notify=true
  - close audit → after，audit_closed=true，should_notify=false
  - due 前后 batches/attention/events/meta 不变
- 独立 notify：
  - dry-run 不写 meta
  - 第一次 sent，第二次 duplicate，--force sent
  - meta 只写 `notify.last_key`
- `GET /api/due`：200，window_kind=decision、should_notify=true；只读
- launchd：临时 HOME 生成 plist，`plutil -lint` OK；`ProgramArguments` 指向 `/Users/xuean/.local/bin/cs notify`，5 个窗口
- 未 commit/未安装 launchd；默认 DB 未改（验收用临时 DB）

## 关键决策

- `due` 只读；`notify` 才写 meta 去重状态。
- 同一 notify_key 只发一次；`--force` 用于重发/测试。
- 通知只提示打开 cockpit，不决策/不执行默认动作。
- launchd 由用户手动安装，脚本不自动改系统。
- 时间注入用 `PORTFOLIO_NOW`，不改业务函数签名。

## 知识处理

- backend inbox 3 条 → R-016 扩展 meta、P-010（时钟注入）、C-009（/usr/bin/true）；inbox 清空
- 项目知识记录 M1 命令/API/脚本、去重 key、launchd 未安装

## 下次改进

- 时间敏感功能优先入口注入时钟；窗口判断抽纯函数。
- 只读断言同时查 meta；测试桩路径先 `command -v`。
