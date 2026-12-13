# Roadmap — V1（v1.1，决策为中心）

## 重要修正（2026-12-13）

v0 的「每天 4 个决策窗 / 5 个 touchpoint / 每批最多 3 张」本质上是**注意力配额**，不是决策质量机制。它让人围着时钟转，也会掩盖真正的问题：决策是否足够好、是否值得人介入。

V1 改为：**决策为中心，质量优先，渐进授权。**

1. **不设每日硬上限**  
   决策按 deadline、影响、年龄排序；人可以在需要时处理任意多批。5 个窗口降级为可选的安静时段/回顾习惯，不再由 skill 强制。
2. **先有质量，再谈自动化**  
   每个决策记录证据、推荐、置信度、人工选择、最终结果；用结果校准置信度，统计每个决策类别的准确率。没有 outcome 数据，自动决策就是盲信。
3. **渐进授权（earned autonomy）**  
   观察 → 人工批准 → 预授权小类自动执行（可逆、可撤销、可审计）→ 扩大类别。R3、不可逆、对外发送永远人工。
4. **提醒是异常机制，不是节拍器**  
   只在决策临近截止/已逾期/高影响/P0/审计到期时提醒；不再按 5 个固定窗口叫人。

## M1 — 决策质量基线（已完成，2026-12-13）

**目标**：先把“决策好不好”变成可记录、可统计、可校准的数据，再谈自动接管。

范围：

- 移除 `/portfolio` skill 和 cockpit 的每日 4 窗/5 批硬限制；保留可选安静时段与按需批处理。
- `cs due` / `cs notify` 从固定窗口改为决策驱动：deadline 临近、逾期、P0、审计到期才提醒；旧窗口提醒降级为可选。
- 决策增加 `class`（本地代码/测试文档/依赖补丁/开发配置/架构/schema/外部/生产/通用）。
- `cs outcome`：记录决策结果（success/failure/partial/reverted）、证据、推荐是否正确、是否人工推翻、是否自动执行。
- `cs calibration`：按 class/置信度区间统计准确率、推翻率、返工率。
- 决策结果回链到项目/任务。
- 旧 M1 的 due/notify/launchd 代码保留为提醒基础设施，但不再作为节奏约束。

验收：

- 决策可以在任意时间处理，不再被“窗口用完”拒绝。
- 每个已决策项可以记录 outcome，并出现在校准统计中。
- 提醒只在有截止/逾期/P0/审计到期时出现；quiet 不打扰。
- R3 永远人工；本阶段不自动执行任何决策。

实现：

- migration 002 自动升级旧库（`class` 缺省 `general`、`outcome_json` 为空）；`init` 与任意 `cs` 命令都会应用待迁移脚本。
- `cs outcome` 记录/覆盖结果并写 event；`cs calibration` 输出 overall/classes/confidence_buckets，无样本时 accuracy 为 null；`GET /api/calibration` 只读。
- `cs due`/`cs notify` 改为 deadline 临近、逾期、P0、审计到期驱动，稳定 `notify_key`，文案不再出现“未到决策窗口”。
- `doctor` 移除 `windows_used > decision_windows` warning，不新增每日配额判断；人类输出改为队列/原因表达，不再展示窗口/预算；更新已有卡时 class 缺省保留、显式值覆盖；calibration 增加 rework_rate；102 tests（30 单元 + 72 集成）。

## M2 — agent 驱动上报（已完成，2026-12-13）

`cs checkpoint`、`cs agent start|finish|list`、doctor 残留检查；team-mode/onboarding 已切到 checkpoint（状态/agents）+ report（决策卡）。91 tests。

## M3 — 真实项目闭环 + 会话发现（已完成，2026-12-13）

- 项目 workspace/session（DSH 命令打开），从已有 repo onboarding。
- 决策 backlog：当前批 + 全部 open + 历史；不再被“当前批”隐藏。
- 决策结果回链：done 时关联任务、证据、PR/commit。
- 项目详情：现有独立 cockpit 保留项目/智能体视图；M3 不再扩展它，时间线与最近验证通过 backlog/历史查看。
- DSH 插件：左侧“船长”菜单 + 主内容区页面，当前批/全部待决策/历史；独立 cockpit 不再扩展。

实现：

- migration 003 增加 `projects.workspace`；迁移器改为按版本逐条应用（001→002→003），`init`/`open` 都升级，事务 + `meta.schema_version` 守护，重复执行幂等；旧项目 `workspace=NULL`，`doctor` 期望 schema 3，`export` 从 meta 读取版本。
- `cs project add/update --workspace`（也接受 project JSON）只接受已存在的绝对目录，存 canonical 路径；`update` 缺省保留、`--workspace ""`/`"workspace": null` 清空；`list/show/today/export` 带出 `workspace`；不创建目录、不 git init。
- `cs open <id> [--exec]`：默认打印 `cd '<workspace>' && dsh web`（单引号转义）；`--exec` 以 workspace 为 cwd spawn `dsh web` 后立即返回，`CS_DSH_BIN` 为测试 seam；缺失 workspace/executable 明确报错。
- `cs backlog` / `GET /api/backlog`：open+deferred 全量（active 项目）、history（decided/expired/cancelled，非 archived，默认 20，limit 1..=100）；排序、counts、project_name/status/workspace；只读，非法参数 400。
- `cs outcome` 增加 `--task/--pr/--commit/--link`（repeatable，最多 20），写入 `outcome.artifacts`；旧 outcome 无 artifacts 仍可读取；`decisions/backlog` 原样带出。
- 测试：110 tests（31 单元 + 79 集成），覆盖 2→3 迁移与幂等、workspace 校验、open print/exec（stub 验证 cwd/参数/不阻塞）、backlog 过滤/limit/只读、artifacts、API。
- `dsh-plugin/`：`@local/portfolio`，DSH 左侧菜单 + `main` 主页面；Host `POST /api/portfolio` 调 `cs`；当前批/全部待决策/历史、非当前批卡拍板、延期、R3 二次确认、历史 artifacts；`portfolio-test` profile 用 CDP 走查，390px/暗色/console 0 error。已 link 到 `web` profile，重启 DSH 后生效。
- M3.1 会话发现：插件 apply 级扫描 DSH `pendingInput`（approval/question/other），页面「需要你处理的会话」+ 侧栏红点；按 workspace 映射项目，点击 `uiWorkspace.openSession` 回到原会话；不读正文、不自动回答/审批；纯函数 5 tests + Playwright 空态/390px/console 0 error。

## M4 — 小决策渐进授权

**首批允许的类别**（用户已确认）：

- 本地代码 / 测试 / 文档 / 格式化
- 依赖小版本 / 安全补丁
- 开发环境配置

**授权阶梯**：

1. 观察：系统只建议，人决定；记录 outcome 与置信度。
2. 预授权：某类决策人批准过一次后，系统在该类内可自动执行**可逆**动作；立即执行 + 撤销 + 审计。
3. 扩大：连续正确、无事故、校准误差可接受后扩大类别；出现事故/推翻率上升立即降级。
4. 永远人工：R3、不可逆、生产部署、权限、外部发送、花钱、schema 迁移（需单独评审）。

自动执行硬约束：

- 只在预授权类别 + envelope + 预算内；
- 必须有 undo/rollback 和审计记录；
- 每类有 kill switch；
- 置信度阈值与证据完整度达标；
- 不自动做产品取舍。

## 非目标

- 远程/多用户/登录/云同步
- 自动做 R3 / 自动产品取舍
- 替代 Jira/Linear
- 通知轰炸
- CLI 里塞 LLM

## 指标

- 决策准确率 / 推翻率 / 校准误差（按 class）
- 人类分钟 / 决策、人类分钟 / 结果
- 决策从上报到处理的延迟
- 逾期率、返工率
- 自动执行的可逆动作数、回滚数、事故数
- running agent 残留 = 0
- R3 自动执行次数 = 0
