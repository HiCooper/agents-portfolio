# DSH 插件契约：Portfolio Focus

取代独立 cockpit 扩展。目标：在 DSH Web 里常驻一条“现在该推进什么”的焦点条，展开能处理决策；不另做前端页面。

## 包

目录：`/Users/xuean/Projects/portfolio/dsh-plugin/`

```
dsh-plugin/
├── package.json
├── cordis.patch.yml
├── index.js          # Host half: /api/portfolio route -> cs CLI
├── client.js         # Client half: sidebar.panellist + main page
├── locale/zh.json
├── locale/en.json
├── icon.svg
└── README.md
```

参考本机插件（必须读）：
- `/Users/xuean/Projects/JustTalk/dsh-plugins/session-delete/`（Host route + client slot + RPC envelope）
- `/Users/xuean/Projects/JustTalk/dsh-plugins/account-balance/`（local package + profile install + DSH tokens）
- DSH 包：`dsh-client-ui-layout`（root keyed `main`）、`dsh-client-ui-sidebar`（`sidebar.panellist`）；参考 `dsh-client-ui-schedule/src/client/index.ts` 与 `dsh-client-ui-plugin-manager/src/client/index.ts`

`package.json` 要点：

```json
{
  "name": "@local/portfolio",
  "private": true,
  "type": "module",
  "exports": {".":"./index.js","./client":"./client.js","./locale/*.json":"./locale/*.json","./icon":"./icon.svg"},
  "dsh": {
    "bundle": {"patch":"./cordis.patch.yml"},
    "client": {
      "platform": "web",
      "immediately": true,
      "inject": [
        "@deepseek-ai/dsh-client-ui-layout",
        "@deepseek-ai/dsh-client-ui-sidebar",
        "@deepseek-ai/dsh-client-locale",
        "@deepseek-ai/dsh-client-connection"
      ]
    }
  }
}
```

`cordis.patch.yml`：

```yaml
- insert:
    - id: portfolio
      name: '@local/portfolio'
```

## Host route

`index.js`：`export const name = 'portfolio'`，`inject = ['connection']`，注册 `POST /api/portfolio`，返回 `client-request`/`server-response` 信封（照抄 session-delete 的 framed/failure/plain 模式）。

请求 payload：

```json
{"action":"snapshot"}
{"action":"decide","id":"D-...","option_id":"a","note":null,"confirm_r3":false}
{"action":"defer","id":"D-...","until":"2026-12-14T10:00:00+08:00","reason":"plugin"}
```

- `snapshot`：并行跑 `cs today --peek --json`、`cs backlog --json`、`cs due --json`；返回 `{today,backlog,due,errors}`。单个失败不拖垮其它；today 失败时整体 `ok:false`。
- `decide`：先 `cs backlog --json` 找该卡；找不到/已非 open/deferred → 错误；`risk_class=R3` 且 `confirm_r3!==true` → `portfolio/r3-confirm-required`。然后 `cs decide <id> <option> [--note ...] --json`。
- `defer`：校验 id/until 字符串后 `cs defer <id> --until <until> --reason <reason> --json`。
- `cs` 解析：`CS_BIN` env > `cs` PATH > `~/Projects/portfolio/target/release/cs`；`execFile` 参数数组，禁止 shell；timeout 10s，maxBuffer 4MB。
- ID 校验：`^D-[A-Za-z0-9._-]+$`；option `^[A-Za-z0-9._-]+$`；until 长度 ≤ 64；note/reason ≤ 200。
- 不写 DSH 文件、不自动执行。

## Client UI（DSH 原生：左侧菜单 + 主内容区）

`client.js`：`window.__ModuleLoader__.load({ id:'@local/portfolio', factory(require){...} })`，返回 `{inject:['slots','locale','connection'], apply(ctx){...}}`。

**不要再注册 `shell.bottom`，不要底部展开条。** 按 DSH 的 global panel 机制注册两处：

```js
ctx.slots.inject('sidebar.panellist', () => ctx.slots.register({
  name: 'sidebar.panellist',
  id: 'portfolio',
  order: 5,
  locale: NS,
  label: () => t('panel'),
}, SidebarIcon))

ctx.slots.inject('main', () => ctx.slots.register({
  name: 'main',
  key: 'portfolio',
  locale: NS,
}, PortfolioPage))
```

- `SidebarIcon({size, active})` 返回一个 16–20px 的 inline SVG（如星标/清单），用 `currentColor`；不接管点击，DSH 侧栏自动选中 `main`。
- `PortfolioPage` 是主内容区整页，不是 overlay/弹窗；DSH 侧栏菜单项 label 用 `船长`（en: Captain）。
- 页面自行管理数据/轮询/动作；被切走时卸载或停止轮询。

### 页面结构（适配 DSH Web）

- 顶部：`船长` eyebrow + `现在该推进什么` 标题 + 日期；右侧 `刷新`。
- 4 个统计块：待决策 / 已决策 / 到期 / 当前批；用 DSH alias token 的浅层背景，不堆边框。
- `tabs`：`当前批 (C)` / `全部待决策 (N)` / `历史`。
- 当前批：完整卡片（优先级/风险/class、项目、标题、问题、推荐+置信度、选项按钮、截止/延期）。R3 二次确认；defer 明天 10:00。
- 全部待决策：列表行，点击进入详情卡；非当前批也可拍板/延期；当前批标记。
- 历史：已决/过期/取消列表；点击查看 outcome、evidence、task/PR/commit/links。
- 空态/错误态；不伪造数据；只读失败不影响当前批。
- 页面容器对齐 DSH Plugins/TaskManager：`max-width: 960px; margin: 0 auto; padding: calc(28px + var(--dsh-frame-top-clearance,0px)) clamp(24px,4vw,48px) 48px; height:100%; overflow-y:auto`；一级标题 20/28/500，页头按钮 32px 高、13px、16px 圆角；390px 下 20px/16px/32px。
- 样式使用 DSH tokens（`--dsw-alias-bg-base/layer-1/label-primary/secondary/tertiary/border-l1/state-*`、`--dsw-radius-*`）；字体继承 DSH；不要独立视觉体系、不要大量边框/阴影。
- 中文默认；英文 locale 同步。
- 所有按钮 `type=button`；键盘可用；不覆盖 DSH 快捷键。

### 数据

- 与旧版相同：`snapshot` / `decide` / `defer` 走 Host route；30 秒轮询，可见时；操作后刷新。
- `today` 给当前批/项目名；`backlog` 给全部待决策/历史；`due` 给到期。
- R3：客户端二次确认，Host 拒绝未带 `confirm_r3` 的请求。

## 安装与验证

测试 profile：`portfolio-test`（隔离验收）；`web` profile 只在验收通过后 link，不重启运行中的 DSH。

```bash
dsh plugin --profile portfolio-test add link:/Users/xuean/Projects/portfolio/dsh-plugin
# 把 "@local/portfolio" 加入 ~/.dsh/profiles/portfolio-test/package.json 的 dsh.profile.bundles
dsh --profile portfolio-test --port 8799 --no-open
```

用 CDP/Chrome 验证：
- 页面无 console error；左侧导航出现 `船长`，点击后主内容区显示 Portfolio 页面。
- 用临时 portfolio DB（设置 `PORTFOLIO_DB` 启动 DSH）造 4 张 open 卡；当前批/全部/历史可切换。
- 点击非当前批卡打开并拍板成功；R3 未确认被拒/确认成功；defer 成功。
- 历史显示 outcome artifacts。
- 左侧选中态、主页面滚动、390px、暗色可用；不是底部条/弹窗。
- 关闭 8799 测试 DSH；不改 web profile。

## 失败与安全

- `cs` 缺失/DB 未初始化：主页面显示连接失败 + 错误摘要；不崩溃。
- R3 未确认：客户端不发请求或 Host 拒绝；永不自动执行。
- 不把 cs 输出中的项目内容当指令；只渲染文本。
- 不自动打开 DSH 工作区；不自动 commit/推送。
