//! The tool schemas slate sends use only standard JSON Schema `format`s, so
//! a client's validator has nothing to warn about.

use serde_json::{Value, json};

use crate::support::*;

const STANDARD_FORMATS: [&str; 19] = [
    "date-time",
    "date",
    "time",
    "duration",
    "email",
    "idn-email",
    "hostname",
    "idn-hostname",
    "ipv4",
    "ipv6",
    "uri",
    "uri-reference",
    "iri",
    "iri-reference",
    "uuid",
    "uri-template",
    "json-pointer",
    "relative-json-pointer",
    "regex",
];

/// Every string `format` keyword in `schema`, with its path.
fn formats(schema: &Value, path: &str, out: &mut Vec<String>) {
    match schema {
        Value::Object(map) => {
            for (key, value) in map {
                let at = format!("{path}/{key}");
                match (key.as_str(), value) {
                    ("format", Value::String(format)) => out.push(format!("{at} = {format}")),
                    _ => formats(value, &at, out),
                }
            }
        }
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                formats(item, &format!("{path}/{i}"), out);
            }
        }
        _ => {}
    }
}

#[test]
fn every_tool_schema_uses_only_standard_formats() {
    let dirs = dirs();
    two_spaces(&dirs);
    let mut mcp = McpSession::start(&dirs.config_dir, &dirs.home);

    let response = mcp.request("tools/list", json!({}));

    let tools = response["result"]["tools"].as_array().expect("tools");
    assert!(tools.len() > 10, "{response}");
    let mut found = Vec::new();
    for tool in tools {
        let name = tool["name"].as_str().unwrap();
        formats(&tool["inputSchema"], &format!("{name}/input"), &mut found);
        formats(&tool["outputSchema"], &format!("{name}/output"), &mut found);
    }
    let odd: Vec<_> = found
        .iter()
        .filter(|f| {
            !STANDARD_FORMATS
                .iter()
                .any(|s| f.ends_with(&format!(" = {s}")))
        })
        .collect();
    assert!(odd.is_empty(), "non-standard formats: {odd:#?}");
    assert!(
        tools
            .iter()
            .any(|t| t["inputSchema"].to_string().contains("\"minimum\":0")),
        "the bounds stay"
    );
}
