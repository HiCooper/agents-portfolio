# Plan — M3 真实项目闭环

## 拆解

| # | 工作 | 角色 | 依赖 | 状态 |
|---|---|---|---|---|
| 1 | migration 003 + workspace + `cs open` + backlog + outcome artifacts + API + tests/docs | backend | 契约冻结 | done (110 tests) |
| 2 | DSH 插件：左侧菜单 + 主内容区页面；当前批/全部/历史 + 拍板/R3 | frontend | #1 CLI 可用 | done (CDP verified) |
| 3 | portfolio-test profile 安装与左侧菜单/主页面走查; web profile link | coordinator | #2 | done |
| 4 | 复盘、onboarding/team-mode 文档、知识沉淀 | coordinator | #3 | done |

## 分派

### #1 backend

- 任务卡：`.team/tasks/20261213-m3-real-project/task.md`
- 契约：`.team/tasks/20261213-m3-real-project/contracts/m3.md`
- 写入范围：`src/**`、`migrations/**`、`tests/**`、`README.md`、`ROADMAP.md`
- 禁止：`assets/index.html`、agents-guild 正式知识、commit/push/install
- 验收：110 tests、2→3 迁移、workspace、open、backlog、artifacts、API

## 验收记录（M3）

- backend 110 tests；workspace/open/backlog/artifacts 手工冒烟通过。
- DSH 插件 `portfolio-test` CDP：左侧“船长”菜单 + 主内容区页面，960px/20/28/500，tabs、R3、非当前批拍板、历史 artifacts、390px/暗色、console 0 error。
- `web` profile 已 link `@local/portfolio`；需要重启 DSH web 进程后加载。
- 独立 cockpit 未做 M3 扩展；8765 已重启到 M3 release（doctor ok）。
