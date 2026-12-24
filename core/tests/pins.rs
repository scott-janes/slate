//! Harpoon pins: up to four Pages per Space, kept beside the config (never
//! in the Space). Through slate-core's public API, on temp dirs only.

mod support;

use slate_core::pages::Author;
use support::TempSpace;

/// `env` with the Pages `paths` in Space `notes`.
fn with_pages(paths: &[&str]) -> TempSpace {
    let env = TempSpace::new();
    for path in paths {
        env.put(path, "# Page\n");
    }
    env
}

fn strings(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|p| p.to_string()).collect()
}

#[test]
fn a_space_has_no_pins_until_one_is_pinned() {
    let env = TempSpace::new();
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();

    assert_eq!(env.config().pins(notes).unwrap(), Vec::<String>::new());
}

#[test]
fn pins_append_in_order_and_a_page_is_pinned_once() {
    let env = with_pages(&["plans/v1/plan.md", "todo.md"]);
    let config = env.config();
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();

    config.pin(notes, "plans/v1/plan.md").unwrap();
    config.pin(notes, "todo.md").unwrap();
    let pins = config.pin(notes, "plans/v1/plan.md").unwrap();

    assert_eq!(pins, strings(&["plans/v1/plan.md", "todo.md"]));
    assert_eq!(config.pins(notes).unwrap(), pins);
}

#[test]
fn a_fifth_pin_is_refused_and_changes_nothing() {
    let env = with_pages(&["a.md", "b.md", "c.md", "d.md", "e.md"]);
    let config = env.config();
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();
    for page in ["a.md", "b.md", "c.md", "d.md"] {
        config.pin(notes, page).unwrap();
    }

    let err = config.pin(notes, "e.md").unwrap_err().to_string();

    assert!(err.contains("4 pins"), "{err}");
    assert_eq!(
        config.pins(notes).unwrap(),
        strings(&["a.md", "b.md", "c.md", "d.md"])
    );
}

#[test]
fn pins_are_kept_per_space_beside_the_config_not_in_the_space() {
    let env = TempSpace::with(&["notes", "work"]);
    env.put_in("notes", "a.md", "# A\n");
    env.put_in("work", "w.md", "# W\n");
    let config = env.config();
    let spaces = env.spaces();
    let (notes, work) = (
        spaces.get(Some("notes")).unwrap(),
        spaces.get(Some("work")).unwrap(),
    );

    config.pin(notes, "a.md").unwrap();
    config.pin(work, "w.md").unwrap();

    assert_eq!(config.pins(notes).unwrap(), strings(&["a.md"]));
    assert_eq!(config.pins(work).unwrap(), strings(&["w.md"]));
    let file = std::fs::read_to_string(env.config_dir().join("pins.toml")).unwrap();
    assert!(file.contains("notes = [\"a.md\"]"), "{file}");
    let in_space: Vec<_> = std::fs::read_dir(env.dir()).unwrap().collect();
    assert_eq!(in_space.len(), 1, "the Space folder was written to");
}

#[test]
fn set_pins_reorders_and_removes() {
    let env = with_pages(&["a.md", "b.md", "c.md"]);
    let config = env.config();
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();
    for page in ["a.md", "b.md", "c.md"] {
        config.pin(notes, page).unwrap();
    }

    let pins = config.set_pins(notes, &strings(&["c.md", "a.md"])).unwrap();

    assert_eq!(pins, strings(&["c.md", "a.md"]));
    assert_eq!(config.pins(notes).unwrap(), pins);
}

#[test]
fn set_pins_refuses_a_page_twice_or_more_than_four() {
    let env = with_pages(&["a.md", "b.md"]);
    let config = env.config();
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();
    config.pin(notes, "a.md").unwrap();

    let twice = config
        .set_pins(notes, &strings(&["b.md", "b.md"]))
        .unwrap_err();
    let five = config
        .set_pins(notes, &strings(&["1.md", "2.md", "3.md", "4.md", "5.md"]))
        .unwrap_err();

    assert!(twice.to_string().contains("b.md"), "{twice}");
    assert!(five.to_string().contains("4 pins"), "{five}");
    assert_eq!(config.pins(notes).unwrap(), strings(&["a.md"]));
}

#[test]
fn a_pin_is_a_page_address_parsed_by_the_core_and_must_be_a_page() {
    let env = with_pages(&["plans/v1/plan.md", "other.md"]);
    env.put("uid.md", "---\nuid: k3f9x2qa\n---\n");
    let config = env.config();
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();

    config.pin(notes, "plans/v1/plan").unwrap();
    config.pin(notes, "k3f9x2qa").unwrap();
    let missing = config.pin(notes, "nope.md").unwrap_err().to_string();
    let outside = config.pin(notes, "../escape.md").unwrap_err().to_string();
    let set_missing = config
        .set_pins(notes, &strings(&["other.md", "gone.md"]))
        .unwrap_err()
        .to_string();

    assert_eq!(missing, "no Page `nope.md` in Space `notes`");
    assert!(outside.contains("../escape.md"), "{outside}");
    assert_eq!(set_missing, "no Page `gone.md` in Space `notes`");
    assert_eq!(
        config.pins(notes).unwrap(),
        strings(&["plans/v1/plan.md", "uid.md"])
    );
    let set = config
        .set_pins(notes, &strings(&["uid.md", "other"]))
        .unwrap();
    assert_eq!(set, strings(&["uid.md", "other.md"]));
}

#[test]
fn a_moved_page_keeps_its_pin_and_a_deleted_one_loses_it() {
    let env = with_pages(&["a.md", "b.md", "c.md"]);
    let config = env.config();
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();
    config
        .set_pins(notes, &strings(&["a.md", "b.md", "c.md"]))
        .unwrap();

    let moved = config
        .move_page(notes, "b.md", "done/b2.md", Author::User)
        .unwrap();
    let at = "2026-12-24T10:00:00".parse().unwrap();
    config.trash_page(notes, "a.md", at).unwrap();

    assert_eq!(
        (moved.from.as_str(), moved.written.path()),
        ("b.md", "done/b2.md")
    );
    assert_eq!(
        config.pins(notes).unwrap(),
        strings(&["done/b2.md", "c.md"])
    );
}

#[test]
fn a_pin_whose_page_went_outside_slate_is_not_listed() {
    let env = with_pages(&["a.md", "b.md"]);
    let config = env.config();
    let spaces = env.spaces();
    let notes = spaces.get(Some("notes")).unwrap();
    config.set_pins(notes, &strings(&["a.md", "b.md"])).unwrap();

    std::fs::remove_file(env.dir().join("a.md")).unwrap();

    assert_eq!(config.pins(notes).unwrap(), strings(&["b.md"]));
}

#[test]
fn pins_of_another_space_are_its_own() {
    let env = TempSpace::with(&["notes", "work"]);
    env.put_in("notes", "a.md", "# A\n");
    let config = env.config();
    let spaces = env.spaces();
    let (notes, work) = (
        spaces.get(Some("notes")).unwrap(),
        spaces.get(Some("work")).unwrap(),
    );

    // `a.md` is a Page in notes, not in work.
    let err = config.pin(work, "a.md").unwrap_err().to_string();
    config.pin(notes, "a.md").unwrap();

    assert_eq!(err, "no Page `a.md` in Space `work`");
    assert_eq!(config.pins(work).unwrap(), Vec::<String>::new());
}
