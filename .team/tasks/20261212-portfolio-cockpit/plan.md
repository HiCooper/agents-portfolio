# Plan 20261212-portfolio-cockpit

| 步骤 | 角色 | 依赖 | 状态 | 产出 |
|---|---|---|---|---|
| 1 | coordinator | - | done | task.md、contracts/cockpit-spec.md |
| 2 | backend | 1 | done | serve + API + 单页 + peek + tests + README（含 1 轮批次连续性返工） |
| 3 | coordinator | 2 | done | HTTP/CSRF/R3/peek/连续性验收、页面启动、复盘 |

## 验收记录

- 2026-12-12：65 tests（24 单元 + 41 集成）全绿；clippy/release 通过。
- 独立 HTTP：GET / 200；api/today 200；缺 CSRF 403；Host evil 403；R3 无 confirm 400、有 confirm 200；defer 200；audit close 200/重复 409；peek 前后 0|0|1 不变。
- 批次连续性返工后：2 卡批决定第 1 张后 peek 同批第 2 张；第 2 张后批 done 才切下一批。
- 页面已启动：`http://127.0.0.1:8765/`（默认 DB 已重置为干净 demo）。

## 决策记录

- 2026-12-12：本地 127.0.0.1 单页，可拍板；不做远程/登录。
- 2026-12-12：新增 `--peek`，页面刷新不写 planned batch/attention。
- 2026-12-12：POST 用 CSRF token；R3 需要 `confirm_r3`，页面二次确认。
- 2026-12-12：页面不自动决策、不自动执行默认动作；只提供按钮。
- 2026-12-12 复审发现批次连续性缺陷：2 卡批决定第 1 张后，`next --peek` 切到另一个项目的更高优先级卡，同批第 2 张从页面消失（复现：B1 demo-c [D-DEMO-002,D-DEMO-003] → decide D-DEMO-002 → peek demo-b [D-DEMO-001]）。需修。
