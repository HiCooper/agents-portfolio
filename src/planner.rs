use chrono::{DateTime, FixedOffset, NaiveTime};

#[derive(Debug, Clone)]
pub struct Candidate {
    pub id: String,
    pub project_id: String,
    pub priority: u8,
    pub deadline: Option<DateTime<FixedOffset>>,
    pub cost_of_delay: u8,
    pub created_at: DateTime<FixedOffset>,
}

pub fn priority_rank(priority: &str) -> u8 {
    match priority {
        "P0" => 0,
        "P1" => 1,
        "P2" => 2,
        _ => 3,
    }
}

pub fn cost_rank(cost: &str) -> u8 {
    match cost {
        "high" => 0,
        "medium" => 1,
        _ => 2,
    }
}

fn deadline_key(deadline: &Option<DateTime<FixedOffset>>) -> (bool, i64) {
    match deadline {
        Some(value) => (false, value.timestamp()),
        None => (true, i64::MAX),
    }
}

/// Sort candidates, then take every card of the top project up to `max_cards`.
///
/// A batch carries exactly one project. When focus is active only P0 cards are
/// eligible, so a portfolio can legitimately become quiet.
pub fn plan_batch(
    mut candidates: Vec<Candidate>,
    focus_only_p0: bool,
    max_cards: usize,
) -> Option<(String, Vec<String>)> {
    if focus_only_p0 {
        candidates.retain(|card| card.priority == 0);
    }
    if candidates.is_empty() {
        return None;
    }
    candidates.sort_by(|left, right| {
        left.priority
            .cmp(&right.priority)
            .then_with(|| deadline_key(&left.deadline).cmp(&deadline_key(&right.deadline)))
            .then_with(|| left.cost_of_delay.cmp(&right.cost_of_delay))
            .then_with(|| {
                left.created_at
                    .timestamp()
                    .cmp(&right.created_at.timestamp())
            })
            .then_with(|| left.id.cmp(&right.id))
    });
    let project = candidates[0].project_id.clone();
    let ids = candidates
        .iter()
        .filter(|card| card.project_id == project)
        .take(max_cards.max(1))
        .map(|card| card.id.clone())
        .collect();
    Some((project, ids))
}

/// Next configured decision window; "next" once today's windows have passed.
pub fn next_window(
    now: DateTime<FixedOffset>,
    window_times: &[String],
    decision_windows: usize,
) -> String {
    let limit = decision_windows.max(1).min(window_times.len().max(1));
    for raw in window_times.iter().take(limit) {
        if let Ok(time) = NaiveTime::parse_from_str(raw, "%H:%M")
            && now.time() < time
        {
            return raw.clone();
        }
    }
    "next".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(hour: u32, minute: u32, day: u32) -> DateTime<FixedOffset> {
        FixedOffset::east_opt(8 * 3600)
            .unwrap()
            .with_ymd_and_hms(2026, 12, day, hour, minute, 0)
            .unwrap()
    }

    fn card(id: &str, project: &str, priority: u8, deadline_hour: Option<u32>) -> Candidate {
        Candidate {
            id: id.to_string(),
            project_id: project.to_string(),
            priority,
            deadline: deadline_hour.map(|hour| at(hour, 0, 12)),
            cost_of_delay: 0,
            created_at: at(8, 0, 12),
        }
    }

    #[test]
    fn priority_beats_deadline() {
        let cards = vec![
            card("D-P1", "a", 1, Some(9)),
            card("D-P0", "b", 0, Some(17)),
        ];
        let (project, ids) = plan_batch(cards, false, 3).unwrap();
        assert_eq!(project, "b");
        assert_eq!(ids, vec!["D-P0"]);
    }

    #[test]
    fn earlier_deadline_wins_within_priority() {
        let cards = vec![
            card("D-late", "a", 1, Some(16)),
            card("D-early", "a", 1, Some(10)),
        ];
        let (_, ids) = plan_batch(cards, false, 3).unwrap();
        assert_eq!(ids, vec!["D-early", "D-late"]);
    }

    #[test]
    fn missing_deadline_sorts_last() {
        let cards = vec![
            card("D-none", "a", 1, None),
            card("D-some", "a", 1, Some(16)),
        ];
        let (_, ids) = plan_batch(cards, false, 3).unwrap();
        assert_eq!(ids, vec!["D-some", "D-none"]);
    }

    #[test]
    fn cost_of_delay_breaks_deadline_ties() {
        let mut cheap = card("D-cheap", "a", 1, Some(10));
        cheap.cost_of_delay = 2;
        let mut expensive = card("D-expensive", "a", 1, Some(10));
        expensive.cost_of_delay = 0;
        let (_, ids) = plan_batch(vec![cheap, expensive], false, 3).unwrap();
        assert_eq!(ids, vec!["D-expensive", "D-cheap"]);
    }

    #[test]
    fn batch_contains_one_project_and_at_most_three_cards() {
        let mut cards = vec![
            card("D1", "a", 0, Some(9)),
            card("D2", "a", 0, Some(10)),
            card("D3", "a", 0, Some(11)),
            card("D4", "a", 0, Some(12)),
            card("D5", "b", 0, Some(8)),
        ];
        cards.push(card("D0", "a", 0, Some(8)));
        let (project, ids) = plan_batch(cards, false, 3).unwrap();
        assert_eq!(project, "a");
        assert_eq!(ids, vec!["D0", "D1", "D2"]);
    }

    #[test]
    fn focus_limits_to_p0() {
        let cards = vec![card("D-P1", "a", 1, Some(9))];
        assert!(plan_batch(cards, true, 3).is_none());
    }

    #[test]
    fn next_window_picks_first_future_slot() {
        let times: Vec<String> = ["09:30", "11:30", "14:00", "16:00", "17:30"]
            .iter()
            .map(|value| value.to_string())
            .collect();
        assert_eq!(next_window(at(10, 0, 12), &times, 4), "11:30");
        assert_eq!(next_window(at(9, 0, 12), &times, 4), "09:30");
        assert_eq!(next_window(at(16, 30, 12), &times, 4), "next");
    }
}
