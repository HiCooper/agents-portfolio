# Run — M3 真实项目闭环 + DSH 插件

- 日期：2026-12-13
- 任务卡：`.team/tasks/20261213-m3-real-project/task.md`
- 结果：**done**（后端 110 tests；DSH 插件在隔离 profile 验收通过；web profile 已 link，重启 DSH 生效）

## 目标

让 portfolio 接住真实项目：workspace、`cs open`、全部 open/历史 backlog、outcome 回链 task/PR/commit；把“现在该推进什么”作为 DSH 插件嵌入，而不是继续扩展独立 cockpit。

## 角色与轮次

| 角色 | 轮次 | 交付 |
|---|---|---|
| backend | 1 | migration 003、workspace、`cs open`、backlog/API、outcome artifacts、110 tests |
| frontend | 3 | `dsh-plugin/` Host route + 左侧“船长”菜单/主内容区页面；test profile 安装/CDP 走查 |
| coordinator | 1 | 契约转向 DSH、插件知识、web profile link、文档/验收 |

## 关键决策

- 用户明确：**不做独立 cockpit M3 扩展**；改为 DSH 插件 `@local/portfolio`。
- 插件使用 DSH 左侧“船长”菜单 + `main` 主内容区页面；数据经 Host route 调 `cs` CLI，不依赖 8765。
- R3 双层保护：客户端二次确认 + Host 拒绝未带 `confirm_r3` 的 R3 decide。
- 测试 profile 独立（`portfolio-test`），不动运行中的 web/8765。

## 验收证据

- `cargo test`：110（31 单元 + 79 集成），0 failed。
- 临时库：workspace canonical 路径、`cs open` 打印/exec（stub cwd=workspace、参数 web、立即返回）；backlog open+deferred+history；outcome artifacts task/PR/commit/link。
- 插件 CDP：左侧菜单出现“船长”，点击进入主内容区页面；tabs 当前批/全部/历史；非当前批卡拍板；R3 未确认被拒/确认成功；延期；历史 artifacts；390px 无横向滚动；暗色；console 0 error。
- 截图：`/tmp/portfolio-plugin-page-shots/30-page-batch.png`、`31-page-all-pending.png`、`33-page-r3-confirm.png`、`34-page-history-detail.png`、`35-page-narrow-390.png`、`36-page-dark-390.png`。
- web profile 已 `dsh plugin --profile web add link:...`，`dsh.profile.bundles` 含 `@local/portfolio`；DSH 重启后加载。
- 未修改 `assets/index.html`、`src/**`（本轮插件）、运行中的 8765、web profile 代码。

## 知识处理

- backend：R-023 多版本迁移循环、R-024 长驻子进程 stdio、C-012 canonicalize 路径。
- frontend：R-009 轮询 slot 的 t 用 ref、R-010 DSH 左侧菜单+main、P-001 底部条方案 deprecated、P-002 DSH 页面布局、C-002 UI+Host 双层安全验证。
- M3.1：R-011 Client 行字段差异、R-012 remote namespace inject、P-003 apply 级提醒 store。
- 角色 inbox 已清空。

## 遗留

- 需要重启用户当前的 DSH web 进程，插件才会加载；重启会中断当前 DSH 对话，未擅自执行。
- DSH 内部 session id 没有回链；插件只负责 workspace 打开命令与主页面。
- 独立 cockpit 保留为走查/备用，不再扩展。
- 未 commit / 未 push。
