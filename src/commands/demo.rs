use anyhow::{Result, bail};
use chrono::Duration;
use rusqlite::{Connection, params};
use serde_json::json;

use crate::cli::Cli;
use crate::commands::emit_json;
use crate::db;
use crate::render;

/// Seed demo data when the database has no real projects.
/// Returns the number of demo projects written (0 when demo data already exists).
pub fn seed_if_clear(conn: &mut Connection) -> Result<usize> {
    let real_projects: i64 = conn.query_row(
        "SELECT COUNT(*) FROM projects WHERE is_demo = 0",
        [],
        |row| row.get(0),
    )?;
    if real_projects > 0 {
        bail!("refusing --demo: {real_projects} real project(s) already exist");
    }
    let demo_projects: i64 = conn.query_row(
        "SELECT COUNT(*) FROM projects WHERE is_demo = 1",
        [],
        |row| row.get(0),
    )?;
    if demo_projects > 0 {
        return Ok(0);
    }

    let tx = conn.transaction()?;
    let now = db::now_iso();
    let deadline_1100 = db::iso(db::now() + Duration::hours(2));
    let deadline_1500 = db::iso(db::now() + Duration::hours(5));
    let execute_003 = db::iso(db::now() + Duration::hours(6));

    let projects = [
        (
            "demo-a",
            "基础设施",
            "mature",
            "L3",
            "保持平台稳定，降低运维负担",
            json!({
                "status": "stable",
                "summary": "稳定运行",
                "current_work": "例行维护",
                "next_human_action": null,
                "risks": []
            }),
        ),
        (
            "demo-b",
            "缓存优化",
            "active",
            "L2",
            "把 p95 延迟压到 80ms 以内",
            json!({
                "status": "waiting",
                "summary": "缓存方案待拍板",
                "current_work": "压测两种缓存方案",
                "next_human_action": "决定 Redis 还是本地缓存",
                "risks": [
                    {"id": "R-1", "description": "本地缓存一致性未验证", "severity": "medium", "mitigation": "补一致性测试"}
                ]
            }),
        ),
        (
            "demo-c",
            "订单迁移",
            "new",
            "L1",
            "两周内完成订单表迁移并保持回滚可用",
            json!({
                "status": "blocked",
                "summary": "迁移脚本已就绪；等待批准",
                "current_work": "订单表迁移",
                "next_human_action": "批准迁移窗口",
                "risks": [
                    {"id": "R-1", "description": "回滚未演练", "severity": "high", "mitigation": "补回滚演练"}
                ]
            }),
        ),
    ];

    for (id, name, phase, autonomy, goal, state) in projects {
        tx.execute(
            "INSERT INTO projects(
                id, name, status, phase, goal, non_goals_json, autonomy_level,
                risk_caps_json, envelope_json, attention_json, state_json,
                metrics_json, memory_json, is_demo, created_at, updated_at
             ) VALUES(?1, ?2, 'active', ?3, ?4, '[]', ?5, '{}', '{}', ?6, ?7, '{}', '{}', 1, ?8, ?8)",
            params![
                id,
                name,
                phase,
                goal,
                autonomy,
                json!({"minutes_this_week": 0}).to_string(),
                state.to_string(),
                now
            ],
        )?;
    }

    let decisions = [
        (
            "D-DEMO-001",
            "demo-b",
            "选择缓存方案",
            "Redis 还是本地缓存？",
            "choose",
            "architecture",
            "P1",
            "high",
            "costly",
            "R2",
            "high",
            Some("延迟优化整体延后".to_string()),
            Some(deadline_1500.clone()),
            json!({"option_id": "redis", "rationale": "命中率更高，运维已有经验", "confidence": 70}),
            json!([
                {"id": "redis", "label": "Redis", "description": "集中式缓存", "tradeoffs": "多一个依赖"},
                {"id": "local", "label": "本地缓存", "description": "进程内缓存", "tradeoffs": "一致性复杂"}
            ]),
            json!([
                {"type": "benchmark", "ref": "bench/cache.md", "summary": "Redis p95 更低", "verified": true},
                {"type": "doc", "ref": "docs/cache.md", "summary": "运维手册已更新", "verified": true}
            ]),
            json!({"option_id": "redis", "execute_at": deadline_1500, "conditions": "压测结论不变", "requires_human": false}),
            json!({"time_to_decide_minutes": 3, "context": "两种方案压测已完成。"}),
        ),
        (
            "D-DEMO-002",
            "demo-c",
            "批准订单表迁移",
            "是否在周六凌晨执行订单表迁移？",
            "approve",
            "production",
            "P1",
            "high",
            "costly",
            "R3",
            "high",
            Some("功能上线整体延后一周".to_string()),
            Some(deadline_1100.clone()),
            json!({"option_id": "approve", "rationale": "试运行通过；回滚已演练；窗口影响 20 分钟", "confidence": 80}),
            json!([
                {"id": "approve", "label": "批准", "description": "周六 02:00 执行", "tradeoffs": "需要值班 30 分钟"},
                {"id": "postpone", "label": "延期", "description": "下周六执行", "tradeoffs": "上线晚一周"},
                {"id": "reject", "label": "拒绝", "description": "重新设计", "tradeoffs": "返工 3 天"}
            ]),
            json!([
                {"type": "command", "ref": "make migrate-dry-run", "summary": "试运行 0 错误", "verified": true},
                {"type": "test", "ref": "tests/migration/test_orders.py", "summary": "3 个集成测试通过", "verified": true}
            ]),
            json!({"option_id": "approve", "execute_at": deadline_1100, "conditions": "未收到反对且迁移窗口不变", "requires_human": true}),
            json!({"time_to_decide_minutes": 4, "context": "周六 02:00 执行；试运行通过；回滚已验证。"}),
        ),
        (
            "D-DEMO-003",
            "demo-c",
            "确定重试策略",
            "固定间隔还是指数退避？",
            "choose",
            "local_code",
            "P2",
            "medium",
            "reversible",
            "R1",
            "medium",
            None,
            None,
            json!({"option_id": "backoff", "rationale": "避免重试风暴", "confidence": 60}),
            json!([
                {"id": "fixed", "label": "固定间隔", "description": "每 5s 重试", "tradeoffs": "实现简单"},
                {"id": "backoff", "label": "指数退避", "description": "1s/2s/4s", "tradeoffs": "需要上限"}
            ]),
            json!([
                {"type": "test", "ref": "tests/retry.rs", "summary": "重试用例通过", "verified": true}
            ]),
            json!({"option_id": "backoff", "execute_at": execute_003, "conditions": "无新失败样本", "requires_human": false}),
            json!({"time_to_decide_minutes": 2, "context": "重试策略待确认。"}),
        ),
    ];

    for (
        id,
        project_id,
        title,
        question,
        kind,
        class,
        priority,
        impact,
        reversibility,
        risk_class,
        cost_of_delay,
        delay_impact,
        deadline,
        recommendation,
        options,
        evidence,
        default_action,
        display,
    ) in decisions
    {
        tx.execute(
            "INSERT INTO decisions(
                id, project_id, title, question, type, status, priority, impact,
                reversibility, risk_class, cost_of_delay, delay_impact, created_at,
                deadline, requested_by, decision_maker, recommendation_json,
                options_json, evidence_json, default_action_json, links_json,
                display_json, class, is_demo, updated_at
             ) VALUES(?1, ?2, ?3, ?4, ?5, 'open', ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                      ?13, 'backend', 'human', ?14, ?15, ?16, ?17, '[]', ?18, ?19, 1, ?12)",
            params![
                id,
                project_id,
                title,
                question,
                kind,
                priority,
                impact,
                reversibility,
                risk_class,
                cost_of_delay,
                delay_impact,
                now,
                deadline,
                recommendation.to_string(),
                options.to_string(),
                evidence.to_string(),
                default_action.to_string(),
                display.to_string(),
                class
            ],
        )?;
    }

    db::log_event(
        &tx,
        "demo.seed",
        "portfolio",
        None,
        json!({"projects": 3, "decisions": 3}),
    )?;
    tx.commit()?;
    Ok(3)
}

pub fn reset(cli: &Cli, conn: &mut Connection) -> Result<i32> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM decisions WHERE is_demo = 1", [])?;
    tx.execute("DELETE FROM actions WHERE is_demo = 1", [])?;
    tx.execute("DELETE FROM promotions WHERE is_demo = 1", [])?;
    let projects = tx.execute("DELETE FROM projects WHERE is_demo = 1", [])? as i64;
    let batches = tx.execute("DELETE FROM batches WHERE is_demo = 1", [])? as i64;
    let audits = tx.execute("DELETE FROM audits WHERE is_demo = 1", [])? as i64;
    db::log_event(
        &tx,
        "demo.reset",
        "portfolio",
        None,
        json!({"projects": projects, "batches": batches, "audits": audits}),
    )?;
    tx.commit()?;

    let payload = json!({
        "ok": true,
        "deleted": {"projects": projects, "batches": batches, "audits": audits}
    });
    if cli.json {
        emit_json(&payload);
    } else {
        println!("{}", render::demo_reset(projects, batches, audits));
    }
    Ok(0)
}
