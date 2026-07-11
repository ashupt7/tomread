# tomread

Reads a TOML document and reports the value behind a dotted key together
with its TOML type.

```
cargo run -- Cargo.toml package.name
```

Keys that do not resolve print `<missing>` and set exit status 1.
