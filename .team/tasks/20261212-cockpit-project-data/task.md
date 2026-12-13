# Task 20261212-cockpit-project-data — 项目详情数据

## 目标

给 cockpit 提供项目详情数据：目标、当前进行中事项、运行中的 agent 列表/数量、最近上报时间。数据仍来自 `cs report`，不新增 schema。

## 范围

做：

- `ReportPayload` 增加可选 `agents`：
  ```json
  "agents": [
    {"role":"architect","status":"running","task":"冻结接口契约"},
    {"role":"frontend","status":"running","task":"重做页面"}
  ]
  ```
  - `status`: `running|idle|blocked`；`role` 非空；`task` 可选；最多 20 条。
  - 字段存在 → 替换 `state.agents`；字段缺省 → 保留原值；`[]` → 清空。
- `cs today` 的每个 project 增加：
  - `goal`（projects.goal）
  - `current_work`（state.current_work）
  - `agents`（state.agents 或 []）
  - `agents_running`（status=running 的数量）
  - `reported_at`（state.reported_at）
- `render::today` 人类输出补 goal/current_work/agents 数量（简洁）。
- team-mode `references/portfolio-report.md` 增加 agents 示例与“完成时发 [] 清空”。
- README 说明新字段。
- 测试：report agents → today 暴露；非法 status 拒绝；缺省保留；[] 清空；agents_running 计数。

不做：

- 不做 schema/migration
- 不自动探测 Claude 会话/进程；agents 由项目协调者上报
- 不改页面视觉（交互/视觉/前端任务）

## 验收标准

- [ ] `cs report` 接受 agents；非法 status/空 role 拒绝
- [ ] `today --json` 项目含 goal/current_work/agents/agents_running/reported_at
- [ ] 缺省 agents 保留旧值；`[]` 清空
- [ ] 完成 checkpoint 可上报 `agents: []`
- [ ] team-mode 模板含 agents
- [ ] 原有 65 tests 全绿 + 新测试
- [ ] README 更新

## 约束

- Rust 1.99；只改 `src/`、`tests/`、`README.md`、team-mode reference、handoff、inbox
- 不改 `.team` 契约/task/plan；不 commit/安装；默认 DB 不动

## 角色

- backend 实现；coordinator 验收
