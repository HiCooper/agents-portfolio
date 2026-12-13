# Run 20261212-portfolio-onboarding

- 结果：done（skill 文档 + 模板 + 三分支验证）
- 角色与轮次：backend 1 轮；coordinator 1 次验收 + 临时 DB 走查
- 验收一次通过：是

## 证据

- `agents-guild/skills/portfolio/SKILL.md` v1.1.0：description 含 onboarding 触发；模式表含 `/portfolio new` / `onboard`
- `references/onboarding.md` 308 行：预检、5 类问题、默认值、project.json/CLAUDE.md/knowledge 模板、10 行确认、执行、槽位/L1 分支、失败处理、安全
- `agents-guild/README.md` portfolio 描述补充 `/portfolio new`
- frontmatter YAML 合法；3 个 references 链接存在
- 临时 DB 走查：
  - 正常 active L1 + state.summary：`cs project add` ok，doctor 0 error
  - 3 active：第 4 个 active 拒绝；同项目 queued 成功；doctor ok
  - 已有 active L1：新 L1 拒绝；L2 成功；doctor ok
- 默认 DB 未改动；未 commit/install

## 关键决策

- onboarding 只创建项目容器；第一条任务交给 `/team-mode`。
- 3 active 默认 queued；已有 L1 默认 L2；释放槽位必须用户确认。
- `cs project add` 没有 `--status`，status 从 `--file` 读取；模板显式写 status + state.summary。
- 只本地建目录/本地 git；远程/推送/凭据另确认。

## 知识处理

- backend inbox 2 条 → 晋升 P-005（onboarding 模板必须写 status/state.summary）、C-007（BSD mktemp 后缀不替换）；inbox 清空
- 项目知识记录 onboarding 流程、槽位/L1 分支、模板约束

## 下次改进

- onboarding 验收要覆盖三个分支和 `state.summary` 缺失，不要只测 happy path。
- 模板类交付要用真实 CLI 走一遍，而不是只检查文本。
