# 契约：DSH 会话待处理发现

状态：**冻结**。只改插件客户端。

## 0. M3.1b 修订（2026-12-13，协调者中途调整）

- 扫描生命周期从“船长 panel 激活时”上移到插件 `apply` 级 store：
  - 文档可见时每 30s 扫描；切换/关闭船长页面不停止扫描；插件卸载时 abort。
  - 主页面与 `SidebarIcon` 订阅同一个 store；页面打开/关闭不重建扫描。
  - 侧栏「船长」图标在有 `pendingInput` 会话时显示一个小圆点；不弹窗、不自动开页。
- 页面 section 改为读取 store，而不是自己发起扫描；其余扫描规则、字段、排序、安全约束不变。
- `apply` 的客户端 `inject` 必须包含 `remote.session`（与 `remote` 一起），否则拿不到 `session.state`。

## 1. 依赖注入

`package.json` `dsh.client.inject` 增加：

```
@deepseek-ai/dsh-api-session-controller
@deepseek-ai/dsh-api-workspace-controller
@deepseek-ai/dsh-api-remotes
@deepseek-ai/dsh-client-ui-workspace
```

客户端 `inject` 增加：

```
sessions, workspaces, remote, remote.session, uiWorkspace
```

## 2. 扫描

`scanSessionAttention()` 在插件 apply 级运行（不只是页面打开时）；DSH 页面可见时 30s 轮询；与现有 Host snapshot 并行，不阻塞。结果存入 root store：页面订阅渲染，`SidebarIcon` 订阅显示小圆点。

输入：

- `ctx.sessions.list.getSnapshot()`：`ids`、`byId`（`SessionSummary`：`sessionId/title/cwd/running/agentAvailable/blank/origin/updatedAt`）
  - 实际浏览器侧行使用 `id`（Host 侧才叫 `sessionId`），且 `agentAvailable` 已被 client 层剥离；实现接受两者，缺省不因此过滤。
- `ctx.workspaces.list.getSnapshot()`：`items`（`path/title/sessionIds`）、`archivedSessionIds`、`state`
- `ctx.remote.session.state({sessionId}, signal)`：`RemoteResult<SessionState>`

过滤：

- 不在 `archivedSessionIds`
- `blank !== true`
- `origin !== 'subagent'`
- `agentAvailable !== false`（只读有 live agent 的会话）
- 按 `updatedAt` 倒序，最多 30 个

对每个会话：

- `state` 成功且 `pendingInput.length > 0` 才保留。
- `kind` 优先级：`approval` > `question` > `other`。
- `title`：`summary.title?.trim()`，否则 workspace title，否则 cwd basename，否则 `未命名会话`。
- `workspace`：`workspaces.items` 中包含该 sessionId 的 Workspace（path/title）；否则 `summary.cwd`。
- `project`：匹配 `today.projects[].workspace`（canonical 等值；或 cwd 位于该路径下）；未匹配为 `null`。
- `updatedAt`：`summary.updatedAt` → ISO/格式化。
- 单会话 `state` 失败静默跳过；只有列表明确 `agentAvailable=true` 且所有读取都失败才设置 error；Client 剥离该字段时冷会话无 state 视为空，不影响 tabs。

输出：

```json
{
  "status": "ready",
  "items": [
    {
      "sessionId": "...",
      "title": "实现订单接口",
      "kind": "approval",
      "workspace": "/abs/path",
      "workspaceTitle": "订单服务",
      "projectId": "orders" | null,
      "projectName": "订单服务" | null,
      "updatedAt": 1765...
    }
  ],
  "error": null
}
```

- 同一会话多个 pendingInput 只出一条，kind 取最高优先级。
- 不读 `state.queue` 内容，不读消息正文。

## 3. UI

在船长页面统计块与 tabs 之间增加一个 `section`：

- 标题：`需要你处理的会话` + count。
- 行：kind chip（审批/回答/输入）、会话标题、项目名或 workspace 标题（未匹配显示 `未注册项目`）、更新时间。
- 右侧 `打开会话` 按钮：`ctx.uiWorkspace.openSession(sessionId)`。
- 空态：`没有等待你输入的会话。`
- 扫描错误：`无法读取 DSH 会话状态` + 重试；不阻塞 tabs/决策。
- 加载中：轻量 `正在检查会话…`（可用 muted 文本）。
- 排序：approval 优先，其次 question，最后 other；同 kind 按 updatedAt 倒序。
- 样式沿用船长 DSH 页面 token/卡片；390px 行内换行，不横向滚动。
- 不自动关闭/切换 panel；只在用户点“打开会话”时导航。

## 4. 安全与行为

- 只展示标题/workspace/状态，不展示会话内容。
- 不自动回答 approval/question，不调用 session prompt/approval。
- 不把会话写进 `cs`；结构化决策仍由 `cs report`/`backlog` 提供。
- 被扫描的 session 不 retain、不打开历史；`state` 是 passive read。
- 扫描中 AbortController 在 panel 离开/组件卸载时 abort。
- 不修改 `cs`/SQLite/独立 cockpit。

## 5. 验证

- `portfolio-test` 8799 + 临时 DB 启动。
- 至少一个 DSH 会话（可由测试 profile 创建）验证：
  - 页面无会话待处理时显示空态；
  - 若有真实 approval/question 会话，显示行并可打开；
  - 扫描失败（临时 mock/断网/无 remote）显示错误但不阻塞 tabs。
- 若无法稳定制造 pendingInput，必须补一个纯函数单测（输入 session/workspace/state 快照，断言过滤、排序、映射），并说明 UI 行以代码走查为准。
- 390px/暗色/console 0 error；现有 tabs/拍板/R3/历史回归。
- 不改 web profile、8765、Rust。
