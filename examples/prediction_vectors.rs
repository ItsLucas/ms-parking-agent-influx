//! Deterministic public fixtures; no production data or database access.
#[allow(dead_code)]
#[path = "../src/predictor.rs"]
mod predictor;
use chrono::{Datelike, Duration, NaiveDate, Weekday};
use predictor::{DayCurve, GRID_LEN, REF_START_IDX, START_MIN, train_model};
use serde_json::json;

fn main() {
    let base = NaiveDate::from_ymd_opt(2026, 9, 7).unwrap();
    let days: Vec<_> = (0..10)
        .map(|week| {
            let date = base + Duration::weeks(week);
            let curve = (0..GRID_LEN)
                .map(|i| (480.0 - 4.0 * i.saturating_sub(REF_START_IDX) as f64).max(0.0))
                .collect();
            DayCurve {
                date,
                weekday: date.weekday(),
                curve,
                live: Vec::new(),
                full_min: Some(START_MIN + REF_START_IDX + 120),
            }
        })
        .collect();
    let model = train_model(&days, base + Duration::weeks(10)).unwrap();
    let cases = [
        (540, 100., None, None),
        (580, 60., None, Some(5.)),
        (540, 100., None, Some(-1.)),
        (540, 0., None, None),
        (560, 8., Some(550), None),
        (745, 120., None, None),
    ];
    let mut vectors: Vec<_> = cases
        .into_iter()
        .map(|(minute, free, lock, rate)| {
            let p = model
                .predict_at(Weekday::Mon, minute, free, lock, rate)
                .unwrap();
            json!({"args":[1, minute, free, lock, rate], "expected":{
                "willFillProb":p.will_fill_prob, "isFull":p.is_full,
                "predictedFullMin":p.predicted_full_min, "remainingMins":p.remaining_mins,
                "p20FullMin":p.p20_full_min, "p80FullMin":p.p80_full_min
            }})
        })
        .collect();
    // A second history exercises the warm calibration path instead of only cold fallback.
    let history: Vec<_> = (0..56)
        .map(|i| base + Duration::days(i))
        .filter(|date| predictor::is_weekday(date.weekday()))
        .map(|date| {
            let mut d = days[0].clone();
            d.date = date;
            d.weekday = date.weekday();
            d.live = vec![None; GRID_LEN];
            d.live[540 - START_MIN] = Some((80., Some(4.)));
            d
        })
        .collect();
    let warm = train_model(&history, base + Duration::days(56)).unwrap();
    let p = warm
        .predict_at(Weekday::Mon, 540, 80., None, Some(4.))
        .unwrap();
    assert!(p.p80_full_min.unwrap() > p.predicted_full_min.unwrap());
    vectors.push(json!({
        "training": {"start":"2026-09-07", "calendarDays":56, "weekdaysOnly":true,
            "liveAtMinute":540, "smoothedFree":80, "rate":4},
        "args":[1,540,80,null,4], "expected":{
            "willFillProb":p.will_fill_prob, "isFull":p.is_full,
            "predictedFullMin":p.predicted_full_min, "remainingMins":p.remaining_mins,
            "p20FullMin":p.p20_full_min, "p80FullMin":p.p80_full_min
        }
    }));
    println!("{}", json!(vectors));
}
