//! Harpoon pins: up to four Pages per Space, kept beside the config (never
//! in the Space). Through slate-core's public API, on temp dirs only.

mod support;

use support::TempSpace;

fn strings(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|p| p.to_string()).collect()
}

#[test]
fn a_space_has_no_pins_until_one_is_pinned() {
    let env = TempSpace::new();

    assert_eq!(env.config().pins("notes").unwrap(), Vec::<String>::new());
}

#[test]
fn pins_append_in_order_and_a_page_is_pinned_once() {
    let env = TempSpace::new();
    let config = env.config();

    config.pin("notes", "plans/v1/plan.md").unwrap();
    config.pin("notes", "todo.md").unwrap();
    let pins = config.pin("notes", "plans/v1/plan.md").unwrap();

    assert_eq!(pins, strings(&["plans/v1/plan.md", "todo.md"]));
    assert_eq!(config.pins("notes").unwrap(), pins);
}

#[test]
fn a_fifth_pin_is_refused_and_changes_nothing() {
    let env = TempSpace::new();
    let config = env.config();
    for page in ["a.md", "b.md", "c.md", "d.md"] {
        config.pin("notes", page).unwrap();
    }

    let err = config.pin("notes", "e.md").unwrap_err().to_string();

    assert!(err.contains("4 pins"), "{err}");
    assert_eq!(
        config.pins("notes").unwrap(),
        strings(&["a.md", "b.md", "c.md", "d.md"])
    );
}

#[test]
fn pins_are_kept_per_space_beside_the_config_not_in_the_space() {
    let env = TempSpace::with(&["notes", "work"]);
    let config = env.config();

    config.pin("notes", "a.md").unwrap();
    config.pin("work", "w.md").unwrap();

    assert_eq!(config.pins("notes").unwrap(), strings(&["a.md"]));
    assert_eq!(config.pins("work").unwrap(), strings(&["w.md"]));
    let file = std::fs::read_to_string(env.config_dir().join("pins.toml")).unwrap();
    assert!(file.contains("notes = [\"a.md\"]"), "{file}");
    let in_space: Vec<_> = std::fs::read_dir(env.dir()).unwrap().collect();
    assert!(in_space.is_empty(), "the Space folder was written to");
}

#[test]
fn set_pins_reorders_and_removes() {
    let env = TempSpace::new();
    let config = env.config();
    for page in ["a.md", "b.md", "c.md"] {
        config.pin("notes", page).unwrap();
    }

    let pins = config
        .set_pins("notes", &strings(&["c.md", "a.md"]))
        .unwrap();

    assert_eq!(pins, strings(&["c.md", "a.md"]));
    assert_eq!(config.pins("notes").unwrap(), pins);
}

#[test]
fn set_pins_refuses_a_page_twice_or_more_than_four() {
    let env = TempSpace::new();
    let config = env.config();
    config.pin("notes", "a.md").unwrap();

    let twice = config
        .set_pins("notes", &strings(&["b.md", "b.md"]))
        .unwrap_err();
    let five = config
        .set_pins("notes", &strings(&["1.md", "2.md", "3.md", "4.md", "5.md"]))
        .unwrap_err();

    assert!(twice.to_string().contains("b.md"), "{twice}");
    assert!(five.to_string().contains("4 pins"), "{five}");
    assert_eq!(config.pins("notes").unwrap(), strings(&["a.md"]));
}
