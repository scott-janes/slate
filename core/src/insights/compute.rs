//! The numbers: every tile computed from the gathered Spaces.

use std::collections::{BTreeMap, HashMap, HashSet};

use jiff::civil::Date;
use jiff::tz::TimeZone;

use crate::history::By;
use crate::page_cards::Column;
use crate::spaces::Space;

use super::gather::*;
use super::*;

pub(super) fn compute(
    spaces: &[&Space],
    query: &InsightsQuery,
    today: Date,
    tz: &TimeZone,
) -> Result<Insights, InsightsError> {
    if !RANGES.contains(&query.days) {
        return Err(InsightsError::BadRange { days: query.days });
    }
    let from = today.saturating_sub(days(i64::from(query.days) - 1));
    let first_week = monday_of(today).saturating_sub(days(7 * (TREND_WEEKS - 1)));
    let since = from.min(first_week);
    let gathered = spaces
        .iter()
        .map(|s| s.gather(since, today))
        .collect::<Result<Vec<_>, _>>()?;
    let in_range = |t: i64| date_of(t, tz).is_some_and(|d| d >= from && d <= today);

    // Cards done per day.
    let mut done: Vec<&Work> = gathered
        .iter()
        .flat_map(|g| &g.work)
        .filter(|w| !w.grill && w.done_in(from, today))
        .collect();
    done.sort_by_key(|w| std::cmp::Reverse(w.done_date));
    let mut day_counts = Vec::new();
    let mut day = from;
    while day <= today {
        let count = done.iter().filter(|w| w.done_date == Some(day)).count();
        day_counts.push(DayCount {
            date: day.to_string(),
            count,
        });
        day = day.saturating_add(days(1));
    }
    let best = day_counts
        .iter()
        .filter(|d| d.count > 0)
        .fold(None::<&DayCount>, |best, d| match best {
            Some(b) if b.count >= d.count => Some(b),
            _ => Some(d),
        })
        .cloned();
    let throughput = Throughput {
        total: done.len(),
        per_day: r1(done.len() as f64 / f64::from(query.days)),
        best,
        items: done
            .iter()
            .map(|w| w.item(w.done_date.map(day_label).unwrap_or_default()))
            .collect(),
        days: day_counts,
    };

    // Cycle time.
    let mut cycles: Vec<(&Work, Date, f64)> = Vec::new();
    for g in &gathered {
        for w in g.work.iter().filter(|w| w.line.is_none() && !w.grill) {
            if w.done_in(since, today)
                && let Some(d) = cycle_days(g.space, &w.path)
            {
                cycles.push((w, w.done_date.unwrap_or(today), d));
            }
        }
    }
    let sorted = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v
    };
    let mut in_range_cycles: Vec<&(&Work, Date, f64)> =
        cycles.iter().filter(|(_, d, _)| *d >= from).collect();
    in_range_cycles.sort_by(|a, b| b.2.total_cmp(&a.2));
    let values = sorted(in_range_cycles.iter().map(|c| c.2).collect());
    let range_median = median(&values).map(r1);
    let weeks: Vec<WeekCycle> = (0..TREND_WEEKS)
        .map(|i| {
            let start = first_week.saturating_add(days(7 * i));
            let end = start.saturating_add(days(6));
            let v = sorted(
                cycles
                    .iter()
                    .filter(|(_, d, _)| *d >= start && *d <= end)
                    .map(|c| c.2)
                    .collect(),
            );
            WeekCycle {
                label: format!("w{}", start.iso_week_date().week()),
                start: start.to_string(),
                median: median(&v).map(r1),
                count: v.len(),
            }
        })
        .collect();
    let earlier = weeks[0].median;
    let cycle = Cycle {
        count: values.len(),
        median: range_median,
        p90: p90(&values).map(r1),
        earlier,
        change_pct: match (range_median, earlier) {
            (Some(now), Some(then)) if then > 0.0 => {
                Some(((now - then) / then * 100.0).round() as i64)
            }
            _ => None,
        },
        weeks,
        items: in_range_cycles
            .iter()
            .map(|(w, _, d)| w.item(format!("{d:.1}d")))
            .collect(),
    };

    // Grill rounds.
    let mut open_rounds = Vec::new();
    let mut closed_rounds = Vec::new();
    let (mut questions, mut answered, mut accepted) = (0, 0, 0);
    let mut hours = Vec::new();
    for g in &gathered {
        for c in g
            .cards
            .iter()
            .filter(|c| c.kind.as_deref() == Some("grill"))
        {
            let closed = c.done() && c.done_date.is_some_and(|d| d >= from && d <= today);
            if c.done() && !closed {
                continue;
            }
            let (total, acc) = g.space.round_counts(&c.path);
            let open = c.round.map_or(0, |r| r.open);
            questions += total;
            answered += total.saturating_sub(open);
            accepted += acc;
            let item = |detail: String| Item {
                space: c.space.clone(),
                path: c.path.clone(),
                line: None,
                title: c.title.clone(),
                detail,
            };
            if closed {
                if let Some(h) = hours_to_answer(g.space, &c.path) {
                    hours.push(h);
                }
                let day = c.done_date.map(|d| d.to_string()).unwrap_or_default();
                closed_rounds.push((c.done_date, item(format!("answered {day}"))));
            } else {
                open_rounds.push(item(format!("{open} open")));
            }
        }
    }
    closed_rounds.sort_by_key(|(d, _)| std::cmp::Reverse(*d));
    let grill = Grill {
        rounds: open_rounds.len() + closed_rounds.len(),
        closed: closed_rounds.len(),
        open_rounds: open_rounds.len(),
        questions,
        answered,
        accepted,
        avg_hours: (!hours.is_empty()).then(|| r1(hours.iter().sum::<f64>() / hours.len() as f64)),
        items: open_rounds
            .into_iter()
            .chain(closed_rounds.into_iter().map(|(_, i)| i))
            .collect(),
    };

    // Claude vs you.
    let mut per_page: BTreeMap<(String, String), (usize, usize)> = BTreeMap::new();
    let mut groups = [
        EditGroup {
            label: "all Pages".into(),
            claude: 0,
            you: 0,
        },
        EditGroup {
            label: "plans".into(),
            claude: 0,
            you: 0,
        },
        EditGroup {
            label: "tickets".into(),
            claude: 0,
            you: 0,
        },
        EditGroup {
            label: "notes".into(),
            claude: 0,
            you: 0,
        },
    ];
    for g in &gathered {
        let kinds: HashMap<&str, usize> = g
            .cards
            .iter()
            .map(|c| {
                let group = match c.kind.as_deref() {
                    Some("plan" | "spec" | "grill") => 1,
                    Some("ticket") => 2,
                    _ => 3,
                };
                (c.path.as_str(), group)
            })
            .collect();
        for commit in g
            .log
            .iter()
            .filter(|c| c.by != By::Outside && in_range(c.time))
        {
            for (path, n) in &commit.files {
                let group = kinds.get(path.as_str()).copied().unwrap_or(3);
                let entry = per_page
                    .entry((g.space.name().to_string(), path.clone()))
                    .or_default();
                for i in [0, group] {
                    if commit.by == By::Claude {
                        groups[i].claude += n;
                    } else {
                        groups[i].you += n;
                    }
                }
                if commit.by == By::Claude {
                    entry.0 += n;
                } else {
                    entry.1 += n;
                }
            }
        }
    }
    let mut pages: Vec<_> = per_page.into_iter().collect();
    pages.sort_by_key(|(_, (c, y))| std::cmp::Reverse(c + y));
    let edits = Edits {
        claude: groups[0].claude,
        you: groups[0].you,
        groups: groups.to_vec(),
        items: pages
            .into_iter()
            .map(|((space, path), (c, y))| Item {
                title: path.rsplit('/').next().unwrap_or(&path).to_string(),
                space,
                path,
                line: None,
                detail: format!("Claude {c} · you {y}"),
            })
            .collect(),
    };

    // Stale Cards.
    let mut stale: Vec<(i64, Item)> = Vec::new();
    for g in &gathered {
        let uncommitted: HashSet<String> = g
            .space
            .git_state()
            .map(|s| s.pages.into_iter().map(|p| p.path).collect())
            .unwrap_or_default();
        let mut recent: HashMap<String, i64> = HashMap::new();
        for c in &g.log {
            for (path, _) in &c.files {
                let t = recent.entry(path.clone()).or_insert(c.time);
                *t = (*t).max(c.time);
            }
        }
        let mut ages: HashMap<&str, Option<i64>> = HashMap::new();
        for w in g.work.iter().filter(|w| w.column != Column::Done) {
            let age = *ages.entry(w.path.as_str()).or_insert_with(|| {
                g.space
                    .last_change(&w.path, &uncommitted, &recent, today, tz)
                    .map(|d| i64::from((today - d).get_days()))
            });
            if let Some(age) = age.filter(|a| *a >= i64::from(query.stale_days)) {
                stale.push((age, w.item(format!("{age}d"))));
            }
        }
    }
    stale.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.space.cmp(&b.1.space))
            .then_with(|| a.1.path.cmp(&b.1.path))
            .then_with(|| a.1.line.cmp(&b.1.line))
    });
    let stale = Stale {
        days: query.stale_days,
        items: stale.into_iter().map(|(_, i)| i).collect(),
    };

    // Per project.
    const NONE: &str = "no project";
    let mut rows: BTreeMap<(bool, String), ProjectRow> = BTreeMap::new();
    let mut project_items = Vec::new();
    let row = |project: &str| ProjectRow {
        project: project.to_string(),
        open: 0,
        in_progress: 0,
        blocked: 0,
        done: 0,
    };
    let mut total = row("total");
    for w in gathered.iter().flat_map(|g| &g.work).filter(|w| !w.grill) {
        if w.column == Column::Done && !w.done_in(from, today) {
            continue;
        }
        let name = w.project.as_deref().unwrap_or(NONE);
        let r = rows
            .entry((w.project.is_none(), name.to_string()))
            .or_insert_with(|| row(name));
        let (field, word): (fn(&mut ProjectRow) -> &mut usize, &str) = match w.column {
            Column::AwaitingYou | Column::Todo => (|r| &mut r.open, "open"),
            Column::InProgress => (|r| &mut r.in_progress, "in progress"),
            Column::Blocked => (|r| &mut r.blocked, "blocked"),
            Column::Done => (|r| &mut r.done, "done"),
        };
        *field(r) += 1;
        *field(&mut total) += 1;
        project_items.push(w.item(format!("{name} · {word}")));
    }
    let projects = Projects {
        rows: rows.into_values().collect(),
        total,
        items: project_items,
    };

    Ok(Insights {
        from: from.to_string(),
        to: today.to_string(),
        days: query.days,
        spaces: spaces.iter().map(|s| s.name().to_string()).collect(),
        throughput,
        cycle,
        grill,
        edits,
        stale,
        projects,
    })
}
