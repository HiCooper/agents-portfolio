# Task 20261212-v0-cli — portfolio v0 CLI（Rust + SQLite）

## 目标

在 `/Users/xuean/Projects/portfolio` 用 Rust 实现 `cs` CLI + SQLite，跑通「组合状态 + 决策管理 + 审计」的最小闭环；用 demo 数据验证 5 批次模型，为后续 `/portfolio` skill 和 DSH/Warp 接入提供稳定接口。

## 背景

- 幕僚长方案已定：3 个项目 WIP、5 个 touchpoint（4 决策窗 + 1 审计）、每窗 1–3 张决策卡。
- autonomy：L0–L4 + R0–R3 + envelope；R3 永远人工；同一时间最多一个 L1。
- 存储选择 SQLite；语言选择 Rust；数据库不进 git。
- v0 不自动调度项目 agent，不做通知/常驻 daemon；项目会话通过 `cs report` 显式上报。

## 范围

做：

- Rust binary `cs`，SQLite（`rusqlite` bundled），schema migration
- `cs init [--demo]`：建库；demo 种子 3 个项目（A L3 / B L2 / C L1）
- `cs project add|list|show`
- `cs report --project <id> --file <path|->`：项目状态 + 0–3 张决策卡，带完整校验
- `cs decisions --project <id>`：项目会话查询已拍板/延期结果
- `cs today [--json]` / `cs next [--json]`：组合视图 + 下一批 1–3 张卡
- `cs decide` / `cs defer` / `cs focus`
- `cs audit [--close]`：日终审计
- `cs doctor`：校验不变量
- `cs export`：JSON 快照（给 DSH/Warp/备份）
- `cs demo reset`
- 单元测试 + 集成测试；README；`.gitignore`

不做：

- `/portfolio` Claude Code skill（下一个任务）
- 自动分派 / 自动执行默认动作 / 通知 / daemon
- 多用户、云同步、Web UI
- R3 自动执行
- 真实项目接入（先 demo）

## 验收标准

- [ ] `cargo build --release` 成功
- [ ] `cargo test` 全绿
- [ ] `cs init --demo --db /tmp/x.db` 创建 3 个 demo 项目
- [ ] `cs --db /tmp/x.db today --json` 返回合法 JSON：3 个项目、attention、next_batch
- [ ] `cs report` 可用 JSON 文件/stdin 新增 0–3 张决策卡；第 4 张被拒绝
- [ ] 缺 evidence / 缺 default_action / R3 `requires_human=false` 被拒绝
- [ ] `cs next --json` 每批最多 3 张、只装一个项目
- [ ] `cs decide` 记录选项；非法选项被拒绝
- [ ] `cs audit --close` 写入 audit；`cs doctor` 对 demo 通过
- [ ] `cs doctor` 能检测 >1 个 L1、>3 张/批、R3 默认自动执行等违规
- [ ] `cs export --out snapshots/demo.json` 生成合法 JSON
- [ ] `data/` 被 gitignore；`migrations/`、`Cargo.lock` 进 git
- [ ] README 含安装、demo 走查、命令说明、数据/git 策略、非目标

## 约束

- Rust 1.99.1 / aarch64-apple-darwin；clang 可用
- crates：`clap`（derive）、`rusqlite`（bundled）、`serde`、`serde_json`、`chrono`、`anyhow`；dev：`tempfile`
- 不在运行时联网；不引入 Python 依赖
- SQLite 默认路径 `$HOME/Projects/portfolio/data/portfolio.db`；`--db` 或 `PORTFOLIO_DB` 可覆盖
- 不修改 `.team/` 里的任务卡/契约/plan；只写 handoff 和 backend inbox
- 不 commit、不安装到 `~/.local/bin`（README 给命令，用户手动执行）

## 涉及角色

- **backend**：Rust 实现 + 测试 + README
- **coordinator**：契约、验收、demo 冒烟、复盘

## 参考

- 契约：`.team/tasks/20261212-v0-cli/contracts/portfolio-spec.md`
- 项目知识：`.team/knowledge/INDEX.md`
