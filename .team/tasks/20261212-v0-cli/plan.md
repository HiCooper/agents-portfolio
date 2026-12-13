# Plan 20261212-v0-cli

| 步骤 | 角色 | 依赖 | 状态 | 产出 |
|---|---|---|---|---|
| 1 | coordinator | - | done | task.md、contracts/portfolio-spec.md |
| 2 | backend | 1 | done | 复审整改完成；43 tests、release 构建、clippy 通过 |
| 3 | coordinator | 2 | done | `cargo test`、独立 demo 闭环、反例、知识沉淀 |

## 验收记录

- 2026-12-12 首轮：39 tests 绿；独立 demo 闭环通过；复审发现 batch_id、校验缺口、demo 时间/审计标记、文档口径 5 项。
- 2026-12-12 复审后：43 tests 绿；release 构建通过；独立脚本验证 batch_id 回写/清理、四项严格校验、demo 无 overdue、纯 demo 审计可清理、`--file` autonomy_level 别名；验收通过。
- 2026-12-12 用户 demo 走查：`cs` 已安装；today/next/report/decide/defer/focus/audit/export 全部通过；README demo 改用 `--dry-run`；默认 DB 重置为干净 demo。
- 2026-12-12 做 `/portfolio` skill 前发现窗口计数边界：同一 decision 同时在两个 planned batch 时，`decide` 让 `windows_used += 2`。复现：手工插入第二个 planned batch 后 decide，attention=(2,1)。需修 `sync_batches_for_decision` 与 replan 清理。
- 2026-12-12 窗口计数修复：sync 只结算当前 `batch_id` 指向的批；replan 清理旧 planned batch；45 tests；跨窗口复现 `windows_used=1`；旧批 skipped。

## 复审记录

- 2026-12-12 首轮：`cargo test` 39 绿；独立 demo 闭环通过。发现：
  1. `decisions.batch_id` 未随 planned batch 回写，today/next 返回 null。
  2. `cs report` 接受缺 `default_action.execute_at`、空 `recommendation.rationale`、`confidence=101`、空 `summary`。
  3. demo deadline 固定当天 11:00/15:00，晚间运行会 overdue。
  4. 纯 demo 数据 `audit --close` 写 `is_demo=0`，`demo reset` 清不掉。
  5. README/task 写 report 1–3 张，实现允许 0 张。
- 契约不变，按上述 5 点返工。

## 决策记录

- 2026-12-12：Rust + `rusqlite` bundled；单 binary `cs`。
- 2026-12-12：SQLite 数据库放 `data/portfolio.db`，不进 git；schema/migrations 进 git；`snapshots/` 放导出 JSON。
- 2026-12-12：v0 只做确定性状态/校验/渲染，不做 LLM；`/portfolio` skill 下一任务。
- 2026-12-12：默认动作只记录、不自动执行；R3 `requires_human=true` 强制。
- 2026-12-12：demo 种子 3 个项目，方便先把 5 批流程跑通。
