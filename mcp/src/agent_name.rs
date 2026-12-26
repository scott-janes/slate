//! The name presence and Authors give the connected agent.

/// The agent's name: the one slate started (`SLATE_AGENT`), else the
/// client's own name (from `initialize` or the request's `_meta`) made
/// friendly, else `unknown-agent`.
pub(crate) fn agent_name(started: Option<&str>, client: Option<&str>) -> String {
    match given(started).or(given(client)) {
        Some(name) => friendly(name).to_string(),
        None => "unknown-agent".to_string(),
    }
}

fn given(name: Option<&str>) -> Option<&str> {
    name.map(str::trim).filter(|name| !name.is_empty())
}

/// Known client names as people say them.
fn friendly(name: &str) -> &str {
    match name {
        "claude-code" | "claude-ai" => "claude",
        name => name,
    }
}

#[cfg(test)]
mod tests {
    use super::agent_name;

    #[test]
    fn the_agent_slate_started_comes_first() {
        assert_eq!(
            agent_name(Some("opencode"), Some("claude-code")),
            "opencode"
        );
    }

    #[test]
    fn then_the_clients_name_made_friendly() {
        assert_eq!(agent_name(None, Some("claude-code")), "claude");
        assert_eq!(agent_name(Some(" "), Some("cursor")), "cursor");
    }

    #[test]
    fn else_an_unknown_agent() {
        assert_eq!(agent_name(None, Some("")), "unknown-agent");
        assert_eq!(agent_name(None, None), "unknown-agent");
    }
}
