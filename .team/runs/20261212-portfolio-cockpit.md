# Run 20261212-portfolio-cockpit

- 结果：done（1 轮批次连续性返工后）
- 角色与轮次：backend 2 轮；coordinator 2 次验收 + 独立 HTTP
- 验收一次通过：否

## 返工原因

- 2 卡批决定第 1 张后，`next --peek` 按优先级切到另一个项目，同批第 2 张从页面消失；`/api/decide` 对剩余卡会 404。
- 修复：`today/next`（peek 与非 peek）先恢复 current batch（active 优先，其次最新 planned），只返回剩余卡；批 done 后才规划新批。

## 证据

- `cargo test` → 65 tests（24 单元 + 41 集成）全绿；clippy/release 通过
- 独立 HTTP：
  - GET `/` 200；`/api/today` 200；`/api/audit` 200；`/api/doctor` 200
  - 缺 CSRF 403；Host `evil.example` 403
  - R3 无 confirm 400；带 `confirm_r3` 200
  - defer 200；audit close 200；重复 409
  - peek 前后 `batches|attention_days|events` = 0|0|1 → 0|0|1
- 批次连续性：B1 demo-c [D-DEMO-002,D-DEMO-003] → decide 002 → peek 仍 B1 [D-DEMO-003] → decide 003 → 批 done → peek demo-b [D-DEMO-001]
- 页面已启动：`http://127.0.0.1:8765/`，3 个 demo 项目，下一批 D-DEMO-002/003
- 2026-12-12 页面 UI 中文化：静态标签、状态、优先级、影响/可逆性、风险、证据类型、审计、错误提示全部中文；`[hidden]` 修复；demo 证据/理由改中文；测试同步；65 tests；服务重启（PID 81080）
- 未 commit；未改默认 DB 结构（已重置为干净 demo）

## 关键决策

- 页面本地 only、可拍板、CSRF + Host 白名单、R3 二次确认。
- 页面刷新只用 `--peek`，不写 planned batch/attention。
- 先恢复 current batch，再规划新批；避免同批卡片消失。
- 复用 CLI `--json` 子命令，保证校验/事务语义一致。

## 知识处理

- backend inbox 3 条 → 晋升 R-016（只读模式覆盖所有写路径）、R-017（先恢复当前批再规划）、P-007（本地 HTTP facade 复用 CLI）、P-008（随机端口/CSRF）、C-008（批次重排导致卡消失）；inbox 清空
- 项目知识记录 cockpit 入口、peek、current batch、CSRF/R3、启动地址

## 下次改进

- 有批次的交互层必须验证“处理第 1 张后第 2 张还在”；不要只测单卡。
- 只读模式要按写路径清单验证，不只看测试名。
