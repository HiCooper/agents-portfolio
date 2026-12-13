# Run 20261212-team-reporting

- 结果：done（协议 + 模板 + 临时走查）
- 角色与轮次：backend 1 轮；coordinator 1 次验收 + 模板走查
- 验收一次通过：是（文档字段一处修正）

## 证据

- `agents-guild/skills/team-mode/SKILL.md` 第 8 节 Portfolio checkpoints；启动序列读取 `.team/portfolio.json`
- `agents-guild/skills/team-mode/references/portfolio-report.md`：启用条件、4 checkpoint、完整模板、字段硬约束、取结果、失败处理
- `agents-guild/agents/coordinator.md`：Portfolio checkpoint 硬约束
- `agents-guild/skills/portfolio/references/onboarding.md`：容器增加 `.team/portfolio.json`，CLAUDE.md 引用上报协议
- 临时 DB 走查：`cs report --dry-run` → `would_accept`；实际写入 → `accepted`；0 卡 status-only 通过；doctor errors=[]；open→decide→decided 通过
- 文档修正：`reversibility` 为 `reversible|costly|irreversible`，impact 含 `critical`
- 默认 DB 未改动；未 commit/install

## 关键决策

- 上报是项目 agent 的职责，人不执行、不手写 JSON。
- 用 `.team/portfolio.json` 做启用标记；没有标记跳过。
- 这是 agent 协议，不是系统 hook；漏报由 doctor/页面空状态暴露。
- 决策未回时可继续独立任务或 blocked，不伪造。

## 知识处理

- backend inbox 1 条 → 晋升 P-006（上报模板同时走查 0 卡与 1–3 卡）；inbox 清空
- 项目知识记录 checkpoints、标记、上报模板与边界

## 下次改进

- 给 agent 协议写 JSON 模板时，至少走查 0 卡、1 卡、校验失败三条路径。
- 文档字段必须与 CLI enum 对齐，交付前跑一次真实 dry-run。
