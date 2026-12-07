use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostureSnapshot {
    pub date: String,
    pub account_id: String,
    pub score: u8,
    pub grade: String,
    pub critical: i64,
    pub high: i64,
    pub medium: i64,
    pub warning: i64,
    pub projected_monthly_usd: f64,
}

/// Transparent 0-100 posture score:
/// Starts at 100, deducts 15/Critical, 8/High, 3/Medium, 1/Warning (clamped 0..=100).
pub fn calculate_posture_score(
    critical: i64,
    high: i64,
    medium: i64,
    warning: i64,
) -> (u8, String) {
    let deduction = (critical.max(0) * 15)
        + (high.max(0) * 8)
        + (medium.max(0) * 3)
        + warning.max(0);
    let score = (100 - deduction).clamp(0, 100) as u8;
    let grade = match score {
        95..=100 => "A+",
        88..=94 => "A",
        78..=87 => "B",
        65..=77 => "C",
        50..=64 => "D",
        _ => "F",
    }
    .to_string();
    (score, grade)
}

/// Generates a realistic 14-day historical posture trajectory for Demo Mode.
pub fn demo_posture_history(
    account_id: &str,
    today_score: u8,
    today_spend: f64,
) -> Vec<PostureSnapshot> {
    let today = Utc::now().date_naive();
    let mut out = Vec::with_capacity(14);
    for days_ago in (1..=13).rev() {
        let d = today - Duration::days(days_ago);
        // Show gradual hardening toward today's score
        let offset = (days_ago as i16 * 2).min(24);
        let s = (today_score as i16 - offset).clamp(15, 98) as u8;
        let (_, grade) = calculate_posture_score(
            ((100 - s) / 25) as i64,
            ((100 - s) / 14) as i64,
            2,
            1,
        );
        out.push(PostureSnapshot {
            date: d.format("%Y-%m-%d").to_string(),
            account_id: account_id.to_string(),
            score: s,
            grade,
            critical: ((100 - s) / 25) as i64,
            high: ((100 - s) / 14) as i64,
            medium: 2,
            warning: 1,
            projected_monthly_usd: ((today_spend * (0.9 + (days_ago as f64 * 0.01))) * 100.0)
                .round()
                / 100.0,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculates_posture_score_and_grades_correctly() {
        assert_eq!(calculate_posture_score(0, 0, 0, 0), (100, "A+".into()));
        assert_eq!(calculate_posture_score(0, 1, 1, 0), (89, "A".into()));
        assert_eq!(calculate_posture_score(1, 0, 1, 0), (82, "B".into()));
        assert_eq!(calculate_posture_score(2, 1, 0, 0), (62, "D".into()));
        assert_eq!(calculate_posture_score(10, 10, 10, 10), (0, "F".into()));
    }
}
