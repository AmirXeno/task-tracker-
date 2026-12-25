use super::*;
use anyhow::bail;
use serde_json::json;

fn setting(q: &V, key: &str, default: i64, min: i64, max: i64) -> Result<i64> {
    if q[key].is_null() {
        return Ok(default);
    }
    let n = q[key]
        .as_i64()
        .context("Use whole numbers for scheduling preferences")?;
    ensure!((min..=max).contains(&n), "Invalid {key} ({min}–{max})");
    Ok(n)
}

#[derive(Clone)]
struct Load {
    target: i64,
    used: i64,
    free: i64,
    major: i64,
}
impl Load {
    fn room(&self, big: bool, max: i64) -> i64 {
        if big && self.major >= max {
            0
        } else {
            self.free.max(0)
        }
    }
}

pub(crate) fn plan(items: &[V], days: &mut [V], q: &V) -> Result<V> {
    let ids = q["ids"].as_array().context("Select tasks")?;
    ensure!(
        ids.len() <= 500 && ids.iter().all(|id| items.iter().any(|t| t["id"] == *id)),
        "Select up to 500 current tasks"
    );
    let strategy = s(&q["strategy"]);
    if !matches!(strategy, "balanced" | "asap" | "deadline") {
        bail!("Unknown scheduling strategy")
    }
    let utilization = setting(q, "utilization", 80, 1, 100)?;
    let reduction = setting(q, "reduction", 25, 0, 100)?;
    let max = setting(q, "maxMajor", 3, 1, 50)?;
    let min = setting(q, "minimum", 30, 1, 1440)?;
    let warn = setting(q, "warn", 3, 1, 100)?;
    let split = q["split"] != false;
    let mut loads = vec![];
    for d in days.iter_mut() {
        let contains = |key: &str| q[key].as_array().is_some_and(|r| r.contains(&d["dow"]));
        let base = d["capacity"]
            .as_i64()
            .or_else(|| q["limits"][s(&d["day"])].as_i64())
            .unwrap_or(0)
            .clamp(0, 1440);
        let reduced = if contains("reduced") {
            100 - reduction
        } else {
            100
        };
        let target = if d["off"] == true || contains("rest") {
            0
        } else {
            base * utilization * reduced / 10000
        };
        let used = d["booked"].as_i64().unwrap_or(0);
        let free = (target - used)
            .max(0)
            .min(d["remainingToday"].as_i64().unwrap_or(1440));
        d["budget"] = json!(free);
        d["target"] = json!(target);
        loads.push(Load {
            target,
            used,
            free,
            major: d["major"].as_i64().unwrap_or(0),
        });
    }
    let mut queue: Vec<_> = items.iter().filter(|t| ids.contains(&t["id"])).collect();
    if strategy == "deadline" {
        queue.sort_by_key(|t| {
            let due = s(&t["due"]);
            (due.is_empty(), due.to_owned())
        });
    }
    let mut moves = vec![];
    let mut excluded = vec![];
    for t in queue {
        let id = &t["id"];
        if !s(&t["reason"]).is_empty() {
            excluded.push(json!({"id":id,"reason":t["reason"]}));
            continue;
        }
        let total = t["minutes"].as_i64().context("Missing minutes")?;
        let big = total >= 60;
        let due = s(&t["due"]);
        let late = |i: usize| !due.is_empty() && s(&days[i]["day"]) > due;
        let mut order: Vec<usize> = (0..days.len())
            .filter(|&i| loads[i].room(big, max) > 0)
            .collect();
        order.sort_by_key(|&i| {
            let l = &loads[i];
            let score = if strategy == "balanced" {
                (l.used + total.min(l.free)) * 10000 / l.target.max(1)
            } else {
                0
            };
            (late(i), score, i)
        });
        // Prefer a whole on-time slot. When a deadline would slip, try a split first.
        let mut parts = vec![];
        for on_time in [true, false] {
            let eligible: Vec<_> = order
                .iter()
                .copied()
                .filter(|&i| !on_time || !late(i))
                .collect();
            if let Some(&i) = eligible.iter().find(|&&i| loads[i].free >= total) {
                parts.push((i, total));
                break;
            }
            if !split || total < 2 * min {
                continue;
            }
            // Find a feasible set without a final fragment below the minimum.
            let mut candidates: Vec<_> = eligible
                .into_iter()
                .filter(|&i| loads[i].free >= min)
                .collect();
            let limit = (total / min) as usize;
            if candidates.len() > limit
                && candidates
                    .iter()
                    .take(limit)
                    .map(|&i| loads[i].free)
                    .sum::<i64>()
                    < total
            {
                candidates.sort_by_key(|&i| std::cmp::Reverse(loads[i].free));
            }
            let mut capacity = 0;
            let mut chosen = vec![];
            for i in candidates.into_iter().take(limit) {
                chosen.push(i);
                capacity += loads[i].free;
                if capacity >= total {
                    break;
                }
            }
            if capacity < total {
                continue;
            }
            let mut left = total;
            let mut count = chosen.len() as i64;
            for i in chosen {
                count -= 1;
                capacity -= loads[i].free;
                let ideal = if strategy == "balanced" {
                    (left + count) / (count + 1)
                } else {
                    left
                };
                let n = ideal
                    .max(left - capacity)
                    .max(min)
                    .min(left - count * min)
                    .min(loads[i].free);
                parts.push((i, n));
                left -= n;
            }
            ensure!(left == 0, "Split mismatch");
            break;
        }
        if parts.is_empty() || moves.len() + parts.len() > 500 {
            let reason = if !parts.is_empty() {
                "500-move batch limit"
            } else if big && loads.iter().any(|l| l.free > 0 && l.major >= max) {
                "Major task limit or insufficient capacity"
            } else if !split {
                "No single day fits. Enable splitting or extend the horizon"
            } else {
                "Insufficient capacity after buffers, days off and minimum split size"
            };
            excluded.push(json!({"id":id,"reason":reason}));
            continue;
        }
        parts.sort_by_key(|p| p.0);
        let sources: Vec<_> = t["slots"]
            .as_array()
            .context("Missing slots")?
            .iter()
            .map(|a| &a["key"])
            .collect();
        for (index, &(i, n)) in parts.iter().enumerate() {
            let l = &mut loads[i];
            l.free -= n;
            l.used += n;
            if big {
                l.major += 1
            }
            let rule = match strategy {
                "balanced" => "Lowest projected load among eligible days",
                "deadline" => "Earliest fit in due-date order",
                _ => "Earliest fit in priority order",
            };
            let why = format!(
                "{} · {} of {} min booked{}",
                rule,
                l.used,
                l.target,
                if late(i) { " · Past deadline" } else { "" }
            );
            moves.push(json!({"id":id,"day":days[i]["day"],"minutes":n,"sources":if index==0{sources.clone()}else{vec![]},"part":index+1,"parts":parts.len(),"major":big,"why":why,"warning":t["postponements"].as_i64().unwrap_or(0)>=warn}));
        }
    }
    Ok(json!({"moves":moves,"excluded":excluded}))
}
