# Backend handoff — 20261212-portfolio-cockpit

## 结论

done（含复审修复）。`cs serve` 本地 cockpit、只读 `--peek`、CSRF/Host/R3 门禁、批次连续性、页面与测试全部落地；`cargo test` 65 tests 全绿，clippy 0 warning，release 构建通过。

## 产出

### 命令

- `cs serve [--port 8765] [--open]`：只绑定 `127.0.0.1`，前台运行；启动打印 `cs serve listening on http://127.0.0.1:<port>/`；`--open` 在 macOS 调 `open`。
- `cs today --peek [--json]` / `cs next --peek [--json]`：只读规划，不写 `batches` / `attention_days` / `events`，不 stamp `decisions.batch_id`。

### HTTP API

| 方法 | 路径 | 行为 |
|---|---|---|
| GET | `/` | 单页 HTML（内联 CSS/JS，无 CDN/外部字体），注入 `<meta name="csrf-token">`，`Cache-Control: no-store` |
| GET | `/api/today` | `cs today --peek --json` |
| GET | `/api/audit` | `cs audit --json` |
| GET | `/api/doctor` | `cs doctor --json`（退出码 2 但有 JSON 时仍返回 200，供页面渲染 errors） |
| POST | `/api/decide` | peek 校验存在 → R3 `confirm_r3` → `cs next --json` → `cs decide ... --json` → 返回 today peek |
| POST | `/api/defer` | peek 校验存在 → `cs next --json` → `cs defer ... --json` |
| POST | `/api/audit/close` | `cs audit --close [--note] --json`；已关闭返回 409 + CLI 原文 |

错误统一 `{"ok":false,"error":"..."}`。CSRF 缺失/错误 403；Host 非 `127.0.0.1:<port>` / `localhost:<port>` 403；R3 无确认 400 `R3 requires explicit confirmation`；请求体上限 64 KiB；不设 CORS/Cookie。

### 文件

- `Cargo.toml` / `Cargo.lock`：新增 `axum 0.8.9`、`tokio 1.54.1`（net+rt）、`getrandom 0.4.4`
- `src/cli.rs`：`Serve { port, open }`、`Today/Next { peek }`
- `src/commands/mod.rs`：路由 serve / peek
- `src/commands/serve.rs`：HTTP server、token、Host/CSRF、CLI 子进程复用、错误映射
- `src/commands/today.rs`：peek 走只读 attention；today/next 统一先恢复当前批
- `src/commands/next.rs`：抽出 `collect_candidates` / `focus_active`，新增 `peek_next_batch`；新增 `today_batch` / `current_batch`（批次连续性）
- `src/db.rs`：`load_attention_readonly`（不建 attention 行）
- `src/render.rs`：peek 批次人类输出显示 `peek`
- `assets/index.html`：单页 cockpit（3 lanes、决策卡、推荐/默认/证据/选项、批准/拒绝/延期、审计、空/quiet/doctor error、30s 刷新、R3 二次确认、无自动决策）
- `tests/cli.rs`：新增 8 个集成测试（peek 只读、空库、HTML/JSON、Host/CSRF/JSON、R3、decide/defer/audit、空项目引导、批次连续性）
- `README.md`：serve 用法、安全边界、页面说明、命令表与测试说明

## 证据

```text
$ cargo test
test result: ok. 24 passed (unit)
test result: ok. 41 passed (tests/cli.rs)

$ cargo clippy --all-targets -- -D warnings
exit=0

$ cargo build --release
exit=0
```

真机 HTTP（release binary + 临时 DB + 随机端口）：

```text
peek counts before: 0|0|1   (batches|attention_days|events)
peek counts after:  0|0|1
GET / => 200
GET /api/today => 200
POST /api/decide (no CSRF) => 403
GET /api/today (Host: evil.example) => 403
POST /api/decide R3 no confirm => 400
POST /api/decide R3 confirm    => 200
POST /api/defer                => 200
POST /api/audit/close          => 200
POST /api/audit/close again    => 409
DB: D-DEMO-001 deferred, D-DEMO-002 decided, D-DEMO-003 open; audit A-20261212-01
```

复审修复后的批次连续性（临时 DB，release binary）：

```text
$ cs next --json
B-20261212-01 planned demo-c [D-DEMO-002, D-DEMO-003]
$ cs decide D-DEMO-002 approve
$ cs today --peek --json
B-20261212-01 active demo-c [D-DEMO-003]        # 同批，页面不再丢卡
$ cs decide D-DEMO-003 backoff
$ cs today --peek --json
null planned demo-b [D-DEMO-001]                # 前一批 done 后才切项目
peek 前后 batches|attention|events 不变

HTTP: POST /api/decide R3 confirm => 200；随后 GET /api/today 仍为
B-20261212-01 active [D-DEMO-003]；POST /api/defer D-DEMO-003 => 200
（剩余卡不再 404），批 done 后页面切到 demo-b。
```

### 批次选择规则

1. `today` / `next`（peek 与非 peek）都先调 `today_batch` → `current_batch`。
2. 候选批：`type='decision' AND status IN ('active','planned')`，剩余卡需 `status IN ('open','deferred')`、项目 `active`、且 `decisions.batch_id` 为空或等于该批（归属过滤，旧 planned 行不会拉回旧卡）。
3. 排序：`active` 优先；同状态按 `(date, window, id)` 降序（最新窗口优先），确定性。
4. focus 生效时，含非 P0 卡的批不算当前批，交给 planner 重建。
5. `--peek` 只读返回；非 peek 复用当前批时只回写 `batch_id` 并清理重复 planned 行，不新建批次。

## 契约变更

无。实现与 `contracts/cockpit-spec.md` 一致；`today`/`next` 仅新增可选 `--peek`，原行为不变。`--db` 为全局参数，serve 内所有子命令显式透传同一路径（并移除 `PORTFOLIO_DB` 干扰）。

## 未决与风险

- decide/defer 通过启动当前 binary 的 `--json` 子命令复用语义，每次请求一次进程；本地单用户可接受，未做进程复用。
- `/api/decide` 与 `/api/defer` 按契约只在 `today --peek` 的 `next_batch.decisions` 内查找；当前批的剩余 open/deferred 卡都在其中，不在当前批的 decision 仍返回 404。
- `POST /api/decide` 成功后才重新 peek；若二次 peek 失败，响应仍为 `ok:true`，`today` 带错误对象，页面随后自行刷新。
- `GET /api/audit` 等价 `cs audit --json`，会按既有语义确保当天 attention 行存在（非 peek 路径）。
- 未做浏览器端 E2E（无 Playwright）；页面交互通过静态检查 + API 集成测试覆盖。

## 知识候选

1. 本地单用户 HTTP 层复用 CLI：用 `current_exe` 调 `--json` 子命令，能保证 serve 与 CLI 校验/事务语义完全一致；代价是每请求一进程，适合本地单用户。
2. 只读规划要同时覆盖 `attention_days` 与 `batches`：`today` 非 peek 会 `INSERT OR IGNORE` attention，peek 必须换 `load_attention_readonly`，否则“只读”名不副实。
3. CSRF token 注入静态 HTML 时，用启动期一次性 `replace` 占位符，避免每请求替换；同时 Host 白名单必须用实际绑定端口（`--port 0` 时尤其）。
