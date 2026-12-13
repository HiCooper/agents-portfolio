# Task 20261213-m2-agent-reporting — M2 agent 驱动上报

## 目标

项目 agent 用少量 flags 上报状态/当前工作/运行的智能体，不再手写 JSON；team-mode 在 4 个 checkpoint 使用；doctor 检测 done 但 agents 仍 running、上报过旧。

## 范围

做：

- `cs checkpoint --project <id> --status <running|waiting|blocked|done> --summary <text>`：
  - 可选 `--current-work`、`--next-human-action`
  - 可重复 `--agent role=status[:task]`（最多 20）；`--clear-agents` 清空
  - 不创建 decision；decision 仍用 `cs report`
- `cs agent start|finish|list`：
  - start：upsert role=running/task；finish：移除 role（幂等）；list 输出 agents
- `today` 已有 agents；无需前端改动（页面 30s 轮询）
- doctor：done 但 agents running、reported_at >24h、agents >20 的警告/错误
- team-mode：4 个 checkpoint 优先用 `cs checkpoint`；decision 用 `cs report`；任务完成 `--status done --clear-agents`
- onboarding 项目 CLAUDE.md 模板同步“status/agents 用 checkpoint”
- README + 测试

不做：

- 不新增 schema；agents 存 state_json
- 不做 SSE/WebSocket；沿用 30s 轮询
- 不做 SubagentStop 系统 hook（后续）
- 不改 R3/默认动作

## 验收标准

- [ ] checkpoint 写 status/summary/current_work/next_human_action/agents；不产生 decision
- [ ] `--agent` 解析、非法 status/role 拒绝、>20 拒绝、重复 role 规则明确
- [ ] `--clear-agents` 清空；缺省 agents 保留
- [ ] agent start/finish/list 正确；finish 幂等
- [ ] today 立即反映 agents/agents_running
- [ ] doctor 检出 done+running、reported_at>24h、agents>20
- [ ] team-mode 文档/模板同步；人不需要执行
- [ ] 82 tests + 新测试全绿；build/clippy 通过

## 约束

- Rust 1.99；只改 `src/`、`tests/`、`README.md`、agents-guild `skills/team-mode/`、`skills/portfolio/references/onboarding.md`、handoff、inbox
- 不改 `.team` 契约/task/plan；不 commit/安装；默认 DB 不动
- checkpoint 不接收 decision JSON；保持单一职责

## 角色

- backend 实现；coordinator 验收
