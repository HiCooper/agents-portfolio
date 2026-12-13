# M3 真实项目闭环

## 目标

让 portfolio 能接住真实项目：项目有 workspace；人能打开 DSH 工作会话；所有 open/历史决策不再被“当前批”隐藏；决策结果能回链 task/PR/commit；DSH 左侧“船长”菜单的主页面能看到当前批、全部待决策和历史。现有独立 cockpit 继续提供项目/智能体详情，但不再扩展。

## 范围

### In

- Migration 003：`projects.workspace`；旧库 2→3 自动迁移。
- `cs project add/update --workspace`（也接受 project JSON 文件）；绝对路径、存在且是目录；`project list/show/today` 带出。
- `cs open <project> [--exec]`：无 workspace 报错；默认打印 `cd <workspace> && dsh web`；`--exec` 用 workspace 作为 cwd 启动 `dsh web` 后立即返回。
- `cs backlog [--project] [--limit] [--json]`：全部 open + deferred + 历史；open 全量，history 默认 20 条；只读。
- `GET /api/backlog?project=&limit=`：只读，供 cockpit。
- `cs outcome` 增加 `--task`、`--pr`、`--commit`、可重复 `--link`；写入 `outcome.artifacts`，history 可见。
- DSH 插件（**取代独立 cockpit 扩展**）：
  - 包在 `dsh-plugin/`，安装到 DSH web profile；左侧导航新增“船长”菜单，点击后主内容区显示完整页面。
  - 主页面：当前批 / 全部待决策 / 历史；非当前批卡可打开并拍板；R3 二次确认；历史显示 outcome 与 task/PR/commit。
  - 视觉使用 DSH token/布局，不做底部条、弹窗或独立视觉体系。
  - 不自动启动 DSH、不自动执行决策、不改现有独立 cockpit 页面。
- 文档：onboarding 支持已有 repo；team-mode outcome 回填关联 task/PR/commit。

### Out

- 不自动替用户选择真实试点仓库；本轮用临时 git repo 验收。
- 不实现 DSH 内部 session id 跟踪/回链；只负责 workspace + 启动 DSH web。
- 不自动执行决策；R3 仍人工。
- 不改 V1.1 的 class/calibration 语义。

## 验收

1. `cargo test` 全绿；旧库 2→3 自动迁移、幂等；旧项目 workspace=NULL。
2. `project add --workspace <abs dir>` 成功并在 list/show/today 带出；相对路径/不存在/文件路径被拒绝；update 支持设置与清空。
3. `cs open <id>` 无 workspace 报错；有 workspace 输出正确命令；`--exec` 用 stub `dsh` 验证 cwd=`workspace`、参数含 `web`，且命令不阻塞。
4. `cs backlog` 包含当前批之外的 open 卡与 deferred；history 含 outcome 与 artifacts；`--project`/`--limit` 生效；只读（不写 batches/attention/meta）。
5. `cs outcome ... --task T --pr URL --commit SHA --link URL` 后 `cs decisions`/`backlog` 能读到 artifacts；无 artifacts 的旧 outcome 兼容。
6. DSH 测试 profile 加载插件：左侧导航出现“船长”，点击后主内容区显示页面；当前批/全部/历史切换正常；全部待决策可打开并拍板一张非当前批卡；R3 必须二次确认；历史显示 task/PR/commit；无 console error。
7. 现有 110 项测试全部保持通过；不修改运行中的 8765 独立 cockpit。

## 约束

- 只改 `/Users/xuean/Projects/portfolio` 的 `src/`、`migrations/`、`tests/`、`assets/index.html`、`README.md`、`ROADMAP.md`；agents-guild 文档由协调者改。
- 时间走 `db::now()`；事务失败回滚；不直接改 SQLite 数据文件。
- 不新增重量级依赖；不 commit/push；插件只做本地 link（测试 profile 验收，web profile 安装后等重启生效）。
- 角色卡：`/Users/xuean/Projects/agents-guild/agents/backend.md`、`frontend.md`。
