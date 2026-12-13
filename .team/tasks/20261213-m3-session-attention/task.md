# M3.1 船长发现 DSH 会话待处理

## 目标

让船长页面自动发现 DSH 里正在等待人类输入的会话：工具审批、提问、其它待输入；按 workspace 映射到 portfolio 项目；点击可回到原 DSH 会话。船长的结构化决策仍只来自 `cs`，会话发现不自动拍板/回答。

## 范围

### In

- 客户端读 DSH `sessions` / `workspaces` 快照，筛选未归档、非 blank、非 subagent、`agentAvailable` 的会话。
- 对最近最多 30 个会话调用 `ctx.remote.session.state({sessionId})`，读取 `pendingInput`（approval/question/other）；失败/无 agent 的会话跳过。
- 按 workspace path / session cwd 映射到 `today.projects[].workspace`；未匹配标“未注册项目”。
- 船长页面新增「需要你处理的会话」区：
  - 状态（等待审批 / 等待回答 / 等待输入）、会话标题、项目或 workspace、更新时间。
  - 「打开会话」按钮调用 `ctx.uiWorkspace.openSession(sessionId)`。
  - 无待处理会话时显示“没有等待你输入的会话”；扫描失败显示不可用提示，不阻塞决策页。
  - 侧栏“船长”图标在 pending>0 时显示小圆点；不弹窗、不自动开页。
- 扫描在插件 apply 级运行；DSH 页面可见时 30s；切到其它主面板不停止。
- `dsh.client.inject` 增加 session/workspace/remotes/ui-workspace 依赖。

### Out

- 不读取会话正文、不推断业务决策；不自动回答 approval/question。
- 不把待处理会话自动写成 `cs` 决策卡。
- 不改 `cs`/数据库、不改独立 cockpit、不改运行中的 DSH/8765。
- 不做系统级后台/通知；只在 DSH 页面可见时轮询，侧栏圆点提示。

## 验收

1. 页面打开时无 console error；无待处理会话显示空态；扫描失败不阻塞 tabs。
2. 扫描逻辑覆盖：approval/question/other、归档/blank/subagent 过滤、最多 30、workspace 映射、未注册项目。
3. 点击「打开会话」后 DSH 切到对应会话；页面不残留旧 panel。
4. 390px / 暗色不横向滚动；与船长页面现有 DSH 风格一致。侧栏图标在 pending>0 时有小圆点，0 时无圆点。
5. 现有 DSH 插件验收（tabs、拍板、R3、历史）不回归。
6. 不改 `cs` Rust 代码；不 commit。

## 约束

- 只改 `/Users/xuean/Projects/portfolio/dsh-plugin/**`、本任务 handoff、`~/.dsh/profiles/portfolio-test/**`（测试安装）。
- 不启动/重启用户当前的 web DSH；测试只在 `portfolio-test` 8799。
- 不新增依赖包；使用 DSH 已有的 sessions/workspaces/remote/uiWorkspace 服务。
