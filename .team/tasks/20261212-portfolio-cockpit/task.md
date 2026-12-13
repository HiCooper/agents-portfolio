# Task 20261212-portfolio-cockpit — `cs serve` 本地 cockpit

## 目标

新增 `cs serve`：在 `127.0.0.1` 启动一个单页 cockpit，读 `cs` 的组合/决策/审计，支持在页面上批准/拒绝/延期和关闭审计。页面替代 `/portfolio` 的“看 + 拍板”，不替代项目会话上报和提醒。

## 背景

- `/portfolio` 是 pull：每次要看决策都要进 Claude 调 skill。
- 用户希望“需要的时候打开一个页面看一眼”，并能在页面上直接拍板。
- 已有 CLI/DB/生命周期/onboarding；页面是薄层，不新增状态。

## 范围

做：

- `cs serve [--port 8765] [--open]`：只绑定 127.0.0.1，打印 URL，前台运行
- `GET /`：单页 HTML（内联 CSS/JS，无 CDN、无构建）
- `GET /api/today`：组合 + attention + next_batch + warnings（只读，不写 planned batch）
- `GET /api/audit` / `GET /api/doctor`
- `POST /api/decide` / `POST /api/defer` / `POST /api/audit/close`
- CSRF token；POST 必须带 `X-CSRF-Token`
- R3 决策必须带 `confirm_r3: true`（页面二次确认）
- `cs today --peek` / `cs next --peek`：只读规划，不写 batches/attention/events
- 页面：3 个项目 lane、attention、下一批决策卡、证据/推荐/默认、批准/拒绝/延期、审计面板、空/quiet/doctor error 状态
- 30 秒自动刷新；无自动决策
- 测试 + README

不做：

- 不做远程访问/多用户/登录
- 不做通知/daemon/定时提醒
- 不做 LLM 页面
- 不新增 SQLite schema

## 验收标准

- [ ] `cs serve` 只在 127.0.0.1 监听；默认 8765；`--port` 可改
- [ ] `GET /` 返回完整页面；无外部 CDN/网络依赖
- [ ] `GET /api/today` 返回合法 JSON；不新增 batches/attention 行
- [ ] `POST` 缺 CSRF → 403；带 token → 成功
- [ ] R3 决策不带 `confirm_r3` → 400；带 true → 成功
- [ ] decide/defer/audit close 写入后，页面/API 反映新状态
- [ ] 空项目、quiet、doctor error、审计已关闭均有明确 UI 状态
- [ ] 页面不自动拍板、不自动执行默认动作
- [ ] `cargo test` 全绿（含 peek 只读、CSRF、R3、decide/defer/audit）
- [ ] README 含 serve 用法、安全边界、页面说明

## 约束

- Rust 1.99；可加 HTTP 依赖（`tiny_http` 或 `axum`）与 CSRF 随机源
- 不新增 schema；复用现有 CLI/DB 语义；不直接写 SQL（优先复用命令函数；允许调用当前 binary 的 `--json` 子命令）
- 不 commit、不安装、不动默认 DB（测试用临时 DB）
- 页面单文件、内联资源、无外部字体/CDN

## 涉及角色

- **backend**：serve/API/UI/tests/README
- **coordinator**：契约、HTTP 验收、页面检查、复盘

## 参考

- 契约：`.team/tasks/20261212-portfolio-cockpit/contracts/cockpit-spec.md`
- CLI：`README.md`
- 项目知识：`.team/knowledge/INDEX.md`
