//! Parsed TOML values and the dotted path lookup used by the CLI.

use std::collections::HashMap;

/// A single parsed TOML value.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    String(String),
    Integer(i64),
    Float(f64),
    Boolean(bool),
    Datetime(String),
    Array(Vec<Value>),
    Table(HashMap<String, Value>),
}

impl Value {
    /// Name of the TOML type as reported by the CLI.
    pub fn kind(&self) -> &'static str {
        match self {
            Value::String(_) => "string",
            Value::Integer(_) => "integer",
            Value::Float(_) => "float",
            Value::Boolean(_) => "boolean",
            Value::Datetime(_) => "datetime",
            Value::Array(_) => "array",
            Value::Table(_) => "table",
        }
    }

    /// Compact single line rendering used for terminal output.
    pub fn render(&self) -> String {
        match self {
            Value::String(text) => format!("\"{}\"", text),
            Value::Integer(number) => number.to_string(),
            Value::Float(number) => number.to_string(),
            Value::Boolean(flag) => flag.to_string(),
            Value::Datetime(stamp) => stamp.clone(),
            Value::Array(items) => {
                let parts: Vec<String> = items.iter().map(Value::render).collect();
                format!("[{}]", parts.join(", "))
            }
            Value::Table(map) => {
                let mut names: Vec<&String> = map.keys().collect();
                names.sort();
                let parts: Vec<String> = names
                    .iter()
                    .map(|name| format!("{} = {}", name, map[*name].render()))
                    .collect();
                format!("{{ {} }}", parts.join(", "))
            }
        }
    }

    /// Walk a dotted path through nested tables.
    pub fn lookup(&self, path: &[String]) -> Option<&Value> {
        let mut node = self;
        for key in path {
            match node {
                Value::Table(map) => node = map.get(key)?,
                _ => return None,
            }
        }
        Some(node)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(pairs: &[(&str, Value)]) -> Value {
        let mut map = HashMap::new();
        for (key, value) in pairs {
            map.insert(key.to_string(), value.clone());
        }
        Value::Table(map)
    }

    #[test]
    fn renders_scalars() {
        assert_eq!(Value::Integer(7).render(), "7");
        assert_eq!(Value::Boolean(false).render(), "false");
        assert_eq!(Value::String("x".to_string()).render(), "\"x\"");
    }

    #[test]
    fn renders_arrays_in_order() {
        let value = Value::Array(vec![Value::Integer(1), Value::Integer(2)]);
        assert_eq!(value.render(), "[1, 2]");
    }

    #[test]
    fn renders_tables_with_sorted_keys() {
        let value = table(&[("b", Value::Integer(2)), ("a", Value::Integer(1))]);
        assert_eq!(value.render(), "{ a = 1, b = 2 }");
    }

    #[test]
    fn lookup_stops_at_scalars() {
        let value = table(&[("a", Value::Integer(1))]);
        assert_eq!(value.lookup(&["a".to_string(), "b".to_string()]), None);
    }
}
