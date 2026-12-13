# Project Reporting Spec（冻结）

## 1. 机器标记

项目根新增 `.team/portfolio.json`：

```json
{
  "project_id": "proj-x",
  "db": "~/Projects/portfolio/data/portfolio.db",
  "report_file": ".team/portfolio-report.json"
}
```

- onboarding 创建项目时写入。
- team-mode 启动时读取；不存在则跳过 portfolio 上报，不影响普通 team-mode。
- `project_id` 必须与 `cs project list` 中的 id 一致。

## 2. Checkpoints

项目协调者在以下时点执行上报：

| checkpoint | 何时 | status | decisions |
|---|---|---|---|
| 任务开始 | 任务卡/契约就绪，开工前 | `running` | 0–1（如需先确认方向） |
| 阻塞/需要决策 | 需要人拍板才能继续 | `blocked` 或 `waiting` | 1–3 |
| 任务完成 | 验收通过、handoff 完成 | `done` | 0（或遗留待决策） |
| 计划变更（可选） | 范围/契约/优先级变化 | `waiting` | 0–1 |

- 协调者运行：`cs report --project <id> --file .team/portfolio-report.json`。
- 不确定时先 `cs report ... --dry-run`。
- **不要求用户执行 `cs report`，也不要求用户手写 JSON。**
- 上报后把 summary 写入 `.team/portfolio-report.json`，便于审计；不要写进角色知识库。

## 3. 上报模板

```json
{
  "project_id": "proj-x",
  "status": "waiting",
  "summary": "契约已定；等待批准接口",
  "current_work": "实现订单查询接口",
  "next_human_action": "批准接口契约",
  "risks": [
    {"id": "R-1", "description": "分页大小未定", "severity": "medium", "mitigation": "先按 20 实现，可配置"}
  ],
  "decisions": [
    {
      "id": "D-proj-x-20261213-001",
      "title": "批准订单查询接口契约",
      "question": "是否按当前契约实现？",
      "type": "approve",
      "priority": "P1",
      "impact": "high",
      "reversibility": "costly",
      "risk_class": "R2",
      "cost_of_delay": "high",
      "delay_impact": "阻塞后端实现",
      "deadline": "2026-12-13T17:00:00+08:00",
      "requested_by": "architect",
      "recommendation": {
        "option_id": "approve",
        "rationale": "字段与错误码已评审；分页可配置",
        "confidence": 80
      },
      "options": [
        {"id": "approve", "label": "批准", "description": "按当前契约实现", "tradeoffs": "分页默认 20"},
        {"id": "revise", "label": "修改", "description": "先调分页", "tradeoffs": "多一轮评审"}
      ],
      "evidence": [
        {"type": "file", "ref": "docs/api/orders.md", "summary": "契约已评审", "verified": true}
      ],
      "default_action": {
        "option_id": "approve",
        "execute_at": "2026-12-13T17:00:00+08:00",
        "conditions": "未收到反对",
        "requires_human": true
      },
      "links": ["docs/api/orders.md"],
      "display": {"time_to_decide_minutes": 5, "context": "订单查询接口契约。"}
    }
  ]
}
```

硬约束：

- 0–3 张 decision；一次超过 3 张拆成多次或延期。
- `summary` 非空；`recommendation.rationale` 非空；`confidence` 0–100；`default_action.execute_at` 非空且合法 ISO。
- evidence 非空，每项 `type/ref/summary/verified`。
- P0/P1 必须有 deadline。
- R3 必须 `requires_human: true`。
- 决策 ID 稳定，格式 `D-...`；不要每次换 ID。

## 4. 取人工结果

- 阻塞任务在继续前查询：
  `cs decisions --project <id> --status decided --json`
- 如果仍未 decided：
  - 可继续独立任务；或
  - 在项目状态里明确 `blocked`，不伪造结果、不自行选 option。
- 不要重复上报同一 decision；同 ID open 会更新，decided 后不可覆盖。

## 5. 失败处理

| 场景 | 处理 |
|---|---|
| `.team/portfolio.json` 缺失 | 跳过 portfolio 上报，继续 team-mode |
| `cs` 缺失/DB 未初始化 | 报告用户；不伪造上报；项目可继续本地工作 |
| `cs report` 校验失败 | 原样报告 error；修正模板后重试；不绕过校验 |
| 决策未回 | 继续独立任务或 blocked；不自动选 |
| 上报后页面/CLI 看不到 | 检查 project_id 与 `--project` 一致、DB 路径一致 |

## 6. 走查

用临时 DB + 临时项目：

```bash
TMP_DIR="$(mktemp -d /tmp/report-test-XXXXXX)"
PORTFOLIO_DB="$TMP_DIR/portfolio.db" cs init
cs project add --id proj-x --name Proj --goal g --phase active --autonomy L2 --file project.json
# 写 .team/portfolio.json + portfolio-report.json
cs report --project proj-x --file .team/portfolio-report.json --dry-run
cs report --project proj-x --file .team/portfolio-report.json
cs decisions --project proj-x --status open --json
rm -rf "$TMP_DIR"
```

验收：模板通过 dry-run 与实际写入；doctor 无新增 error；不要求用户执行报告。

## 7. 非目标

- 不做系统 hook/daemon/自动触发
- 不做自动决策/自动执行默认动作
- 不改 `cs` CLI
- 不把业务事实写进 agents-guild 角色知识库
