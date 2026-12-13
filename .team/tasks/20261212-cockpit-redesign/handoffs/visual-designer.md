# Handoff — visual-designer

- 任务：`20261212-cockpit-redesign`
- 结论：**done**
- 日期：2026-12-12

## 产出

- `/Users/xuean/Projects/portfolio/.team/tasks/20261212-cockpit-redesign/design/visual-spec.md`
  - 设计方向、无边框分区法、亮/暗 tokens、组件规则、状态语义、响应式、AA 自检、前端实现提示。
- `/Users/xuean/Projects/portfolio/.team/tasks/20261212-cockpit-redesign/design/mock.html`
  - 单文件静态视觉稿，内联 CSS/JS，无外部字体/图标/CDN/图片；含 1440×900 桌面（亮/暗）、375×812 移动双屏、R3 确认/错误禁用/按钮层级/状态点/焦点环样例。不接 API、不写生产代码。

## 关键视觉决策（无边框）

1. **结构线白名单只有 4 处**：header 下沿、批次头下沿、详情上沿、审计条上沿。项目行、卡片、区块一律不包框；卡片无边框、无阴影；卡片内信息/操作两段靠 `--bg-sunken` 凹槽底色分区，不加竖线。
2. **三级基础底色承担分区**：画布 `--bg-canvas` → 抬升 `--bg-raised`（选中行、决策卡、模态）→ 凹槽 `--bg-sunken`（卡内操作区、输入/骨架）。选中行靠「抬升底色 + 3px accent 条」识别，不靠边框；暗色 selected 用 `#1B2430` + 条。
3. **排版承担层级**：字号 11/12/13/14/15，字重只用 400/600；标签 11/600 `--text-3`，值 13，项目名 14/600，卡标题 15/600。所有数字 tabular；ID/role/路径 mono。
4. **颜色只承担语义**：状态 = 6px 点 + 中文；风险 = 文字等级；推荐 = 绿字 + 浅绿底选项；R3 = 唯一实心红 chip（`--danger-solid`，白字 5.02:1）；错误 = 浅红横幅 + 3px 语义条。标题/项目名/卡片不染装饰色。
5. **按钮五级无边框**：主（accent 实心）、次（tonal sunken）、幽灵、危险幽灵、危险实心；禁用用 `--text-3` + sunken 底，不用透明度。焦点环 2px `--focus` + 2px offset，卡片内用 inset 变体防裁切。
6. **状态覆盖**：亮/暗、hover/active/disabled/busy/error/loading、stale、audit closed、R3 模态；移动端详情「选中行 + 详情」同一抬升块，审计折叠 40px。

## 新增 tokens 与理由

- 表面：`--bg-canvas/raised/sunken/hover/selected` + 4 个 tint。替代边框分区，暗色有对应值。
- 文字：`--text/-2/-3` 三级（现有仅 text/muted 两级），保证 11px meta 在高密度下仍可读。
- 语义色分「点/实心」与「文字」两档：`--ok/--ok-text`、`--warn/--warn-text`、`--danger/--danger-text`，以及 `--danger-solid`。同一档无法同时满足浅底文字 4.5:1 与实心底白字。
- 交互：`--focus`、`--scrim`、`--shadow-modal`；圆角 3/4/6/8。阴影只给模态，其余 0。
- 未引入新色系：蓝/绿/琥珀/红沿用现有页面色相；影响面为整个 cockpit 重写，无外部依赖。替代方案「1px 边框分区」已被用户否决；「阴影分区」暗色失效，不采用。

## 自检

- 对比度：亮/暗全部 ≥4.5:1（文本）；最低 4.54（`--text-3` on `--bg-hover`），凹槽 4.59；11px meta 同样达标。白字/accent 亮 5.19、暗 4.63；白字/R3 5.02。焦点环三种底色 ≥4.38（非文本 ≥3）。完整表见 spec 第 7 节。
- 1440×900 实测：rail 360；项目行 76×3（间距 4）；详情 507；卡 278（R3/3 选项）与 226（R1/2 选项）；审计 44；无页面级滚动；首屏 3 项目 + 详情 goal/current_work/agents + 2 张完整卡 + 审计 counts。
- 移动：375×812 双屏；375 与 320 实测 `scrollWidth == clientWidth`（无横向滚动）；320 下 autonomy 可截断为级别，详情保留完整标签。
- 资源：`mock.html` 无 http(s)/src/href 外链；无外部字体/图标；全部 CSS 变量有定义、无未用项；标签闭合校验通过。
- 状态：default/hover/active/disabled/error/loading、亮/暗、R3 二次确认、推荐、风险、推荐/默认、焦点环均有稿或规范。

## 与既有系统的差异

- 现有页面：`--bg/--panel/--border` + 多处 1px 边框 + 卡片阴影；本规范改为三级底色、无布局边框、仅 4 处 hairline；阴影仅模态。
- 文本从 2 级变 3 级；状态色从 1 档拆为点/实心与文字两档；圆角统一 3/4/6/8；字号与交互 spec 第 10 节对齐。色相不变。

## 待确认 / 风险

1. 2 张卡时队列下方保留画布空白（不拉伸卡片，按交互 spec 的 1 张卡规则；不添加装饰块）。3 张时第三张露头、队列内滚动。
2. 960–1199 只有规范、无专门 mock；前端按 3.2 断点实现。
3. 移动端 header 省略「最后刷新」，避免挤占首屏；桌面保留。
4. 11px meta 在凹槽/hover 底上接近 4.5（4.54–4.59），已达 AA 但余量小，用户走查时可重点看。
5. 需要用户确认视觉方向（尤其「无边框 + 三级底色」是否够清楚）；前端可按 spec 直接实现，但建议先看 `mock.html` 亮/暗切换。

## 知识候选

1. 无边框分区需要先定「结构线白名单 + 基础底色 3 级」，再谈颜色；hover/tint 是状态叠加，不算层级。
2. 暗色下白色不能当 raised；用 `#161B22` / selected `#1B2430`，边界交给 3px accent 条，不用阴影补。
3. 状态色必须拆 fill / text 两档，并按最不利底色（canvas/sunken/tint）校验 11px 文本。
