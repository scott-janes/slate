//! Presence: agent sessions and the Pages each wrote lately, published
//! outside the Space and read by the app. The clock is the `now` passed in.

use slate_core::presence::{FADE_SECONDS, FORGET_SECONDS, SessionPresence, read_active};

#[test]
fn a_session_lists_the_pages_it_wrote_latest_first_until_they_fade() {
    let mut s = SessionPresence::new("u1", "claude-code");
    s.wrote("chalk", "plans/v1/plan.md", 100);
    s.wrote("chalk", "plans/v1/grill/round-01.md", 160);
    s.wrote("chalk", "plans/v1/plan.md", 200);

    let active = s.active(250).unwrap();
    assert_eq!(
        active
            .pages
            .iter()
            .map(|t| (t.path.as_str(), t.at))
            .collect::<Vec<_>>(),
        [
            ("plans/v1/plan.md", 200),
            ("plans/v1/grill/round-01.md", 160)
        ]
    );
    let later = s.active(160 + FADE_SECONDS).unwrap();
    assert_eq!(
        later.pages.len(),
        1,
        "the round faded, the plan is still on"
    );
    assert_eq!(s.active(200 + FADE_SECONDS), None, "everything faded");
}

#[test]
fn published_sessions_are_read_back_and_old_ones_removed() {
    let dir = tempfile::TempDir::new().unwrap();
    let presence = dir.path().join(".presence");
    let mut a = SessionPresence::new("a/1", "claude-code");
    a.wrote("chalk", "x.md", 10_000);
    let mut b = SessionPresence::new("b", "opencode");
    b.wrote("chalk", "y.md", 10_100);
    let mut old = SessionPresence::new("old", "claude-code");
    old.wrote("chalk", "z.md", 10);
    for s in [&a, &b, &old] {
        s.publish(&presence).unwrap();
    }

    let active = read_active(&presence, 10_110);

    assert_eq!(
        active.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        ["b", "a/1"]
    );
    assert!(
        !presence.join("old.json").exists(),
        "older than {FORGET_SECONDS}s: removed"
    );
    assert!(presence.join("a_1.json").exists());
    assert!(read_active(&dir.path().join("none"), 0).is_empty());
}
