//! Deciding when to notify: a new Awaiting-you Card in any Space, or an
//! agent run that finished, each once, as `[notifications]` allows (on/off,
//! muted Spaces, quiet hours, priority 1 only). The clock is an argument.

mod support;

use jiff::civil::{Date, Time};
use slate_core::board::SpaceToday;
use slate_core::notify::{FinishedRun, Notification, NotificationSettings, Notifier};
use support::TempSpace;

fn today() -> Date {
    "2026-12-24".parse().unwrap()
}

fn at(hhmm: &str) -> Time {
    format!("{hhmm}:00").parse().unwrap()
}

fn awaiting(env: &TempSpace) -> Vec<SpaceToday> {
    env.spaces().today(today()).unwrap()
}

/// (space, path, title, body) of each notification.
fn summary(notes: &[Notification]) -> Vec<(&str, &str, &str, &str)> {
    notes
        .iter()
        .map(|n| {
            (
                n.space.as_str(),
                n.path.as_str(),
                n.title.as_str(),
                n.body.as_str(),
            )
        })
        .collect()
}

const CARDS: &str = "inbox/cards.md";

#[test]
fn only_cards_new_to_awaiting_you_notify_each_once() {
    let env = TempSpace::with(&["notes", "work"]);
    env.put(
        CARDS,
        "* [ ] Pick a Card id format [status: awaiting-you]\n",
    );
    let mut notifier = Notifier::new(&awaiting(&env));
    let on = NotificationSettings::default();

    assert!(
        notifier
            .awaiting(&awaiting(&env), &on, at("10:00"))
            .is_empty()
    );

    env.put(
        CARDS,
        "* [ ] Pick a Card id format [status: awaiting-you]\n* [ ] Review TICK-008 [status: awaiting-you]\n",
    );
    env.put_in(
        "work",
        "plans/csv/plan.md",
        "---\ntype: plan\nstatus: awaiting-you\n---\n# CSV import\n",
    );
    let notes = notifier.awaiting(&awaiting(&env), &on, at("10:00"));
    assert_eq!(
        summary(&notes),
        [
            ("notes", CARDS, "Awaiting you · notes", "Review TICK-008"),
            (
                "work",
                "plans/csv/plan.md",
                "Awaiting you · work",
                "CSV import"
            ),
        ]
    );
    assert_eq!(notes[0].line, Some(2));
    assert_eq!(notes[1].line, None);
    // Seen: not again.
    assert!(
        notifier
            .awaiting(&awaiting(&env), &on, at("10:01"))
            .is_empty()
    );
}

#[test]
fn a_card_that_leaves_awaiting_you_and_comes_back_notifies_again() {
    let env = TempSpace::new();
    let mut notifier = Notifier::new(&awaiting(&env));
    let on = NotificationSettings::default();
    let waiting = "* [ ] Review TICK-008 [status: awaiting-you]\n";

    env.put(CARDS, waiting);
    assert_eq!(
        notifier.awaiting(&awaiting(&env), &on, at("10:00")).len(),
        1
    );
    env.put(CARDS, "* [ ] Review TICK-008 [status: in-progress]\n");
    assert!(
        notifier
            .awaiting(&awaiting(&env), &on, at("10:00"))
            .is_empty()
    );
    env.put(CARDS, waiting);
    assert_eq!(
        notifier.awaiting(&awaiting(&env), &on, at("10:00")).len(),
        1
    );
}

#[test]
fn off_muted_spaces_and_lower_priorities_stay_quiet_and_are_not_kept_for_later() {
    let env = TempSpace::with(&["notes", "work"]);
    let mut notifier = Notifier::new(&awaiting(&env));
    env.put(
        CARDS,
        "* [ ] Top [status: awaiting-you] [priority: 1]\n* [ ] Middling [status: awaiting-you] [priority: 2]\n* [ ] Plain [status: awaiting-you]\n",
    );
    env.put_in(
        "work",
        CARDS,
        "* [ ] Work top [status: awaiting-you] [priority: 1]\n",
    );

    let off = NotificationSettings {
        enabled: false,
        ..Default::default()
    };
    assert!(
        notifier
            .awaiting(&awaiting(&env), &off, at("10:00"))
            .is_empty()
    );
    // Turned on again: what arrived while off doesn't come in a burst.
    let on = NotificationSettings::default();
    assert!(
        notifier
            .awaiting(&awaiting(&env), &on, at("10:00"))
            .is_empty()
    );

    let mut fresh = Notifier::new(&[]);
    let picky = NotificationSettings {
        priority_one_only: true,
        muted_spaces: vec!["work".to_string()],
        ..Default::default()
    };
    let notes = fresh.awaiting(&awaiting(&env), &picky, at("10:00"));
    assert_eq!(
        summary(&notes),
        [("notes", CARDS, "Awaiting you · notes", "Top")]
    );
}

#[test]
fn quiet_hours_run_from_their_start_up_to_their_end_and_may_cross_midnight() {
    let overnight = NotificationSettings {
        quiet_hours: true,
        quiet_from: "22:00".parse().unwrap(),
        quiet_to: "08:00".parse().unwrap(),
        ..Default::default()
    };
    let lunch = NotificationSettings {
        quiet_hours: true,
        quiet_from: "12:00".parse().unwrap(),
        quiet_to: "13:00".parse().unwrap(),
        ..Default::default()
    };
    let unset = NotificationSettings {
        quiet_hours: false,
        ..overnight.clone()
    };

    for (time, quiet) in [
        ("21:59", false),
        ("22:00", true),
        ("23:30", true),
        ("00:00", true),
        ("07:59", true),
        ("08:00", false),
    ] {
        assert_eq!(overnight.quiet_at(at(time)), quiet, "overnight at {time}");
        assert!(!unset.quiet_at(at(time)));
    }
    for (time, quiet) in [("11:59", false), ("12:00", true), ("13:00", false)] {
        assert_eq!(lunch.quiet_at(at(time)), quiet, "lunch at {time}");
    }

    let env = TempSpace::new();
    let mut notifier = Notifier::new(&[]);
    env.put(CARDS, "* [ ] Review TICK-008 [status: awaiting-you]\n");
    assert!(
        notifier
            .awaiting(&awaiting(&env), &overnight, at("23:00"))
            .is_empty()
    );
}

#[test]
fn quiet_hours_read_and_write_as_hours_and_minutes() {
    let text = "quiet_hours = true\nquiet_from = \"21:30\"\nquiet_to = \"07:05\"\n";
    let settings: NotificationSettings = toml::from_str(text).unwrap();
    assert!(settings.enabled);
    assert!(settings.quiet_at(at("21:30")));
    assert!(!settings.quiet_at(at("07:05")));
    let written = toml::to_string(&settings).unwrap();
    assert!(written.contains("quiet_from = \"21:30\""), "{written}");
    assert!(written.contains("quiet_to = \"07:05\""), "{written}");

    for bad in ["25:00", "7pm", "12:60", ""] {
        let text = format!("quiet_from = \"{bad}\"\n");
        assert!(
            toml::from_str::<NotificationSettings>(&text).is_err(),
            "{bad}"
        );
    }
}

fn run(id: u64, exit_code: Option<i32>) -> FinishedRun {
    FinishedRun {
        id,
        space: "notes".to_string(),
        page: "plans/v1/plan.md".to_string(),
        agent: "Claude Code".to_string(),
        exit_code,
    }
}

#[test]
fn a_finished_run_notifies_once_saying_how_it_ended() {
    let mut notifier = Notifier::new(&[]);
    let on = NotificationSettings::default();

    let done = notifier.run_finished(&run(1, Some(0)), &on, at("10:00"));
    assert_eq!(
        summary(done.as_slice()),
        [(
            "notes",
            "plans/v1/plan.md",
            "Claude Code finished · notes",
            "plans/v1/plan.md"
        )]
    );
    assert!(
        notifier
            .run_finished(&run(1, Some(0)), &on, at("10:00"))
            .is_none()
    );

    let failed = notifier
        .run_finished(&run(2, Some(1)), &on, at("10:00"))
        .unwrap();
    assert_eq!(failed.title, "Claude Code stopped (exit 1) · notes");
    let stopped = notifier
        .run_finished(&run(3, None), &on, at("10:00"))
        .unwrap();
    assert_eq!(stopped.title, "Claude Code stopped · notes");
}

#[test]
fn a_finished_run_follows_the_same_settings_and_its_own_switch() {
    let mut notifier = Notifier::new(&[]);
    for (i, settings) in [
        NotificationSettings {
            enabled: false,
            ..Default::default()
        },
        NotificationSettings {
            agent_runs: false,
            ..Default::default()
        },
        NotificationSettings {
            muted_spaces: vec!["notes".to_string()],
            ..Default::default()
        },
        NotificationSettings {
            quiet_hours: true,
            ..Default::default()
        },
    ]
    .iter()
    .enumerate()
    {
        assert!(
            notifier
                .run_finished(&run(i as u64, Some(0)), settings, at("23:00"))
                .is_none(),
            "{i}"
        );
    }
}
