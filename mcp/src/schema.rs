//! The tool schemas slate sends, with only standard JSON Schema `format`s:
//! schemars marks integers `uint8`, `uint`, `int32` and the like, which
//! clients' validators warn about on every call. The bounds (`minimum`,
//! `maximum`) stay.

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::model::JsonObject;
use serde_json::Value;
use std::sync::Arc;

/// The `format`s JSON Schema 2020-12 defines.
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

/// Keywords whose value maps names to schemas (the names aren't keywords).
const SCHEMA_MAPS: [&str; 5] = [
    "properties",
    "patternProperties",
    "$defs",
    "definitions",
    "dependentSchemas",
];

/// Drops the non-standard `format`s from every tool's input and output
/// schema.
pub(crate) fn standard_formats<S>(mut router: ToolRouter<S>) -> ToolRouter<S> {
    for route in router.map.values_mut() {
        route.attr.input_schema = cleaned(&route.attr.input_schema);
        if let Some(output) = &route.attr.output_schema {
            route.attr.output_schema = Some(cleaned(output));
        }
    }
    router
}

fn cleaned(schema: &Arc<JsonObject>) -> Arc<JsonObject> {
    let mut schema = (**schema).clone();
    clean_schema(&mut schema);
    Arc::new(schema)
}

fn clean_schema(schema: &mut JsonObject) {
    if schema
        .get("format")
        .and_then(Value::as_str)
        .is_some_and(|format| !STANDARD_FORMATS.contains(&format))
    {
        schema.remove("format");
    }
    for (key, value) in schema.iter_mut() {
        if SCHEMA_MAPS.contains(&key.as_str()) {
            if let Value::Object(named) = value {
                named.values_mut().for_each(clean_value);
            }
        } else {
            clean_value(value);
        }
    }
}

fn clean_value(value: &mut Value) {
    match value {
        Value::Object(schema) => clean_schema(schema),
        Value::Array(items) => items.iter_mut().for_each(clean_value),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn clean(value: Value) -> Value {
        let Value::Object(mut schema) = value else {
            panic!("an object")
        };
        clean_schema(&mut schema);
        Value::Object(schema)
    }

    #[test]
    fn non_standard_formats_go_and_the_bounds_stay() {
        let schema = json!({
            "type": "object",
            "properties": {
                "priority": { "type": "integer", "format": "uint8", "minimum": 0, "maximum": 255 },
                "when": { "type": "string", "format": "date" },
                "format": { "type": "string" },
            },
            "$defs": { "Count": { "type": "integer", "format": "uint", "minimum": 0 } },
            "anyOf": [{ "type": "integer", "format": "int32" }],
        });

        assert_eq!(
            clean(schema),
            json!({
                "type": "object",
                "properties": {
                    "priority": { "type": "integer", "minimum": 0, "maximum": 255 },
                    "when": { "type": "string", "format": "date" },
                    "format": { "type": "string" },
                },
                "$defs": { "Count": { "type": "integer", "minimum": 0 } },
                "anyOf": [{ "type": "integer" }],
            })
        );
    }
}
