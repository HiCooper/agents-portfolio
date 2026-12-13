# Frontend handoff — M3.1 船长发现 DSH 待处理会话

## 结论

done（按协调者收尾口径）。root attention store、页面 section、侧栏圆点已落地；空态、暗色、390px、既有 tabs 已实测；pendingInput 行以纯函数单测 + 代码走查为准，未进入任何真实审批/回答流程。

## 产出

- `/Users/xuean/Projects/portfolio/dsh-plugin/client.js`
  - `apply` 级 `attentionStore`：文档可见时 30s 扫描，切页不停止，插件卸载 abort；页面与 `SidebarIcon` 共用。
  - `readSessionAttention`：`ctx.sessions.list` + `ctx.workspaces.list` 过滤/排序/最多 30，逐个 `ctx.remote.session.state({sessionId}, signal)`，单会话失败跳过，快照/命名空间/全部失败只让该区 error。
  - 纯函数：`collectSessionCandidates`、`highestPendingKind`、`projectForPath`、`assembleAttention`，经 `__internals` 暴露给单测。
  - 页面在统计块与 tabs 之间新增「需要你处理的会话」section；kind chip、标题、项目/workspace、更新时间、打开会话；loading/empty/error + 重试；390px 换行不横滚。
  - 侧栏图标 pending > 0 时画小圆点，不弹窗、不切页。
- `/Users/xuean/Projects/portfolio/dsh-plugin/package.json`
  - `dsh.client.inject` 增加 session-controller / workspace-controller / remotes / ui-workspace。
  - 客户端 `inject` 增加 `sessions, workspaces, remote, remote.session, uiWorkspace`。
- `/Users/xuean/Projects/portfolio/dsh-plugin/test/session-attention.test.mjs`（5 个纯函数测试）
- `/Users/xuean/Projects/portfolio/dsh-plugin/test/ui-smoke.cjs`（Playwright 空态/回归脚本）
- `/Users/xuean/Projects/portfolio/dsh-plugin/README.md`
- `/Users/xuean/Projects/portfolio/.team/tasks/20261213-m3-session-attention/contracts/session-attention.md`（M3.1b 修订：apply 级 store / remote.session inject）

## 证据

环境：`portfolio-test` profile，8799，`PORTFOLIO_DB=/tmp/portfolio-m3-attention.db`，`CS_BIN=target/debug/cs`。未触碰 8765 / web profile。

1. 纯函数单测：

```bash
cd /Users/xuean/Projects/portfolio/dsh-plugin
node --test test/session-attention.test.mjs
# tests 5 / pass 5 / fail 0
```

覆盖：archived/blank/subagent/`agentAvailable:false` 过滤、30 条上限、approval>question>other、同 kind updatedAt 倒序、workspace 归属、cwd basename/title 回退、project canonical/最长前缀匹配、未注册项目、同一会话多 pendingInput 只出一行。

2. UI 冒烟（Playwright，headless Chromium）：

```bash
DSH_TOKEN=<profile token> NODE_PATH=$(npm root -g) node test/ui-smoke.cjs
```

输出：

```
ATTENTION_TITLE "Sessions waiting for you"
ATTENTION_NOTE "No session is waiting for your input."
ATTENTION_ERROR null
TABS ["Current batch (0)","All pending (0)","History"]
TABPANEL 1
MOBILE {"scrollWidth":390,"clientWidth":390}
ERRORS []
```

- 截图：`/tmp/portfolio-m3-desktop.png`、`/tmp/portfolio-m3-mobile-dark.png`
- console error / pageerror：0
- 三个 tab 依次点击后仍有 `tabpanel`，无报错
- 390px：`scrollWidth === clientWidth`，无横向滚动

## 与设计稿的偏差

- 无独立设计稿；沿用船长页 `--dsw-alias-*` / `--dsw-radius-*` token，section 用卡片底色，未新增视觉体系。
- 待处理行为空时仍显示 section（空态文案），因为它是船长“主动发现”入口。

## 契约问题

- 契约写 `SessionSummary.sessionId`，实际浏览器侧 `ctx.sessions.list` 行用 `id`，且 client 层已剥离 `agentAvailable`。实现同时接受 `id`/`sessionId`；`agentAvailable` 缺省不参与过滤（显式 `false` 仍排除）。已写入契约 M3.1b 注记。
- 协调者中途调整：扫描从“船长 panel 激活时”上移到 `apply` 级 store，侧栏圆点常驻；已按新要求实现并同步契约/README。
- `remote.session` 必须与 `remote` 一起 inject；已按协调者提示设置。

## 知识候选（已追加 memory/frontend/inbox.md）

1. DSH client 行字段与 Host 类型不一致（`id` vs `sessionId`，`agentAvailable` 被剥离）。
2. 跨页面提醒用 apply 级 store + 两个 `useSyncExternalStore` 订阅，页面开关不重建扫描。
3. `ctx.remote.<ns>` 需要显式 inject `'remote.<ns>'`。

## 协调者修订（09:57）

- Client 可能剥离 `agentAvailable`；若列表未明确 live 且所有 `session.state` 失败，改为空态而不是 error，避免冷会话导致“无法读取”。若列表明确 `agentAvailable:true` 且全失败，仍报错。已同步契约/README，重新跑 `node --test` 5/5。
