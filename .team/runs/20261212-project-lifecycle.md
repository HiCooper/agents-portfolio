# Run 20261212-project-lifecycle

- 结果：done（代码级 + 独立边界复现）
- 角色与轮次：backend 1 轮；coordinator 1 次验收 + 独立脚本
- 验收一次通过：是

## 证据

- `cargo test` → 57 tests（24 单元 + 33 集成）全绿
- `cargo build --release`、`cargo clippy --all-targets` 通过
- 独立脚本：
  - 3 active real + queued：doctor 0 error；第 4 个 active 被拒；resume queued 在 3 active 时被拒；pause 一个后 resume 成功
  - 一个 active L1 + 第二个 L1 被拒；L2 允许；pause L1 后新增 L1 成功；resume 旧 L1 被拒（第二个 active L1）
  - paused 项目的 open decision：`next` quiet；resume 后重新出现
  - `project update` 改 name/goal/phase/autonomy/envelope；`--file` 合并；无变更/非法 enum/不存在均报错
  - demo 数据存在时新增真实 L1：doctor 不报 L1/名额错误
- 未 commit；未安装；默认 DB 未改动

## 关键决策

- WIP 只统计 active real；demo 不占名额。
- L1 上限只统计 active real；paused/queued 的 L1 不占用。
- planner 只从 active 项目取候选；paused/queued 的决策保留但不展示。
- `project update` flags 覆盖 file，id 不可改；无变更报错。

## 知识处理

- backend inbox 2 条 → 晋升 R-015（名额检查区分进入/已经 active，L1 排除自身）、C-006（语义变更后重构 fixture，保留断言）；inbox 清空
- 项目知识记录 active-only WIP、planner 过滤、57 tests 验收

## 下次改进

- 名额/唯一性检查要明确“计数范围”（active/demo/inactive），并写进契约与测试。
- 语义变更时先审计依赖旧语义的测试 fixture，不要为了让测试变绿而弱化断言。
