# Backend 交付单 — 20261212-portfolio-skill

## 结论

done

## 产出

- `/Users/xuean/Projects/agents-guild/skills/portfolio/SKILL.md`（122 行）
- `/Users/xuean/Projects/agents-guild/skills/portfolio/references/card-format.md`
- `/Users/xuean/Projects/agents-guild/skills/portfolio/references/daily-rhythm.md`
- `/Users/xuean/Projects/agents-guild/README.md`（新增 Skills 列表，含 `portfolio`）

未安装软链、未 commit；`portfolio/` 下代码/契约/task/plan/knowledge 未改动。

## 证据

### frontmatter

```bash
ruby -ryaml -e 'd=YAML.load_file(ARGV[0]); p d["name"]; p d["version"]; p d["metadata"]' \
  /Users/xuean/Projects/agents-guild/skills/portfolio/SKILL.md
```

输出：

```
"portfolio"
"1.0.0"
{"requires"=>{"bins"=>["cs"]}}
```

`name` 与目录名 `portfolio` 一致；description 与冻结契约一致。

### 行数

```bash
wc -l agents-guild/skills/portfolio/SKILL.md agents-guild/skills/portfolio/references/*.md
```

```
122 SKILL.md
 78 card-format.md
102 daily-rhythm.md
```

### 真实 CLI 走查（临时 demo DB，未动默认库）

```bash
DB=/tmp/portfolio-skill-accept-$$.db
cs --db "$DB" init --demo
cs --db "$DB" today --json
cs --db "$DB" next --json
cs --db "$DB" decide D-DEMO-002 approve --note '走查' --json
cs --db "$DB" today --json
cs --db "$DB" audit --close --note '走查' --json
cs --db "$DB" audit --close --json
cs --db "$DB" doctor --json
rm -f "$DB"
```

关键输出：

- `today`：3 个项目 `demo-a/demo-b/demo-c`，`attention.windows_used=0`、`budget_status=ok`，`next_batch.decision_ids=["D-DEMO-002","D-DEMO-003"]`。
- `next`：`batch=B-20261212-01`、`window="next"`、`project_ids=["demo-c"]`，一批只装一个项目。
- `decide`：`decision.status=decided`、`attention.windows_used=1`。
- 回读 `today`：`windows_used=1`、`cards_used=1`、`budget_status=ok`。
- `audit --close`：`closed=true`、`audit.id=A-20261212-01`。
- 重复 `audit --close`：`{"error":"audit already closed for 2026-12-12 (A-20261212-01)","ok":false}`，exit 1。
- `doctor`：`ok=true`，仅 demo 提示 warning。

另验证过：

- 空库 `next --json` → `{"ok":true,"quiet":true,"message":"No decisions; protect the time."}`。
- 未初始化库 → `{"error":"database not found at ...; run `cs init` first","ok":false}`，exit 1。
- `focus 2h` 后 `today` 出现 `focus active until ...`，`next_batch=null`（无 P0）。
- 非法 option / focus 参数均返回 `{"ok":false,"error":"..."}`，exit 1。

### 字段一致性

卡片模板与 `cs next --json` 实际字段对齐：`id/project_id/title/priority/impact/reversibility/deadline/display.time_to_decide_minutes/question/recommendation.{option_id,rationale,confidence}/default_action.{option_id,execute_at,requires_human,conditions}/evidence[].{type,ref,summary,verified}/options[].{id,label,description,tradeoffs}/risk_class`。组合摘要使用 `projects[].{id,name,autonomy,status,summary,next_human_action}` 与 `attention.{windows_used,decision_windows,cards_used,budget_status}`。

## 契约变更

无。实现遵循 `contracts/skill-spec.md`。

## 未决与风险

1. **安装方式**：`agents-guild/scripts/install.sh` 目前只软链 `team-mode`，未包含 `portfolio`；任务限制不允许改该脚本。协调者验收后需按 spec 手动安装：

   ```bash
   ln -sfn ~/Projects/agents-guild/skills/portfolio ~/.claude/skills/portfolio
   ln -sfn ~/Projects/agents-guild/skills/portfolio ~/.agents/skills/portfolio
   ```

   后续可另开任务把 `portfolio` 加入 `install.sh`。
2. 未做真实 `/portfolio` Skill 工具调用（任务禁止）；已用 `cs --json` 走查覆盖主要分支。
3. demo 走查全部使用 `/tmp` 临时库并已删除，未向默认 DB 写入新数据。核对时对默认 DB 执行过一次 `cs today --json`；该命令会复用已有 planned 批，导出确认仍是 `B-20261212-01`，`batch.plan` 事件时间仍为 21:44:03（早于本次读取），未新增批次或决策行。

## 知识候选

已追加 2 条到 `/Users/xuean/Projects/agents-guild/memory/backend/inbox.md`：

1. facade 不能假设 CLI 的「读」命令无副作用，且策略门禁可能不在 CLI。
2. 幂等写操作先读状态再写，重复关闭/重复提交的错误原样报告，不重试。
