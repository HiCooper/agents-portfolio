# Frontend 交付单 — M3 DSH 原生页面（船长）

## 结论

**done**。用户否定了底部条形态后，客户端已改为 DSH 原生 **左侧导航 + 主内容区整页**。Host route / `cs` CLI 数据层保持不变；`shell.bottom`、收起/展开条、弹窗代码已全部删除。未触碰 web profile、8765、`assets/index.html`、`src/**` 与 migrations。

## 产出

`/Users/xuean/Projects/portfolio/dsh-plugin/`：

| 文件 | 说明 |
| --- | --- |
| `package.json` | `@local/portfolio`；`dsh.client.inject` 含 ui-layout、**ui-sidebar**、locale、connection |
| `cordis.patch.yml` | Host 插件 insert，不变 |
| `index.js` | Host `POST /api/portfolio`：snapshot / decide / defer；`execFile` 参数数组、10s、4MB；CS_BIN → PATH → release；R3 服务端校验 |
| `client.js` | `sidebar.panellist` 船长入口 + `main` key `portfolio` 整页；4 统计块、当前批/全部/历史、拍板、延期、R3 二次确认、历史 artifacts、30s 轮询、空/错态、390px/暗色 |
| `locale/zh.json`、`locale/en.json` | 元数据：船长 / Captain，原生页面描述 |
| `icon.svg` | 插件图标 |
| `README.md` | 原生页面、数据路径、安装与安全边界 |

客户端实现要点：

- 注册：
  - `ctx.slots.inject('sidebar.panellist', () => ctx.slots.register({ name:'sidebar.panellist', id:'portfolio', order:5, label:() => t('panel'), locale:NS }, SidebarIcon))`
  - `ctx.slots.inject('main', () => ctx.slots.register({ name:'main', key:'portfolio', locale:NS }, PortfolioPage))`
- `SidebarIcon({size, active})` 返回 20×20 inline SVG，`currentColor`，不接管点击；DSH 侧栏负责按钮、选中态和 panel 切换。
- 页面容器（对齐 DSH Plugins/TaskManager 节奏）：`max-width:960px; padding:calc(28px + var(--dsh-frame-top-clearance,0px)) clamp(24px,4vw,48px) 48px; height:100%; overflow-y:auto`；390px 下 `20px + clearance / 16px / 32px`。
- 主标题 `20px/28px/500`；页头按钮 `32px` 高、`13px` 字、`16px` 圆角。
- 4 统计块：待决策 / 已决策 / 到期 / 当前批。
- class 徽标中文/英文映射（综合/本地代码/测试文档/依赖补丁/开发配置/架构/数据模型/对外/生产）；outcome 映射（成功/失败/部分完成/已回滚）。
- 轮询仅在 panel 被选中且页面可见时运行；`trRef` 持有最新 `t`，`load` 依赖保持稳定，避免自激。
- 页面不是 overlay：实测 `position: static`，且 `[data-shell-bottom]` 内无 portfolio 节点。

## 安装与启动（已执行）

```bash
dsh plugin --profile portfolio-test add link:/Users/xuean/Projects/portfolio/dsh-plugin
# profile 已包含 dependencies["@local/portfolio"] 与 dsh.profile.bundles += "@local/portfolio"

DIR=/tmp/portfolio-page-verify.QuQfGO
PORTFOLIO_DB="$DIR/portfolio.db" \
CS_BIN=/Users/xuean/Projects/portfolio/target/debug/cs \
dsh --profile portfolio-test --port 8799 --no-open
```

测试库：`cs init --demo` + 向 demo-a 追加 2 张 open，其中 1 张随后决定并写入 outcome（`task=T-901 / PR / commit / link`），最终 **4 张 open + 1 条带 artifacts 的历史**。当前批为 demo-c 的 R3 + R2 两张。

## 验证证据（CDP / Chrome 158 headless）

脚本：`/tmp/portfolio-plugin-page-verify.mjs`（功能）、`/tmp/portfolio-plugin-page-shots.mjs`（干净截图）、`/tmp/portfolio-plugin-page-defer.mjs`（延期）
输出：`/tmp/portfolio-plugin-page-verify.json`、`/tmp/portfolio-plugin-page-shots.json`

| 验收项 | 结果 |
| --- | --- |
| 左侧菜单 | 按钮文本 `船长`，点击后 `aria-current="page"`，父节点含 `panelEntryActive` |
| 主内容区 | 标题 `现在该推进什么`，`20px/28px/500`，容器 `max-width:960px`，`position:static` |
| 不是底部条/弹窗 | `hasBottomBar:false`；`shell.bottom` / 收起态代码 grep 零残留 |
| 统计块 | 待决策 4 / 已决策 1 / 到期 1 / 当前批 2 |
| tabs | 当前批 (2) / 全部待决策 (4) / 历史；键盘左右键可用 |
| 当前批 | 2 张完整卡；class 显示 `生产`、`本地代码` |
| 非当前批拍板 | 打开 D-DEMO-003（确定重试策略），点“指数退避”；待决策 4→3，已决策 4→5，无错误 |
| R3 二次确认 | 点 R3 选项出现「R3 需确认…不会自动执行」；取消后消失；确认后当前批 2→1 |
| R3 未确认被拒 | 直接 POST `/api/portfolio` 未带 `confirm_r3` → `portfolio/r3-confirm-required` |
| 延期 | 点“延期”后行变为 `已延期 · 延期至 12/14 10:00`，无错误 |
| 历史 artifacts | 展开“批准日志保留周期”：`结果 成功`、`任务 T-901`、PR、`提交 4f2c9ab`、链接、证据 |
| 390px | `docScrollWidth=390`、`rootWidth=390`、padding `20px 16px 32px`、统计 2 列 `174px 174px` |
| 暗色 | `body[data-ds-dark-theme]`，页面背景 `rgb(21,21,23)`，无横向滚动 |
| console / page / log error | 均为 `[]` |
| Host 日志 | 无 error/warn/portfolio 报错 |

截图（`/tmp/portfolio-plugin-page-shots/`）：

- `30-page-batch.png` 左侧选中 + 当前批整页
- `31-page-all-pending.png` 全部待决策
- `32-page-non-current-detail.png` 非当前批卡详情
- `33-page-r3-confirm.png` R3 确认条
- `34-page-history-detail.png` 历史 outcome + artifacts
- `35-page-narrow-390.png`、`36-page-dark-390.png` 390px / 暗色
- `37-page-after-defer.png` 延期后

收尾：8799 与 Chrome CDP 均已关闭；未 commit。

## 与契约/DSH 规格的偏差

- 无。页面列宽、padding、标题字号、页头按钮均按 DSH Plugins/TaskManager 规格对齐。
- 「待决策」统计取 `backlog.open.length`（open + deferred）。
- 当前批 `today.next_batch.decisions` 不带 `project_name`，客户端用 `today.projects` 的 id→name 映射补齐。

## 契约问题

无。Host 请求/响应、R3、artifact 字段均按冻结契约实现。

## 知识候选

已追加到 `/Users/xuean/Projects/agents-guild/memory/frontend/inbox.md`：

1. DSH 原生入口用 `sidebar.panellist`（label + inline currentColor SVG）+ keyed `main`；`package.json` 的 client inject 必须包含声明方 `dsh-client-ui-sidebar`。
2. 整页型插件按 DSH 页面节奏：`max-width:960px`、`padding:calc(28px + --dsh-frame-top-clearance) clamp(24px,4vw,48px) 48px`、标题 20/28/500，避免独立 dashboard 视觉。
3. 轮询型主页面用 `usePanelInfo` 判断选中态 + `trRef` 稳定翻译函数；离开 panel 时停止轮询。
