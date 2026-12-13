# Task 20261212-cockpit-redesign — 页面按 cockpit 定位重做

## 目标

当前页面信息密度太低、缺少项目详情。按「本地高密度组合驾驶舱」重做交互与视觉：

- 10 秒内看清 3 个项目：目标、进行中事项、运行中 agent、待决策、风险
- 点开项目能看详情（目标/当前工作/agents/风险/待决策）
- 决策队列紧凑可拍板；审计可关闭
- 桌面高密度、移动端单列；不做营销大盘

## 范围

做：

- 交互设计：信息架构、布局、项目详情交互、密度、键盘、状态、刷新
- 视觉设计：层级、排版、间距、色彩、组件状态、亮/暗色、响应式
- 前端实现：重写 `assets/index.html`（内联 CSS/JS，无 CDN/依赖），接入现有 API
- 后端数据：goal/current_work/agents/agents_running/reported_at（并行任务）
- 测试更新、页面验证

不做：

- 不改 `cs` 命令语义/API 协议（除数据字段扩展）
- 不做远程/登录/多用户
- 不做自动决策/通知
- 不引入前端框架/构建步骤

## 验收标准

- [ ] 首屏 1440×900 内能看到 3 个项目的 target/work/agents/待决策/风险
- [ ] 项目详情可展开/切换，显示 goal、current_work、agents（role/status/task）、risks、open decisions、reported_at
- [ ] 决策队列显示 1–3 张卡，推荐/默认/证据/选项；可批准/拒绝/延期；R3 二次确认
- [ ] 审计面板可关闭；已关闭显示状态
- [ ] 空项目/quiet/doctor error/API error 有明确状态
- [ ] 键盘可用：项目切换、卡片选择、刷新（具体键位由交互设计定）
- [ ] 桌面高密度；移动端单列无横向滚动
- [ ] 页面无外部 CDN/字体；无自动决策
- [ ] 原有测试通过 + 新增 UI/数据测试
- [ ] 页面重启后可用

## 约束

- 页面单文件、内联资源；不引入构建步骤
- 数据来自 `/api/today`、`/api/audit`、`/api/doctor`；不新增前端状态源
- 设计文档放 `.team/tasks/20261212-cockpit-redesign/design/`
- 不 commit/安装；默认 DB 可重置为 demo

## 角色

- **interaction-designer**：信息架构、wireframe、交互规则
- **visual-designer**：视觉系统、密度、组件状态、响应式
- **frontend**：实现
- **backend**：项目详情数据（并行任务 `20261212-cockpit-project-data`）
- **coordinator**：brief、验收、复盘
