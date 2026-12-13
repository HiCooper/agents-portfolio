# Project Lifecycle Spec（冻结）

## 1. 命令

```bash
cs project update <id> [--name <name>] [--goal <goal>] \
  [--phase new|active|mature|maintenance] [--autonomy L0..L4] \
  [--status active|paused|queued|archived] [--file <project.json>]

cs project pause <id>
cs project resume <id>
```

`--json` 仍需支持；错误原样返回 `{"ok":false,"error":"..."}`。

## 2. `project update`

- `id` 不可改；项目不存在报错。
- 至少提供一个变更（flag 或 file 中的有效字段），否则报错 `no changes`。
- flags 覆盖 file；file 可提供：
  `name/goal/phase/autonomy|autonomy_level/status/non_goals/risk_caps/envelope/attention/state/metrics/memory`。
- enum 校验：phase、autonomy、status；非法值报错。
- 更新 `updated_at`，写 `event: project.update`，payload 记录变更字段。
- 返回更新后的 project（`--json` 输出完整对象）。

## 3. WIP / L1 规则（active-only）

有效计数：

- `active_real = SELECT COUNT(*) FROM projects WHERE is_demo=0 AND status='active'`
- `active_real_l1 = SELECT COUNT(*) FROM projects WHERE is_demo=0 AND status='active' AND autonomy_level='L1'`

规则：

1. 把项目变成 `active`（add / update / resume）时：
   - 如果 `active_real >= config.max_active_projects` 且目标项目当前不是 active → 拒绝，提示先 pause/archive 一个 active 项目。
   - 如果目标 autonomy 为 L1，且存在**另一个** active real L1 → 拒绝，提示先升 L2 或 pause 那个 L1。
2. `project add` 在 status=active 时执行同样检查；status=queued/paused 不参与 active 计数。
3. demo 项目（`is_demo=1`）不计入 active_real / active_real_l1，不阻塞真实项目 onboarding。
4. `pause`：status → paused；幂等；不检查 WIP。
5. `resume`：status → active；执行规则 1；幂等（已 active 直接返回）。
6. `archived`：允许；不参与 active 计数；planner 不取。

## 4. Planner

- `cs today` / `cs next` 的候选 decision 必须来自 `projects.status='active'` 的项目。
- paused/queued/archived 项目的 open decisions 保留在库中，但不进入 next_batch。
- resume 后重新进入候选。
- 其它排序/批次规则不变。

## 5. Doctor

- `max_active_projects` 检查改为 `is_demo=0 AND status='active'`。
- L1 上限检查改为 `is_demo=0 AND status='active' AND autonomy_level='L1'`；demo 不算。
- 新增 warning（不阻断）：paused/queued 项目仍有 open decisions；archived 项目仍有 open decisions。
- 其它检查不变。

## 6. 测试

1. `project update` 改 name/goal/phase/autonomy/envelope/risk_caps；show 反映。
2. `update --file` 合并；flags 覆盖 file；无变更报错；id 不可改。
3. `pause`/`resume` 幂等；resume 在 3 active 时拒绝。
4. 3 个 active real；add 第 4 个 active 拒绝；add queued 允许；pause 一个后 resume 成功。
5. 一个 active real L1；add 第二个 L1 拒绝；L2 允许；pause L1 后 add L1 成功。
6. paused 项目的 open decision 不出现在 `next`；resume 后出现。
7. doctor：active 4 报错；active 3 + queued 1 不报错；两个 active L1 报错；paused L1 不报错；demo 不占名额。
8. 原有 45 tests 全绿。

## 7. README

更新 project 命令表：

- `update`：改 name/goal/phase/autonomy/status/envelope 等
- `pause` / `resume`
- WIP 只算 active；demo 不占名额；paused/queued 的决策不进入 next

## 8. 非目标

- 不做 `/portfolio new` skill
- 不做自动 pause 策略
- 不改 schema
