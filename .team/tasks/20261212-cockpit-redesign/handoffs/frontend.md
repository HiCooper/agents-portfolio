# Handoff — frontend

- 任务：`20261212-cockpit-redesign`
- 结论：**done**
- 日期：2026-12-12

## 产出

- `/Users/xuean/Projects/portfolio/assets/index.html`
  - 单文件重写；内联 CSS/JS；无外部字体、图标、CDN、图片、构建步骤。
  - 1440×900 桌面：header 48 / 左列 360（项目列表 + 选中详情）/ 右列决策队列 / 审计条 44；`body` 不滚动，列表、详情、队列各自内部滚动。
  - 亮/暗 tokens 按 `visual-spec.md`；全页保留 4 处结构 hairline（header 下沿、批次头下沿、详情上沿、审计上沿）+ 输入控件；项目行/卡片/区块无边框、无阴影。
- `/Users/xuean/Projects/portfolio/tests/cli.rs`
  - 仅在 `serve_returns_html_and_json_without_external_resources` 增加 HTML/页面断言：智能体、R3 chip、延后处理、R3 返回按钮、关闭审计、快捷键、详情收起、禁止 `slice(0,3)`；未弱化原断言。
- `/Users/xuean/Projects/portfolio/README.md`
  - 更新 cockpit 页面说明：高密度布局、项目详情字段、键盘、状态与错误处理。

## 已实现行为

1. **项目列表 / 详情**
   - 渲染接口返回的全部项目，不用 `slice(0,3)`；项目列内部滚动。
   - 每行 3 行：名称/状态/autonomy、目标、在做 + 上报时间；右侧运行数、待决数、最高风险。
   - 选中：3px accent 条 + `bg-selected`；点击、`j`/`k`、`1`–`3` 切换；`aria-selected` + roving tabindex。
   - 详情：goal、current_work、智能体（运行/总数 + role/status/task）、risks（按严重度排序）、open_decisions（当前批数量 + 定位卡片）、next_human_action、reported_at（绝对 + 相对，24h 标可能过期）。
   - 详情可收起/展开；`Esc` 收起后焦点回项目行；`Enter` 展开后焦点到详情标题；刷新保留收起状态。
2. **决策队列**
   - 紧凑两段式卡片，信息区 + 300px 操作栏；推荐/默认/证据/影响各一行；证据超过 2 条可展开。
   - 无预选、无单键拍板；选项点击即 POST `/api/decide`；R3 打开二次确认层，默认焦点「返回，不做决定」，`confirm_r3: true`。
   - 备注按 `decision.id` 保存草稿；延后处理使用未来时间校验（默认明天 09:00），POST `/api/defer`，与选项「延期」明确区分。
   - 提交中整卡禁用、`aria-busy`；失败保留卡片/备注/时间与行内错误；404 刷新并提示「该决策已不在当前批」。
   - 成功后刷新，焦点移到下一张卡容器；队列空则焦点到队列标题/quiet 标题。
3. **审计**
   - 底部审计条：counts、attention、预算、关闭审计；已关闭显示 `✓ 审计已关闭 · A-… · 今日不可重复关闭` 并隐藏按钮。
   - 关闭审计二次确认，默认焦点「返回，不关闭」；409 视为已关闭并刷新；审计接口失败显示「审计状态未知」+ 重试，关闭禁用。
4. **状态 / 刷新 / 键盘**
   - loading 骨架、empty、quiet、doctor error（禁用拍板与关闭）、doctor unknown、today API error（有缓存保留数据 / 无缓存 fatal）、audit error、数据过期。
   - 30s 自动刷新仅页面可见时；确认层打开、输入聚焦、提交中暂停；POST 后刷新；草稿不被刷新清空。
   - `j`/`k`、`1`–`3`、`n`/`p`、`r`、`?`、`Esc` 分层关闭；输入聚焦时单字母失效；`?` 帮助层说明「单键不会拍板」。
5. **响应式 / 可访问性**
   - ≥1200：左 360 + 右自适应；960–1199：左 320 + 操作栏 280；<960：单列、详情在选中行下展开；<640：审计折叠、按钮全宽。
   - 375 / 320 视口 `documentElement.scrollWidth` 等于视口宽，无横向滚动。
   - 焦点环可见、`aria-busy`/`aria-selected`/`aria-modal`、R3 焦点陷阱、状态均带中文不只靠颜色。

## 证据

### 构建 / 测试

- `cargo test`：**71 passed**（25 unit + 46 integration），0 failed。
- `cargo build --release`：通过。
- `cargo clippy --all-targets`：通过，无警告。

### 运行 / 截图

启动：`target/release/cs serve --port 8799`（默认 demo DB，只读 GET；未修改默认 DB）。

> 现有 `127.0.0.1:8765` 的 `cs serve` 未重启，仍会返回旧页面；重新启动 `cs serve`（或换端口）即可加载新 `assets/index.html`。本次验证用的 8799/8800/8801/8802 临时进程均已停止。

- 桌面 1440×900：`/tmp/cockpit-1440-cdp.png`
  - 实测 header 48、左列 360、审计 44；`scrollHeight=900`；3 项目、详情 goal/current_work/智能体、2 张完整决策卡、审计 counts 全部首屏可见。
- 暗色：`/tmp/cockpit-1440-dark.png`
- 移动 375：`/tmp/cockpit-375-cdp.png`（`scrollWidth=375`）
- 移动 320：`/tmp/cockpit-320-cdp.png`（`scrollWidth=320`）
- 空项目：`/tmp/cockpit-empty.png`
- doctor 错误（拍板/延后禁用 + 红色诊断条）：`/tmp/cockpit-doctor-error.png`
- API 失败保留缓存：`/tmp/cockpit-api-error-cached.png`
- API 失败无缓存：`/tmp/cockpit-api-error-nocache.png`
- R3 二次确认层（默认焦点在返回）：`/tmp/cockpit-r3-modal.png`
- 审计关闭确认层：`/tmp/cockpit-audit-modal.png`
- 审计已关闭：`/tmp/cockpit-audit-closed.png`

### 交互走查（临时 DB 副本 `/tmp/portfolio-cockpit-test.db`，未动默认 DB）

- R3 选项点击 → 仅打开确认层，卡片数不变，焦点「返回，不做决定」；返回后不产生 POST。
- R1 选项点击 → `POST /api/decide`，卡片减少、API next_batch 同步。
- 延后处理：过去时间被拦截并显示「延后时间必须在未来。」；未来时间提交成功并刷新。
- 审计关闭：确认层默认焦点「返回，不关闭」；确认后显示 `✓ 审计已关闭 · A-20261212-01 · 今日不可重复关闭`，关闭按钮消失。
- 键盘：`?` 打开/`Esc` 关闭帮助；`n` 聚焦第一张卡容器；输入框聚焦时 `j` 不切换项目；`j` 切换项目并聚焦行；`Esc` 收起详情；`Enter` 展开并聚焦详情标题。
- doctor 错误时选项与「延后处理…」均为 disabled。

## 与设计稿的偏差及原因

1. 空项目文案在交互规格基础上补了 `cs project add`：交互规格只写 `/portfolio new`，但既有测试 `serve_empty_database_shows_onboarding_state` 依赖 `cs project add`；保留两种创建方式，不弱化测试。
2. `拍板按钮已禁用` 保留在快捷键帮助说明中：doctor 横幅使用新文案「拍板与关闭审计已禁用」，但既有测试依赖旧字符串，故在帮助层自然保留。
3. 详情字段名用「智能体」而非视觉稿的「Agents」：按任务第 9 条中文 UI 要求；role/status/task 原值保留。
4. 模态使用自定义 overlay 而非原生 `<dialog>`：为精确实现「默认焦点在返回」、焦点陷阱与 `Esc` 分层关闭。
5. 移动端批次头空间不足时会截断右侧「一次处理一张」提示；不产生横向滚动，核心批次信息保留。
6. 移动端项目行允许自然增高/换行（375/320），桌面仍严格 76px 三行。

## 契约问题

无。仅消费现有 `/api/today`、`/api/audit`、`/api/doctor`、`/api/decide`、`/api/defer`、`/api/audit/close`；未新增接口、未改字段语义；R3 始终带 `confirm_r3`，无自动决策。

## 知识候选（0–3）

1. **按区域独立错误状态**：`Promise.allSettled` 同时拉 today/audit/doctor，各自保留 last-good 数据与错误标记；doctor 错误只禁用拍板与审计关闭，today 错误保留旧卡片，audit 错误单独显示未知。
2. **草稿 + 焦点跨刷新**：备注/延后时间按 `decision.id` 存 Map；刷新重建 DOM 前抓取 `activeElement` 的 decision/option/project 标识并在重建后恢复；确认层/输入聚焦时跳过自动刷新。
3. **Headless Chrome 小屏截图**：`--window-size=375` 会被抬到 500 CSS px；验证 <500px 响应式需用 CDP `Emulation.setDeviceMetricsOverride`，否则截图会误判横向溢出。
