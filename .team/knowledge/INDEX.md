# 项目知识 — portfolio

## 环境

- 本机：macOS，aarch64-apple-darwin
- Rust 1.99.1，cargo 1.99.1，Apple clang 21
- SQLite：系统 3.50.6；Rust 使用 `rusqlite` bundled
- Python 3.9.6 可用，但本项目用 Rust
- 项目根：`/Users/xuean/Projects/portfolio`
- 默认 DB：`~/Projects/portfolio/data/portfolio.db`
- `cs` 二进制：`target/release/cs`，已软链到 `~/.local/bin/cs`（2026-12-12 demo 安装）
- `/portfolio` skill：源码 `agents-guild/skills/portfolio`，软链到 `~/.claude/skills/portfolio` 与 `~/.agents/skills/portfolio`；v1.1.0 含 `/portfolio new`
- `cs` 已支持 `project update/pause/resume`；active-only WIP
- `cs serve` cockpit：`127.0.0.1:8765`（当前运行中）；`today/next --peek` 只读；页面可拍板

## 约定

- 语言：Rust；单 binary `cs`
- 存储：SQLite；JSON 列存 options/evidence/envelope
- 数据库不进 git；`migrations/`、`Cargo.lock`、`snapshots/` 进 git
- v0 不做 LLM / 自动调度 / 通知
- 项目会话通过 `cs report` 显式上报
- `cs report` 允许 0–3 张卡（0 张只更新状态）；summary/rationale/confidence/execute_at 必填
- demo 走查用 `cs report ... --dry-run`；`snapshots/report-example.json` 是固定日期，真实写入前改未来时间
- `/portfolio` skill 只做 facade；预算/节奏门禁在 skill，不假设 `cs today/next` 无副作用
- 5 touchpoints = 4 决策窗 + 1 审计；每窗 1–3 张卡、只装一个项目；5 是上限
- `/portfolio new` onboarding：5 类问题 → 摘要确认 → 建本地容器 → `cs project add` → `doctor`；3 active 满则 queued，已有 L1 则 L2
- `cs project add` 没有 `--status`，status 从 `--file` 读取；active 项目必须写 `state.summary`
- 项目上报：`.team/portfolio.json` 标记 + team-mode 4 个 checkpoint；协调者/agent 执行 `cs report`，人不执行、不手写 JSON
- 上报模板：0–3 张卡；summary/rationale/confidence/execute_at/evidence/R3 requires_human/P0-P1 deadline
- cockpit：`cs serve` 本地 only；页面刷新用 `--peek`（不写 batches/attention）；先恢复当前 active/planned 批，批 done 才规划新批
- cockpit 页面 UI 全中文；项目/决策 ID、命令、文件路径保留原文（标识符）
- 项目详情数据：`today` 项目含 goal/current_work/agents/agents_running/reported_at；`cs report` 的 agents 可选，缺省保留、`[]` 清空
- 运行中 agents 由项目协调者上报，不自动探测进程
- M1 提醒层：`cs due` 只读判断窗口/待决策/P0/审计；`cs notify` 去重后发 macOS 通知；`GET /api/due`
- 时间注入：`PORTFOLIO_NOW` 只用于测试/排查；未设置走真实时钟
- 去重状态：meta `notify.last_key`；无 schema 变更
- M2 上报：`cs checkpoint` 写状态/agents；`cs agent start/finish/list` 管生命周期；决策卡仍用 `cs report`
- `reported_at` 只由 checkpoint/report 更新；agent start/finish 不改；doctor 检查 done+running、>24h、>20、重复 role
- 拍板 API：CSRF token + Host 白名单；R3 需 `confirm_r3`；无自动决策
- 项目生命周期：`project update/pause/resume`；WIP 只算 `is_demo=0 AND status=active`，L1 上限也只算 active real；demo 不占名额
- planner 只从 active 项目取候选；paused/queued 的 open decision 保留但不展示
- planner 规划批次后回写 `decisions.batch_id`；复用批次时清理旧卡
- R3 永远人工；最多一个 L1；每批最多 3 张；一批只装一个项目

## 历史决策

- 2026-12-12：SQLite 作为单一事实源；YAML 仅用于导出快照
- 2026-12-12：`cs` 是确定性 CLI；幕僚长 LLM 用 `/portfolio` skill 调 `cs`
- 2026-12-12：默认动作 v0 只记录不执行
- 2026-12-12：demo 种子 3 个项目（A L3 / B L2 / C L1）
- 2026-12-12：report 严格校验 summary/rationale/confidence/execute_at；失败整单回滚
- 2026-12-12：demo deadline 相对 now（+2h/+5h）；纯 demo 的 audit 标 is_demo=1，可被 reset 清理
- 2026-12-12：窗口计数只认 `decisions.batch_id` 指向的批；重规划从旧 planned 批移除卡片，空批标 skipped
- 2026-12-12：`/portfolio` skill 作为幕僚长 facade；install/uninstall/status 已包含 portfolio
- 2026-12-12：项目生命周期 active-only WIP；`update/pause/resume`；demo 不占真实名额；planner 只取 active
- 2026-12-12：`/portfolio new` onboarding；只创建项目容器（目录/project.json/CLAUDE.md/.team/knowledge），不写业务代码/任务卡
- 2026-12-12：team-mode portfolio checkpoints；`.team/portfolio.json` 标记；agent 上报，人只拍板
- 2026-12-12：`cs serve` local cockpit；`--peek` 只读；current batch 先恢复再规划；CSRF/R3 门禁
- 2026-12-12：项目详情数据 goal/current_work/agents；agents 由 report 上报，缺省保留、`[]` 清空
- 2026-12-13：M1 提醒层；due 只读、notify 去重、launchd 5 窗口、`/api/due`；不自动决策
- 2026-12-13：M2 checkpoint/agent 生命周期；status/agents 与 decision 分离；doctor 残留检查

## 验收状态

- 2026-12-12 v0 CLI 通过：43 tests（22 单元 + 21 集成）、release 构建、clippy 无警告
- 独立验收通过：batch_id 回写/清理、四项严格校验、demo 无 overdue、纯 demo 审计可清理、`--file` autonomy_level 别名
- 2026-12-12 窗口计数修复通过：跨 planned batch 重规划后 decide → `windows_used=1`；45 tests（22 单元 + 23 集成）
- 2026-12-12 `/portfolio` skill 验收通过：122 行、frontmatter 合法、references 与真实 `cs --json` 对齐；demo 卡片渲染通过；软链已安装
- 2026-12-12 `/portfolio next` 真实走查：D-DEMO-002 approve、D-DEMO-003 backoff；attention 1/4 窗、2 卡；audit A-20261212-01 关闭
- 2026-12-12 项目生命周期验收通过：57 tests（24 单元 + 33 集成）；4th active 拒绝、queued/resume、L1 上限、paused 不进 next、demo 不占名额、update/file 合并均通过
- 2026-12-12 `/portfolio new` 验收通过：skill v1.1.0、onboarding ref 308 行、frontmatter/链接合法；正常注册、3 active→queued、已有 L1→L2 三分支通过
- 2026-12-12 项目上报验收通过：team-mode 4 checkpoints + portfolio-report 模板；临时 DB 中 dry-run/写入/doctor/decisions 全通过；0 卡 status-only 也通过
- 2026-12-12 cockpit 验收通过：65 tests（24 单元 + 41 集成）；HTTP 200/400/403/409；peek 前后 batches/attention/events 不变；2 卡批连续；页面已启动
- 2026-12-12 项目详情数据验收通过：71 tests；report agents→today 暴露；缺省保留、[] 清空；非法 role/status 拒绝
- 2026-12-13 M1 验收通过：82 tests；due before/decision/audit/after；notify dry-run/去重/force；`/api/due` 200；launchd plist lint 通过
- 2026-12-13 M2 验收通过：91 tests；checkpoint/agent/today/doctor 独立验证；team-mode/onboarding 模板同步
- 2026-12-12 用户 demo 走查通过；默认 DB 重置为干净 demo；`cs` 已安装到 `~/.local/bin/cs`

## 已知边界

- v0 不自动分派；项目会话需自己轮询 `cs decisions`
- 审计和指标是本地单用户，不做多机同步
- SQLite 不进 git，历史靠 `cs export` 快照
- 同一张卡先后进入多个窗口时，`batch_id` 指向最新一次规划；旧 planned batch 仍保留历史 decision_ids
- 没有任何项目时 `audit --close` 的 `is_demo=0`（只定义了「纯 demo」与「有真实项目」）
- 时间固定 `+08:00`，未引入 chrono-tz
- 仓库当前未 commit；`cs` 已安装，默认 DB 当前是干净 demo 数据
- skills 在 Claude Code 会话启动时加载；新装的 `/portfolio` 需要新开会话才能被 Skill 工具发现
- `cs today/next` 会规划/复用 planned batch（有写副作用）；预算门禁由 `/portfolio` skill 执行
- 同一批中途重复调用 `today/next` 可能为剩余卡新建 planned batch；skill 已改为同一批只读一次 `next_batch`，用 decide/defer 返回的 attention
- 若一批未处理完就结束会话，下一轮可能重排到新批；active batch resume 待后续 CLI 改进
- paused/queued/archived 仍有 open decisions 时 doctor 只给 warning；`today` 会展示 paused/queued 项目清单，但 next_batch 只取 active
- onboarding 在 demo 存在时会提示 `cs demo reset`，但不自动清；demo 不占真实名额
- onboarding 只建本地目录/本地 git；不建远程、不 push、不加凭据
- skill 在会话启动时加载；更新 onboarding 后需要新会话（或重新调用 skill）才能看到新描述
- 项目上报是 agent 行为协议，不是系统 hook；漏报由 doctor/页面空状态暴露，v0 没有自动触发器
- 决策未回时项目可继续独立任务或明确 blocked；不伪造结果、不自动选 option
- cockpit 仍是 pull：页面不会主动提醒；只监听 127.0.0.1，不做远程/登录；无浏览器 E2E
- 页面写操作只允许当前下一批的 decision；非当前批返回 404
- M1 launchd 未实际安装（用户手动跑 scripts/install-reminders.sh）；通知 URL 固定 8765
- P0 与审计同时到期时 notify_key 取 audit（审计优先）；P0 在 after 仍可 should_notify
- M2 未做 SSE/系统 hook；页面沿用 30s 轮询；checkpoint 的 current_work 缺省写 null，agents 缺省保留
- checkpoint 的 `--agent` 20 上限按原始 flag 数计（重复 role 也计数）
