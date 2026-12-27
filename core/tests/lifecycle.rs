//! A Page's type and stage as WRITE's header pills set them
//! (`docs/space-format/cards.md`, "Status and stage"): the type from
//! plan/spec/ticket/note, the stage from the type's lifecycle, each
//! writing only its own line, through slate-core's public API on temp dirs.

mod support;

use slate_core::lifecycle::{LifecycleError, PAGE_TYPES, stages_of};
use slate_core::pages::Author;
use support::TempSpace;

const PLAN: &str = "---\ntype: plan\nstatus: awaiting-you\nstage: draft\ncreated: 2026-12-20\n---\n# Plan\n\nBody.\n";

#[test]
fn the_types_and_each_types_lifecycle() {
    assert_eq!(PAGE_TYPES, ["plan", "spec", "ticket", "note"]);
    assert_eq!(
        stages_of("plan"),
        ["draft", "grilling", "grilled", "specced"]
    );
    assert_eq!(stages_of("spec"), ["draft", "ready"]);
    assert!(stages_of("ticket").is_empty());
    assert!(stages_of("note").is_empty());
}

#[test]
fn set_stage_writes_only_the_stage_line() {
    let env = TempSpace::new();
    env.put("plans/a/plan.md", PLAN);
    let notes = env.spaces().get(None).unwrap().clone();

    let written = notes
        .set_stage("plans/a/plan.md", "grilled", Author::User)
        .unwrap();

    assert_eq!(written.path(), "plans/a/plan.md");
    assert_eq!(
        env.contents("plans/a/plan.md"),
        "---\ntype: plan\nstatus: awaiting-you\nstage: grilled\ncreated: 2026-12-20\n---\n# Plan\n\nBody.\n"
    );
}

#[test]
fn set_stage_adds_the_line_when_there_is_none() {
    let env = TempSpace::new();
    env.put(
        "specs/s.md",
        "---\ntype: spec\nstatus: awaiting-you\n---\n# S\n",
    );
    let notes = env.spaces().get(None).unwrap().clone();

    notes
        .set_stage("specs/s.md", "ready", Author::User)
        .unwrap();

    assert_eq!(
        env.contents("specs/s.md"),
        "---\ntype: spec\nstatus: awaiting-you\nstage: ready\n---\n# S\n"
    );
}

#[test]
fn set_stage_refuses_a_stage_outside_the_types_lifecycle() {
    let env = TempSpace::new();
    env.put("plans/a/plan.md", PLAN);
    env.put("t.md", "---\ntype: ticket\nstatus: todo\n---\n# T\n");
    let notes = env.spaces().get(None).unwrap().clone();

    let err = notes
        .set_stage("plans/a/plan.md", "ready", Author::User)
        .unwrap_err();
    assert!(matches!(err, LifecycleError::BadStage { .. }));
    assert_eq!(
        err.to_string(),
        "`ready` isn't a plan's stage: a plan's are draft, grilling, grilled, specced"
    );
    let err = notes.set_stage("t.md", "draft", Author::User).unwrap_err();
    assert_eq!(err.to_string(), "a ticket has no stages");
    assert_eq!(env.contents("plans/a/plan.md"), PLAN);
}

#[test]
fn set_type_writes_only_the_type_line() {
    let env = TempSpace::new();
    env.put("plans/a/plan.md", PLAN);
    env.put("notes/n.md", "# Just a note\n");
    let notes = env.spaces().get(None).unwrap().clone();

    notes
        .set_type("plans/a/plan.md", "note", Author::User)
        .unwrap();
    notes.set_type("notes/n.md", "spec", Author::User).unwrap();

    assert_eq!(
        env.contents("plans/a/plan.md"),
        "---\ntype: note\nstatus: awaiting-you\nstage: draft\ncreated: 2026-12-20\n---\n# Plan\n\nBody.\n"
    );
    assert_eq!(
        env.contents("notes/n.md"),
        "---\ntype: spec\n---\n# Just a note\n"
    );
}

#[test]
fn set_type_refuses_another_type() {
    let env = TempSpace::new();
    env.put("plans/a/plan.md", PLAN);
    let notes = env.spaces().get(None).unwrap().clone();

    let err = notes
        .set_type("plans/a/plan.md", "adr", Author::User)
        .unwrap_err();

    assert_eq!(
        err.to_string(),
        "`adr` isn't a type the header sets: plan, spec, ticket or note"
    );
    assert_eq!(env.contents("plans/a/plan.md"), PLAN);
}

#[test]
fn a_plan_md_without_a_type_is_a_plan() {
    let env = TempSpace::new();
    env.put("plans/b/plan.md", "# B\n");
    let notes = env.spaces().get(None).unwrap().clone();

    notes
        .set_stage("plans/b/plan.md", "grilling", Author::User)
        .unwrap();

    assert_eq!(
        env.contents("plans/b/plan.md"),
        "---\nstage: grilling\n---\n# B\n"
    );
}

#[test]
fn set_stage_refuses_a_page_with_no_type_and_a_missing_page() {
    let env = TempSpace::new();
    env.put("loose.md", "# Loose\n");
    let notes = env.spaces().get(None).unwrap().clone();

    let err = notes
        .set_stage("loose.md", "draft", Author::User)
        .unwrap_err();
    assert_eq!(
        err.to_string(),
        "`loose.md` says no type: set its type first"
    );
    let err = notes
        .set_stage("gone.md", "draft", Author::User)
        .unwrap_err();
    assert!(matches!(err, LifecycleError::Page(_)));
    let err = notes.set_type("gone.md", "plan", Author::User).unwrap_err();
    assert!(matches!(err, LifecycleError::Page(_)));
}
