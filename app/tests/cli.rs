use std::process::Command;

#[test]
fn slate_without_arguments_says_the_app_is_not_built_yet_and_exits_cleanly() {
    let output = Command::new(env!("CARGO_BIN_EXE_slate"))
        .output()
        .expect("run slate");

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("slate mcp"), "stdout was: {stdout}");
}

#[test]
fn slate_with_an_unknown_command_fails_and_shows_usage() {
    let output = Command::new(env!("CARGO_BIN_EXE_slate"))
        .arg("bogus")
        .output()
        .expect("run slate");

    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("unknown command: bogus"),
        "stderr was: {stderr}"
    );
    assert!(stderr.contains("slate mcp"), "stderr was: {stderr}");
}
