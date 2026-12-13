# Cockpit Spec — `cs serve`（冻结）

## 1. 命令

```bash
cs serve [--port 8765] [--open]
```

- 只绑定 `127.0.0.1`；不提供 `--host`，不做远程访问。
- 默认端口 8765；`--port` 可改；`--open` 可选（macOS 用 `open` 打开）。
- 前台运行，Ctrl-C 退出；启动时打印 `http://127.0.0.1:<port>/`。
- 无登录、无多用户；仅本机单用户。

## 2. 只读 peek

新增：

```bash
cs today --peek --json
cs next --peek --json
```

- 输出结构与 `today`/`next` 相同，但**不写** `batches` / `attention_days` / `events`。
- `next_batch.id` 可为 `null`；`decisions[].batch_id` 可为 `null`。
- 页面刷新只调用 peek，避免后台轮询不断创建 planned batch。
- `--peek` 与 `--json` 可组合；`--peek` 不带 `--json` 时输出人类可读摘要。

## 3. API

所有响应 JSON；错误 `{"ok":false,"error":"..."}`，HTTP 4xx/5xx。

### GET `/`

返回单页 HTML；`Content-Type: text/html; charset=utf-8`；`Cache-Control: no-store`。

### GET `/api/today`

等价于 `cs today --peek --json`。

### GET `/api/audit`

等价于 `cs audit --json`。

### GET `/api/doctor`

等价于 `cs doctor --json`。

### POST `/api/decide`

Body：

```json
{"id":"D-...","option_id":"approve","note":"...","confirm_r3":true}
```

- 缺 CSRF header → 403。
- 先 `cs today --peek --json` 找到该 decision；不存在 → 404。
- `risk_class == R3` 且 `confirm_r3 != true` → 400 `R3 requires explicit confirmation`。
- 调用 `cs next --json`（规划批次）→ `cs decide <id> <option> --note ... --json`。
- 返回 `{"ok":true,"decision":...,"today":<today peek>}`。
- 不自动执行默认动作；只记录人工选择。

### POST `/api/defer`

Body：`{"id":"D-...","until":"ISO8601","reason":"..."}`；同样 CSRF；先 peek 校验存在 → `cs next --json` → `cs defer`；返回 `{"ok":true,"today":...}`。

### POST `/api/audit/close`

Body：`{"note":"..."}`；CSRF；调用 `cs audit --close --note ... --json`；已关闭时返回 CLI 的错误原文（409 或 400）。

## 4. CSRF / 安全

- 启动时生成随机 token（至少 32 hex）；注入 HTML `<meta name="csrf-token" content="...">`。
- 所有 POST 必须带 `X-CSRF-Token`，否则 403。
- 只绑定 127.0.0.1；检查 `Host` 为 `127.0.0.1:<port>` 或 `localhost:<port>`，否则 403。
- `Cache-Control: no-store`；不设置 CORS；不写 cookie。
- 请求体限制（如 64 KiB）；JSON 解析失败 → 400。
- 不做远程访问；README 明确说明。

## 5. 页面

单文件 `assets/index.html`（内联 CSS/JS；无 CDN/外部字体/构建）。

### 结构

1. **Header**：日期、attention（`windows_used/decision_windows`、`cards_used`、`budget_status`）、下一个 touchpoint、最后刷新时间、手动刷新按钮。
2. **项目 lanes**：每个项目一行/卡片：id/name、autonomy、status、summary、next_human_action、open_decisions。paused/queued 也显示，archived 可隐藏。
3. **下一批**：batch 的 window/project/cards 数；每张决策卡：
   - ID/项目/标题
   - priority/impact/reversibility/deadline/time_to_decide
   - question
   - recommendation（option + rationale + confidence）
   - default_action（option/time/requires_human）
   - evidence（条数 + 摘要 + verified 标记）
   - options（label + tradeoffs）
   - 按钮：推荐项、其他选项、Defer；note 输入；Defer 时间输入
   - R3 红色标记；点击需二次确认；不自动选中
4. **审计面板**：`cs audit` counts/attention；未关闭时 Close 按钮 + note；已关闭显示 audit id。
5. **状态**：
   - 无项目 → 提示 `/portfolio new` 或 `cs project add`
   - quiet → “Nothing needs you”
   - doctor errors → 顶部红色 banner；可显示但禁用拍板按钮
   - API 错误 → 顶部提示，保留上次数据
6. **刷新**：每 30 秒 GET `/api/today`；页面不可见时暂停（`document.visibilityState`）；POST 后立即刷新。
7. **无自动决策**：页面只发用户点击的 POST；不自动执行默认动作。

### 视觉

- 系统字体；浅色/深色跟随 `prefers-color-scheme`；移动端单列。
- 决策卡是主视觉；项目 lanes 是次要信息；不要做成数据大盘。
- 不引入外部资源。

## 6. 实现约束

- 可复用现有命令函数；也可以调用当前 binary 的 `--json` 子命令。二者都必须使用同一 DB 路径（`serve --db` 透传）。
- 不允许直接写 SQLite 或复制业务校验；决定/延期/审计必须走现有 CLI 语义。
- HTTP 依赖可选 `tiny_http`（推荐，同步轻量）或 `axum`；CSRF 随机源可用 `rand`/`getrandom`。
- `--peek` 在 `today`/`next` 内部复用 planner，但跳过 batch upsert 与 attention 行创建。
- 不修改 schema。

## 7. 测试

1. `today --peek`：临时 DB，调用前后 `batches`/`attention_days` 行数不变。
2. `next --peek`：同上；有 open decision 时返回卡，不建 batch。
3. serve 启动：临时 DB + 端口 0 或固定测试端口；GET `/` 200 HTML；GET `/api/today` 200 JSON。
4. POST `/api/decide`：无 CSRF 403；有 token 200；DB 中 decision decided；attention 更新。
5. R3：无 `confirm_r3` 400；有 true 200。
6. POST `/api/defer`：200；decision deferred。
7. POST `/api/audit/close`：200；audit 写入；重复 4xx 且错误原文。
8. Host/CSRF 校验：错误 Host 403；错误 token 403。
9. 空项目：API today 返回空 projects；页面有引导文案（HTML 静态检查）。
10. `cargo test` / `cargo build --release` / `cargo clippy` 通过。

## 8. README

新增：

```bash
cs serve
# http://127.0.0.1:8765/
```

说明：本地 only、可拍板、R3 二次确认、无远程/登录、页面不自动决策、需要项目会话 `cs report` 才有数据。

## 9. 非目标

- 不做远程访问、多用户、登录、CORS、HTTPS。
- 不做通知/定时提醒。
- 不做 LLM 聊天。
- 不做自动调度/自动执行默认动作。
- 不新增 SQLite schema。
