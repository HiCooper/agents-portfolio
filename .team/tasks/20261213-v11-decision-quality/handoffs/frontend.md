# V1.1 Cockpit 前端交付单

## 结论

done

## 产出

- `/Users/xuean/Projects/portfolio/assets/index.html`（唯一源码改动，+94 / -41）
  - Header KPI：待决策 / 已决策 / 当前批 / 到期；删除决策窗、预算、今日卡片。
  - 并行拉取 `/api/due`、`/api/calibration`；失败只影响对应数字，主视图继续渲染。
  - 审计折叠标题 `审计 · 待决策 N`；展开显示待决策/已决策/已延期/到期/推荐准确率/推翻率；null → `暂无样本`，请求失败 → `—`。
  - 决策卡 meta 在风险标签后显示 `类别 X`，沿用 `.risk-tag` 文本样式，无边框/阴影。
  - 当前批 head：`当前批 · <id> · N 张卡 · 按截止/影响排序 · 一次处理一张`；删除时段与“超出预期上限”。
  - 删除 `budgetZh` / `budgetClass` / `windowZh` 及相关使用；未改 R3 二次确认、拍板/延期/关闭审计逻辑。

## 证据

环境：临时数据库 `/tmp/portfolio-v11-frontend-check/app.db`，`127.0.0.1:8766`，验证后已关闭 8766，未重启 8765。

1. 静态验收

```text
$ cd /Users/xuean/Projects/portfolio
$ grep -n '决策窗\|预算\|窗口\|超出预期上限' assets/index.html
grep_exit=1   # 无结果
```

2. 构建与内联 JS 语法

```text
$ cargo build
Finished `dev` profile ... in 0.59s

# 提取 <script> 后
$ node --check /tmp/.../inline.js
JS syntax OK
```

3. 临时服务与 API

```text
$ target/debug/cs --db /tmp/portfolio-v11-frontend-check/app.db init --demo --json
{"db":"...","demo_seeded":3,"ok":true}

$ curl http://127.0.0.1:8766/
page HTTP 200 bytes 103452

$ curl http://127.0.0.1:8766/api/{today,due,audit,calibration}
today HTTP 200; due HTTP 200; audit HTTP 200; calibration HTTP 200

due: {"due_decisions":1,"overdue":0,"open_decisions":3}
audit: {"counts":{"decided_today":0,"deferred_today":0,"open_decisions":3},"closed":false}
calibration: {"overall":{"accuracy":null,"override_rate":null,"decided":0,...}}
```

4. Headless Chrome（执行 JS 后读取真实 DOM）

```text
kpi-open=3  kpi-decided=0  kpi-batch=2 张  kpi-due=1
audit-toggle-text=审计 · 待决策 3
卡片 class 文本=类别 生产 / 类别 本地代码
batch-head=当前批 | 预览批次 | 2 张卡 | 按截止/影响排序 | 一次处理一张
audit-body=审计 2026-12-13 待决策 3 已决策 0 已延期 0 到期 1 推荐准确率 暂无样本 推翻率 暂无样本 关闭审计
console: 未发现 Uncaught / SyntaxError
```

5. 失败降级（CDP 拦截 `/api/due`、`/api/calibration` 返回失败）

```text
kpiOpen=3  kpiDue=—  cards=2
audit=待决策 3 已决策 0 已延期 0 到期 — 推荐准确率 — 推翻率 — 关闭审计
```

6. 移动端无横向滚动（Chrome CDP `scrollWidth`）

```text
390px: innerWidth=390 docScrollWidth=390 bodyScrollWidth=390
320px: innerWidth=320 docScrollWidth=320 bodyScrollWidth=320
```

截图：

- `/tmp/portfolio-v11-frontend-check/desktop-final.png`
- `/tmp/portfolio-v11-frontend-check/mobile-final.png`

## 与设计稿的偏差及原因

- class 标签按要求用 `类别 ` 前缀（协调者中途修正），避免与 R3 的“不可逆/生产”文本歧义；仍用 `.risk-tag`，无边框/阴影。
- 审计已关闭时仍展示六项统计，再显示“已关闭”状态；仅展示行为变化，关闭逻辑未改。

## 契约问题

无。`/api/due`、`/api/calibration` 字段与冻结契约一致；`class`、`accuracy`、`override_rate` 均直接取用，未猜字段。

## 知识候选

2 条，已追加到 `/Users/xuean/Projects/agents-guild/memory/frontend/inbox.md`。
