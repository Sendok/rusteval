use jsonschema::{PatternOptions, Retrieve, Uri, Validator};
use rusteval_domain::ConfigError;
use serde_json::Value;

const DIALECT: &str = "https://json-schema.org/draft/2020-12/schema";
const EXPANSION_LIMIT: usize = 512;

struct DenyRetrieval;

impl Retrieve for DenyRetrieval {
    fn retrieve(&self, _: &Uri<String>) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        Err("external schema retrieval is disabled".into())
    }
}

pub fn compile(schema: &Value, field: &str) -> Result<Validator, ConfigError> {
    let mut remaining = EXPANSION_LIMIT;
    if !inspect(schema, schema, 0, &mut remaining) {
        return Err(ConfigError::new(
            field,
            "unsupported or oversized inline schema; use Draft 2020-12 and bounded local JSON Pointer references",
        ));
    }
    jsonschema::draft202012::options()
        .with_retriever(DenyRetrieval)
        .with_pattern_options(
            PatternOptions::regex()
                .size_limit(512 * 1024)
                .dfa_size_limit(512 * 1024),
        )
        .build(schema)
        .map_err(|_| ConfigError::new(field, "invalid Draft 2020-12 schema"))
}

/// Walk schema-valued keywords only. Instance-valued keywords such as const and enum
/// may contain the same property names without changing schema resolution.
fn inspect(root: &Value, schema: &Value, depth: usize, remaining: &mut usize) -> bool {
    if depth > 32 || *remaining == 0 {
        return false;
    }
    *remaining -= 1;
    let Some(keywords) = schema.as_object() else {
        return schema.is_boolean();
    };
    for (keyword, value) in keywords {
        let valid = match keyword.as_str() {
            "$schema" => value.as_str() == Some(DIALECT),
            "$id" | "$dynamicRef" | "$recursiveRef" | "$vocabulary" => false,
            "$ref" => value
                .as_str()
                .and_then(|reference| reference.strip_prefix('#'))
                .filter(|pointer| pointer.starts_with('/') && !pointer.contains('%'))
                .and_then(|pointer| root.pointer(pointer))
                .is_some_and(|target| inspect(root, target, depth + 1, remaining)),
            "pattern" => value.as_str().is_some_and(|pattern| pattern.len() <= 4096),
            "$defs" | "definitions" | "properties" | "patternProperties" | "dependentSchemas" => {
                value.as_object().is_some_and(|children| {
                    children.iter().all(|(name, child)| {
                        (keyword != "patternProperties" || name.len() <= 4096)
                            && inspect(root, child, depth + 1, remaining)
                    })
                })
            }
            "allOf" | "anyOf" | "oneOf" | "prefixItems" => {
                value.as_array().is_some_and(|children| {
                    children
                        .iter()
                        .all(|child| inspect(root, child, depth + 1, remaining))
                })
            }
            "not"
            | "if"
            | "then"
            | "else"
            | "items"
            | "contains"
            | "propertyNames"
            | "additionalProperties"
            | "unevaluatedItems"
            | "unevaluatedProperties"
            | "contentSchema" => inspect(root, value, depth + 1, remaining),
            _ => true,
        };
        if !valid {
            return false;
        }
    }
    true
}
