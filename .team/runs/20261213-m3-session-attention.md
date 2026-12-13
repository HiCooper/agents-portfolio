# Run — M3.1 船长发现 DSH 待处理会话

- 日期：2026-12-13
- 任务卡：`.team/tasks/20261213-m3-session-attention/task.md`
- 结果：**done**（纯函数 5 tests；Playwright 空态/390px/暗色/console 0 error；pendingInput 行以单测 + 代码走查为准）

## 目标

让船长主动发现 DSH 中等待人类输入的会话（工具审批、提问、其它待输入），映射到 portfolio 项目，侧栏红点提示，页面列出并可打开原会话。不读正文、不自动回答/审批、不写 cs。

## 实现

- `dsh-plugin/client.js`：apply 级 `attentionStore`，DSH 页面可见时 30s 扫描；页面与 `SidebarIcon` 共用 store。
- `ctx.sessions.list` / `ctx.workspaces.list` 过滤 archived/blank/subagent/agentAvailable=false，最多 30；`ctx.remote.session.state` 读 `pendingInput`，单会话失败跳过。
- `approval > question > other`，同 kind 按 updatedAt 倒序；workspace/cwd 映射 `today.projects[].workspace`，最长前缀；未匹配“未注册项目”。
- 页面在统计块与 tabs 之间加「需要你处理的会话」区；侧栏图标 pending>0 红点；点击 `uiWorkspace.openSession`。
- 注入 `sessions/workspaces/remote/remote.session/uiWorkspace`；package 加 session-controller/workspace-controller/remotes/ui-workspace client 包。
- 未读 `state.queue` / 消息正文；未调用 prompt/approval；未写 cs。
- 协调者修订：Client 剥离 `agentAvailable` 时，冷会话全失败返回空态而非 error；列表明确 live 且全失败才报错。

## 证据

- `node --test dsh-plugin/test/session-attention.test.mjs`：5/5 pass。
- Playwright `portfolio-test` 8799 临时库：attention 空态、三个 tab、390px `scrollWidth===clientWidth`、暗色、console/pageerror 0。
- 截图：`/tmp/portfolio-m3-desktop.png`、`/tmp/portfolio-m3-mobile-dark.png`。
- 未触碰 8765/web profile/src/assets。

## 遗留

- 真实 pendingInput 行未在 UI 造出（未进入审批流程）；逻辑由纯函数单测和代码走查覆盖。
- 只有当 DSH 暴露 `pendingInput`（approval/question/other）时才会发现；纯文字里说“需要你决定”但没有工具提问的会话不会被推断。
- 未 commit/push；web profile 需重启 DSH 后加载最新客户端。
