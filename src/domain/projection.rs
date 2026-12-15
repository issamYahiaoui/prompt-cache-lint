//! Projected monthly waste: the measured waste per recorded request, scaled to a traffic level.

use serde::Serialize;

/// Days in the projected month. A fixed 30 keeps the figure comparable between runs.
pub const DAYS_PER_MONTH: u64 = 30;

/// How the projection is computed, printed beside it in every report.
pub const FORMULA: &str = "wasted_usd / requests * requests_per_day * 30";

/// The run's waste scaled to `requests_per_day` over a 30-day month.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Projection {
    pub requests_per_day: u64,
    pub days_per_month: u64,
    /// Estimated cached tokens lost per month at this traffic, rounded to a whole token.
    pub monthly_lost_tokens: u64,
    /// Estimated extra spend per month at this traffic, priced models only, rounded to cents.
    pub monthly_wasted_usd: f64,
    pub formula: String,
}

/// Scale the waste measured over `requests` recorded requests to `requests_per_day`.
/// It assumes the recordings are a fair sample of the traffic. With no requests read
/// there is nothing to scale, so the projection is zero.
pub fn project(
    wasted_usd: f64,
    lost_tokens: u64,
    requests: usize,
    requests_per_day: u64,
) -> Projection {
    let monthly_requests = requests_per_day as f64 * DAYS_PER_MONTH as f64;
    let scale = if requests == 0 {
        0.0
    } else {
        monthly_requests / requests as f64
    };
    Projection {
        requests_per_day,
        days_per_month: DAYS_PER_MONTH,
        monthly_lost_tokens: (lost_tokens as f64 * scale).round() as u64,
        // Adding 0.0 turns a -0.0 into 0.0, so a report never shows "$-0.00".
        monthly_wasted_usd: (wasted_usd * scale * 100.0).round() / 100.0 + 0.0,
        formula: FORMULA.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_per_request_waste_to_a_month() {
        // $0.003 over 2 requests is $0.0015 a request; 10,000 a day for 30 days is $450.
        let p = project(0.003, 1000, 2, 10_000);
        assert!((p.monthly_wasted_usd - 450.0).abs() < 1e-9);
        assert_eq!(p.monthly_lost_tokens, 150_000_000);
        assert_eq!((p.requests_per_day, p.days_per_month), (10_000, 30));
        assert_eq!(p.formula, FORMULA);
    }

    #[test]
    fn rounds_dollars_to_cents() {
        // 0.000123 / 3 * 1 * 30 = 0.00123
        assert_eq!(project(0.000123, 1, 3, 1).monthly_wasted_usd, 0.0);
        // 0.01 / 3 * 1 * 30 = 0.1
        assert!((project(0.01, 7, 3, 1).monthly_wasted_usd - 0.1).abs() < 1e-9);
        assert_eq!(project(0.01, 7, 3, 1).monthly_lost_tokens, 70);
    }

    #[test]
    fn nothing_read_projects_nothing() {
        let p = project(0.0, 0, 0, 5000);
        assert_eq!(p.monthly_wasted_usd, 0.0);
        assert!(p.monthly_wasted_usd.is_sign_positive());
        assert_eq!(p.monthly_lost_tokens, 0);
    }
}
