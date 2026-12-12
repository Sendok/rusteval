use crate::ConfigError;
use serde_json::{Map, Number, Value};
use yaml_rust2::{
    Yaml, YamlLoader,
    parser::{Event, Parser},
};

pub const CONFIG_LIMIT: usize = 1_048_576;

/// Inspect parser events before YAML loading so alias expansion never happens.
pub fn parse_config_value(source: &str) -> Result<Value, ConfigError> {
    if source.len() > CONFIG_LIMIT {
        return Err(ConfigError::new("", "configuration exceeds 1 MiB"));
    }
    let mut parser = Parser::new_from_str(source);
    let mut depth = 0;
    let mut documents = 0;
    loop {
        let (event, _) = parser.next_token().map_err(|error| {
            ConfigError::new(
                "",
                format!("invalid YAML at line {}", error.marker().line()),
            )
        })?;
        match event {
            Event::StreamEnd => break,
            Event::DocumentStart => {
                documents += 1;
                if documents > 1 {
                    return Err(ConfigError::new("", "expected one YAML document"));
                }
            }
            Event::Alias(_) => return Err(ConfigError::new("", "YAML aliases are disabled")),
            Event::Scalar(_, _, anchor, tag) => check_annotation(anchor, tag.is_some())?,
            Event::MappingStart(anchor, tag) | Event::SequenceStart(anchor, tag) => {
                check_annotation(anchor, tag.is_some())?;
                depth += 1;
                if depth > 64 {
                    return Err(ConfigError::new(
                        "",
                        "configuration nesting exceeds 64 levels",
                    ));
                }
            }
            Event::MappingEnd | Event::SequenceEnd => depth -= 1,
            _ => {}
        }
    }
    let mut documents = YamlLoader::load_from_str(source).map_err(|error| {
        ConfigError::new(
            "",
            format!(
                "invalid YAML or duplicate key at line {}",
                error.marker().line()
            ),
        )
    })?;
    let document = documents
        .pop()
        .ok_or_else(|| ConfigError::new("", "expected one YAML document"))?;
    to_json(document)
}

fn check_annotation(anchor: usize, tagged: bool) -> Result<(), ConfigError> {
    if anchor != 0 || tagged {
        return Err(ConfigError::new("", "YAML anchors and tags are disabled"));
    }
    Ok(())
}

fn to_json(yaml: Yaml) -> Result<Value, ConfigError> {
    match yaml {
        Yaml::Null => Ok(Value::Null),
        Yaml::Boolean(value) => Ok(Value::Bool(value)),
        Yaml::Integer(value) => Ok(Value::Number(value.into())),
        Yaml::Real(value) => {
            let real = value
                .parse::<f64>()
                .map_err(|_| ConfigError::new("", "invalid number"))?;
            // JSON Schema treats integral decimals as integers. Only convert where
            // integer-to-binary64 conversion is exact.
            if real.abs() <= (1_u64 << 53) as f64 && real.fract() == 0.0 {
                return Ok(Value::Number((real as i64).into()));
            }
            Number::from_f64(real)
                .map(Value::Number)
                .ok_or_else(|| ConfigError::new("", "number must be finite"))
        }
        Yaml::String(value) => Ok(Value::String(value)),
        Yaml::Array(items) => items
            .into_iter()
            .map(to_json)
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array),
        Yaml::Hash(items) => {
            let mut result = Map::new();
            for (key, value) in items {
                let Yaml::String(key) = key else {
                    return Err(ConfigError::new("", "mapping keys must be strings"));
                };
                result.insert(key, to_json(value)?);
            }
            Ok(Value::Object(result))
        }
        _ => Err(ConfigError::new(
            "",
            "expected a JSON-compatible YAML value",
        )),
    }
}
