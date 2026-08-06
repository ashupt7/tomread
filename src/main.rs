mod parser;
mod value;

use std::env;
use std::fs;
use std::process::ExitCode;

const USAGE: &str = "usage: tomread <file.toml> <dotted.key> [dotted.key ...]";

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let file = match args.next() {
        Some(path) => path,
        None => {
            eprintln!("{}", USAGE);
            return ExitCode::from(2);
        }
    };
    let keys: Vec<String> = args.collect();
    if keys.is_empty() {
        eprintln!("{}", USAGE);
        return ExitCode::from(2);
    }

    let source = match fs::read_to_string(&file) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("cannot read {}: {}", file, err);
            return ExitCode::from(1);
        }
    };

    let document = match parser::parse(&source) {
        Ok(value) => value,
        Err(err) => {
            eprintln!("parse error: {}", err);
            return ExitCode::from(1);
        }
    };

    let mut status = ExitCode::SUCCESS;
    for key in &keys {
        let path: Vec<String> = key.split('.').map(str::to_string).collect();
        match document.lookup(&path) {
            Some(found) => println!("{} = {} ({})", key, found.render(), found.kind()),
            None => {
                println!("{} = <missing>", key);
                status = ExitCode::from(1);
            }
        }
    }

    status
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::Value;

    fn sample() -> Value {
        parser::parse("title = \"demo\"\n[owner]\nname = \"ana\"\n").unwrap()
    }

    #[test]
    fn reports_scalar_type() {
        let doc = sample();
        let path = vec!["title".to_string()];
        let found = doc.lookup(&path).unwrap();
        assert_eq!(found.kind(), "string");
        assert_eq!(found.render(), "\"demo\"");
    }

    #[test]
    fn reports_nested_type() {
        let doc = sample();
        let path = vec!["owner".to_string(), "name".to_string()];
        assert_eq!(doc.lookup(&path).unwrap().kind(), "string");
    }
}
