# tomread

Reads a TOML document and reports the value behind a dotted key together
with its TOML type. Tables and dotted keys are indexed into nested hash
maps while the source is scanned, so each lookup is a short chain of map
reads rather than a second pass over the file.

```
cargo run -- Cargo.toml package.name
```

One line is printed per requested key:

```
package.name = "tomread" (string)
```

Keys that do not resolve print `<missing>` and set exit status 1. A
document that cannot be parsed reports the offending line and also exits
with status 1; usage errors exit with status 2.
