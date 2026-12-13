# Roadmap — V1

V0 已跑通：`cs` CLI + SQLite、决策/批次/审计、`cs serve` 本地 cockpit、`/portfolio` skill、项目 lifecycle、onboarding、team-mode 上报协议。  
V0 的缺口是：**靠人拉、靠 agent 自觉上报、还没有真实项目闭环、没有决策历史/学习闭环**。

V1 主题：**低注意力闭环**。三件事：

1. 从 pull 到 push：只在需要人时提醒；
2. 从 agent 自觉到 agent 驱动上报：人不再执行 `cs report`；
3. 从 demo 到真实项目：workspace/session、backlog、决策历史与结果。

## 总原则

- 人只做判断：拍板、取舍、授权、审计；不写 JSON、不盯状态。
- 服务端是唯一事实源；页面/CLI/DSH 都是客户端。
- R3 永远人工；v1 不自动执行默认动作。
- 每个里程碑都有可验证验收，不把“能跑”当“完成”。

## M1 — 提醒层（已完成，2026-12-13）

**目标**：不用靠记性打开 cockpit；只在有待决策或审计到期时提醒。

范围：

- `cs due [--json]`：当前窗口、当前批卡片数、open decisions、P0、audit 是否到期、是否应提醒、下一窗口；只读。
- `cs notify [--dry-run] [--force]`：调用 due；去重后发 macOS 通知；不决策、不执行默认动作。
- `GET /api/due`：给 Warp/DSH badge 使用。
- `scripts/install-reminders.sh` / `uninstall-reminders.sh`：launchd 在 09:30/11:30/14:00/16:00/17:30 调用 `cs notify`。
- README/ROADMAP 说明。

验收：

- 有待决策/审计到期才 `should_notify=true`；quiet 不提醒。
- 同一窗口只通知一次；P0 可例外。
- `--dry-run` 不写状态、不发通知。
- 通知不包含“已自动决策/已执行”的表述。
- 71 tests 全绿 + 新测试；`/api/due` 200。
- 人每天主动打开 cockpit 次数 ≤5。

实现状态：`cs due` / `cs notify` / `GET /api/due` / `scripts/install-reminders.sh`、`uninstall-reminders.sh` 已完成；`due` 只读、notify 去重与 `--force`、launchd plist 均有测试或 `plutil -lint` 证据。通知只提示去 cockpit 处理，不决策、不执行默认动作。

## M2 — agent 驱动上报（已完成，2026-12-13）

**目标**：人执行 `cs report` 次数 = 0；cockpit 能看到运行中的智能体。

范围：

- `cs checkpoint`：flags 写 status/summary/current_work/next_human_action/agents；不要求手写 JSON。
- `cs agent start/finish`：记录 role/status/task；任务完成时清理。
- team-mode 4 个 checkpoint 自动调用；`SubagentStop` 等 hook 收尾（可选）。
- cockpit 实时智能体（SSE/轮询）与残留检测：任务 done 但 agents 仍 running、`reported_at` 过期。
- 上报失败/缺字段的降级与提示。

验收：

- 人不再需要执行 `cs report`。
- 任务完成后无 running 残留；cockpit 显示正确数量/角色/任务。
- 项目状态/决策在 1 个窗口内出现在 cockpit。
- 上报失败不伪造数据，doctor/页面可发现。

实现状态：`cs checkpoint`、`cs agent start|finish|list`、doctor 四项检查已完成；team-mode/onboarding 模板已切到 checkpoint（状态/agents）+ report（决策卡）；91 tests。未做 SSE/系统 hook，页面沿用 30s 轮询。

## M3 — 真实项目闭环

**目标**：3 个真实项目可切换；每个决策能追溯到项目会话与证据。

范围：

- 项目 workspace/session 信息；cockpit「打开项目」跳到 Warp/Claude 项目会话。
- 从已有 repo onboarding（不只新建 demo）。
- 决策 backlog：当前批 + 项目全部 open decisions + 历史决策。
- 决策结果回填：done 时关联结果、证据、PR/commit。
- 项目详情：决策时间线、最近验证、真实 agent 活动。

验收：

- 3 个真实项目可在 cockpit 切换，详情字段完整。
- 每个 decision 能定位到项目会话/证据文件。
- 历史决策可查、可审计；open backlog 不被当前批隐藏。
- 项目 session 深链可用。

## M4 — 学习与信任

**目标**：系统能证明自己越用越省注意力，而不是越用越复杂。

范围：

- autonomy 升级提案/批准（复用 promotions 表）；R3 永远人工。
- 决策结果与置信度校准；决策接受率、返工率、延期率。
- attention 指标：人类分钟/结果、窗口利用率、上下文切换。
- 备份/导出/迁移；schema migration 规范。
- 可选：R1 默认动作在明确预授权后执行（R2 逐类、R3 永远人工）——单独评审。

验收：

- 升级有证据、有复核日期；降级有触发条件。
- 指标能回答“是否更省注意力”；不是只看 token/agent 数。
- 备份可恢复；迁移可回滚。
- R3 自动执行次数 = 0。

## 非目标

- 远程访问、多用户、登录、云同步。
- 自动做 R3 / 自动产品取舍。
- 替代 Jira/Linear 的项目管理。
- 为了提醒而提醒的通知轰炸。
- 在 CLI 里塞 LLM。

## 验收指标

- 人每天主动打开 cockpit ≤5 次，且每次都有事可做。
- 决策从上报到进入下一批 ≤1 个窗口。
- 任务完成后的 running agent 残留 = 0。
- R3 自动执行次数 = 0。
- 决策证据完整率、一次通过率、延期率、attention 分钟/结果可统计。
