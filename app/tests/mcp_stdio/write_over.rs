//! `write` never replaces a text its agent hasn't seen: two sessions, the
//! user and a sync on one Page.

use serde_json::{Value, json};

use crate::support::*;

fn start(dirs: &Dirs) -> McpSession {
    McpSession::start(&dirs.config_dir, &dirs.home)
}

fn read(mcp: &mut McpSession, path: &str) -> Value {
    let result = mcp.call_tool("read", json!({ "path": path }));
    assert_eq!(result["isError"], false, "{result}");
    result
}

fn write(mcp: &mut McpSession, path: &str, text: &str) -> Value {
    mcp.call_tool("write", json!({ "path": path, "text": text }))
}

fn done(result: &Value) {
    assert_eq!(result["isError"], false, "{result}");
}

#[test]
fn of_two_sessions_on_one_page_the_second_is_told_what_the_first_changed() {
    let dirs = dirs();
    two_spaces(&dirs);
    put(&dirs, "notes/plan.md", "# Plan\n\nOne.\nTwo.\n");
    let (mut a, mut b) = (start(&dirs), start(&dirs));
    read(&mut a, "plan.md");
    read(&mut b, "plan.md");

    done(&write(&mut a, "plan.md", "# Plan\n\nOne, by A.\nTwo.\n"));
    let refused = write(&mut b, "plan.md", "# Plan\n\nOne.\nTwo, by B.\n");

    assert_eq!(
        error_text(&refused),
        "`plan.md` in Space `notes` changed since you last read it, so nothing was written. \
         What changed:\nline 3:\n- One.\n+ One, by A.\n\
         `read` it again, make your change to that text and write it, \
         or use `edit` to change only part of it."
    );
    assert_eq!(
        contents(&dirs, "notes/plan.md"),
        "# Plan\n\nOne, by A.\nTwo.\n"
    );
    // The same write again is no way round it; reading is.
    error_text(&write(&mut b, "plan.md", "# Plan\n\nOne.\nTwo, by B.\n"));
    read(&mut b, "plan.md");
    done(&write(
        &mut b,
        "plan.md",
        "# Plan\n\nOne, by A.\nTwo, by B.\n",
    ));
    assert_eq!(
        contents(&dirs, "notes/plan.md"),
        "# Plan\n\nOne, by A.\nTwo, by B.\n"
    );
}

#[test]
fn an_existing_page_the_session_never_read_is_not_replaced() {
    let dirs = dirs();
    two_spaces(&dirs);
    put(&dirs, "notes/idea.md", "# Idea\n");
    put(&dirs, "notes/empty.md", "\n");
    let mut mcp = start(&dirs);

    let refused = write(&mut mcp, "idea", "# Mine\n");

    assert_eq!(
        error_text(&refused),
        "`idea.md` in Space `notes` already exists and you haven't read it in this session, \
         so nothing was written. `read` it first, then write it, \
         or use `edit` to change only part of it."
    );
    assert_eq!(contents(&dirs, "notes/idea.md"), "# Idea\n");
    // A Page with nothing in it has nothing to lose.
    done(&write(&mut mcp, "empty.md", "# Filled\n"));
}

#[test]
fn a_session_writes_its_own_page_again_and_again() {
    let dirs = dirs();
    two_spaces(&dirs);
    let mut mcp = start(&dirs);

    done(&write(&mut mcp, "new.md", "# One\n"));
    done(&write(&mut mcp, "new.md", "# Two\n"));
    // slate adds a uid to it: still the session's own write.
    let uid = mcp.call_tool("resolve", json!({ "path": "new.md", "copy_link": true }));
    done(&write(&mut mcp, "new.md", "# Three\n"));
    done(&write(&mut mcp, "new.md", "# Four\n"));
    done(&mcp.call_tool(
        "create_from_template",
        json!({ "template": "ADR", "title": "Choice", "path": "adrs/" }),
    ));
    done(&write(&mut mcp, "adrs/Choice.md", "# Short\n"));

    let uid = uid["structuredContent"]["uid"].as_str().unwrap();
    assert_eq!(
        contents(&dirs, "notes/new.md"),
        format!("---\nuid: {uid}\n---\n# Four\n")
    );
}

#[test]
fn an_edit_lands_on_a_changed_page_but_does_not_make_the_change_known() {
    let dirs = dirs();
    two_spaces(&dirs);
    put(&dirs, "notes/todo.md", "- a\n- b\n");
    let mut mcp = start(&dirs);
    let edit = |mcp: &mut McpSession, old: &str, new: &str| {
        mcp.call_tool("edit", json!({ "path": "todo.md", "old": old, "new": new }))
    };
    read(&mut mcp, "todo.md");
    done(&edit(&mut mcp, "- a", "- a1"));
    done(&write(&mut mcp, "todo.md", "- a2\n- b\n"));

    put(&dirs, "notes/todo.md", "- a2\n- b\n- the user's\n");
    done(&edit(&mut mcp, "- b", "- b1"));
    let refused = write(&mut mcp, "todo.md", "- a2\n- b1\n");

    assert!(error_text(&refused).contains("+ - the user's"), "{refused}");
    assert_eq!(
        contents(&dirs, "notes/todo.md"),
        "- a2\n- b1\n- the user's\n"
    );
}

#[test]
fn a_page_is_the_same_by_path_uid_and_link_and_after_a_rename() {
    let dirs = dirs();
    two_spaces(&dirs);
    let text = "---\nuid: k3f9x2qa\n---\n# Spec\n";
    put(&dirs, "notes/spec.md", text);
    let mut mcp = start(&dirs);
    read(&mut mcp, "k3f9x2qa");
    done(&write(&mut mcp, "spec", "# Spec 2\n"));
    done(&write(
        &mut mcp,
        "slate://notes/page/k3f9x2qa",
        "# Spec 3\n",
    ));

    std::fs::rename(
        dirs.home.join("notes/spec.md"),
        dirs.home.join("notes/moved.md"),
    )
    .unwrap();

    let old_path = write(&mut mcp, "spec.md", "# Spec 4\n");
    assert_eq!(
        error_text(&old_path),
        "`spec.md` in Space `notes` was moved or deleted since you last read it, \
         so nothing was written. It is now `moved.md`: `read` and write that."
    );
    assert!(!dirs.home.join("notes/spec.md").exists());
    done(&write(&mut mcp, "k3f9x2qa", "# Spec 4\n"));
    assert_eq!(
        contents(&dirs, "notes/moved.md"),
        "---\nuid: k3f9x2qa\n---\n# Spec 4\n"
    );
}

#[test]
fn a_deleted_page_is_made_again_only_when_asked_twice() {
    let dirs = dirs();
    two_spaces(&dirs);
    put(&dirs, "notes/old.md", "# Old\n");
    let mut mcp = start(&dirs);
    read(&mut mcp, "old.md");
    std::fs::remove_file(dirs.home.join("notes/old.md")).unwrap();

    let refused = write(&mut mcp, "old.md", "# Old, again\n");

    assert_eq!(
        error_text(&refused),
        "`old.md` in Space `notes` was moved or deleted since you last read it, \
         so nothing was written. To make it again, write it once more."
    );
    done(&write(&mut mcp, "old.md", "# Old, again\n"));
    assert_eq!(contents(&dirs, "notes/old.md"), "# Old, again\n");
}

#[test]
fn line_endings_alone_are_no_change_but_a_change_on_a_crlf_page_is() {
    let dirs = dirs();
    two_spaces(&dirs);
    put(&dirs, "notes/win.md", "# Win\r\n\r\nOne.\r\n");
    let mut mcp = start(&dirs);
    read(&mut mcp, "win.md");
    put(&dirs, "notes/win.md", "# Win\n\nOne.\n");
    done(&write(&mut mcp, "win.md", "# Win\r\n\r\nTwo.\r\n"));

    put(&dirs, "notes/win.md", "# Win\r\n\r\nThree.\r\n");
    let refused = write(&mut mcp, "win.md", "# Win\r\n\r\nFour.\r\n");

    assert!(
        error_text(&refused).contains("line 3:\n- Two.\n+ Three.\n"),
        "{refused}"
    );
}
