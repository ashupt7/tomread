//! Line oriented parser for the TOML subset used by key lookups.
//!
//! Tables are flattened into nested hash maps as they are read, so a
//! dotted key resolves through a chain of map lookups instead of a
//! second scan over the source text.

use std::collections::HashMap;

use crate::value::Value;

/// Error raised when a line cannot be interpreted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

impl ParseError {
    fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

/// Parse a document into a table value.
pub fn parse(input: &str) -> Result<Value, ParseError> {
    let mut root: HashMap<String, Value> = HashMap::new();
    let mut current: Vec<String> = Vec::new();

    for (offset, raw) in input.lines().enumerate() {
        let line_no = offset + 1;
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }

        if line.starts_with('[') {
            if !line.ends_with(']') {
                return Err(ParseError::new(line_no, "unterminated table header"));
            }
            let path = split_key(&line[1..line.len() - 1], line_no)?;
            table_at(&mut root, &path, line_no)?;
            current = path;
            continue;
        }

        let (key, value) = split_pair(line)
            .ok_or_else(|| ParseError::new(line_no, "expected key = value"))?;
        let mut path = current.clone();
        path.extend(split_key(key, line_no)?);
        let parsed = parse_value(value.trim(), line_no)?;
        insert_value(&mut root, &path, parsed, line_no)?;
    }

    Ok(Value::Table(root))
}

fn insert_value(
    root: &mut HashMap<String, Value>,
    path: &[String],
    value: Value,
    line: usize,
) -> Result<(), ParseError> {
    let (last, parents) = path
        .split_last()
        .ok_or_else(|| ParseError::new(line, "empty key"))?;
    let table = table_at(root, parents, line)?;
    if table.contains_key(last) {
        return Err(ParseError::new(line, format!("duplicate key {}", last)));
    }
    table.insert(last.clone(), value);
    Ok(())
}

fn table_at<'a>(
    root: &'a mut HashMap<String, Value>,
    path: &[String],
    line: usize,
) -> Result<&'a mut HashMap<String, Value>, ParseError> {
    if path.is_empty() {
        return Ok(root);
    }
    let head = &path[0];
    let entry = root
        .entry(head.clone())
        .or_insert_with(|| Value::Table(HashMap::new()));
    match entry {
        Value::Table(map) => table_at(map, &path[1..], line),
        _ => Err(ParseError::new(line, format!("{} is not a table", head))),
    }
}

fn strip_comment(line: &str) -> &str {
    let mut in_string = false;
    for (index, ch) in line.char_indices() {
        match ch {
            '"' => in_string = !in_string,
            '#' if !in_string => return &line[..index],
            _ => {}
        }
    }
    line
}

fn split_pair(line: &str) -> Option<(&str, &str)> {
    let mut in_string = false;
    for (index, ch) in line.char_indices() {
        match ch {
            '"' => in_string = !in_string,
            '=' if !in_string => return Some((&line[..index], &line[index + 1..])),
            _ => {}
        }
    }
    None
}

fn split_key(raw: &str, line: usize) -> Result<Vec<String>, ParseError> {
    let mut keys = Vec::new();
    for part in raw.split('.') {
        let trimmed = part.trim().trim_matches('"').trim();
        if trimmed.is_empty() {
            return Err(ParseError::new(line, "empty key segment"));
        }
        keys.push(trimmed.to_string());
    }
    Ok(keys)
}

fn parse_value(raw: &str, line: usize) -> Result<Value, ParseError> {
    let text = raw.trim();
    if text.is_empty() {
        return Err(ParseError::new(line, "missing value"));
    }
    if text.starts_with('"') {
        return parse_string(text, line).map(Value::String);
    }
    if text.starts_with('[') {
        return parse_array(text, line);
    }
    match text {
        "true" => return Ok(Value::Boolean(true)),
        "false" => return Ok(Value::Boolean(false)),
        _ => {}
    }
    let digits = text.replace('_', "");
    if let Ok(number) = digits.parse::<i64>() {
        return Ok(Value::Integer(number));
    }
    if let Ok(number) = digits.parse::<f64>() {
        return Ok(Value::Float(number));
    }
    if text.contains('-') || text.contains(':') {
        return Ok(Value::Datetime(text.to_string()));
    }
    Err(ParseError::new(line, format!("unsupported value {}", text)))
}

fn parse_string(text: &str, line: usize) -> Result<String, ParseError> {
    if text.len() < 2 || !text.ends_with('"') {
        return Err(ParseError::new(line, "unterminated string"));
    }
    let mut out = String::new();
    let mut chars = text[1..text.len() - 1].chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => return Err(ParseError::new(line, "trailing escape")),
        }
    }
    Ok(out)
}

fn parse_array(text: &str, line: usize) -> Result<Value, ParseError> {
    if !text.ends_with(']') {
        return Err(ParseError::new(line, "unterminated array"));
    }
    let mut items = Vec::new();
    for chunk in split_top_level(&text[1..text.len() - 1]) {
        let piece = chunk.trim();
        if piece.is_empty() {
            continue;
        }
        items.push(parse_value(piece, line)?);
    }
    Ok(Value::Array(items))
}

fn split_top_level(body: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut in_string = false;
    let mut start = 0usize;
    for (index, ch) in body.char_indices() {
        match ch {
            '"' => in_string = !in_string,
            '[' if !in_string => depth += 1,
            ']' if !in_string => depth -= 1,
            ',' if !in_string && depth == 0 => {
                parts.push(&body[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(&body[start..]);
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_dotted_keys() {
        let doc = parse("[package]\nname = \"tomread\"\n").unwrap();
        let path = vec!["package".to_string(), "name".to_string()];
        assert_eq!(
            doc.lookup(&path),
            Some(&Value::String("tomread".to_string()))
        );
    }

    #[test]
    fn keeps_comment_markers_in_strings() {
        let doc = parse("name = \"a#b\" # note\n").unwrap();
        let path = vec!["name".to_string()];
        assert_eq!(doc.lookup(&path), Some(&Value::String("a#b".to_string())));
    }

    #[test]
    fn parses_mixed_arrays() {
        let doc = parse("flags = [1, 2, true, \"x\"]\n").unwrap();
        match doc.lookup(&["flags".to_string()]) {
            Some(Value::Array(items)) => assert_eq!(items.len(), 4),
            other => panic!("unexpected {:?}", other),
        }
    }

    #[test]
    fn rejects_duplicate_keys() {
        let err = parse("a = 1\na = 2\n").unwrap_err();
        assert_eq!(err.line, 2);
    }

    #[test]
    fn tracks_offsets_for_dates() {
        let doc = parse("released = 1979-05-27\n").unwrap();
        let path = vec!["released".to_string()];
        assert_eq!(doc.lookup(&path).map(Value::kind), Some("datetime"));
    }
}
