# serilog-guru

**Serilog-style structured logging for Rust** — log events with message templates and named properties, six levels, per-source-context minimum-level overrides, property enrichment, and console/file/memory sinks. Zero dependencies.

The behavior follows Serilog: `{Name}` placeholders in message templates are replaced by property values, properties that do not appear in the template are still attached to the event, `{{` and `}}` escape literal braces, and the console sink appends unmatched properties as key-value pairs after the message.

For services and tools in Rust that want Serilog's structured-logging mental model without the C++ runtime.

## Install

```toml
[dependencies]
serilog-guru = "0.1"
```

The crate has no dependencies.

## Usage

```rust
use serilog_guru::{Level, Logger, LoggerConfiguration, MemorySink};

let memory = std::sync::Arc::new(MemorySink::new());
let logger = LoggerConfiguration::new()
    .minimum_level(Level::Information)
    .enrich_with("Machine", "web-01")
    .write_to(memory.clone())
    .create();

logger.information("User {Name} scored {Score}", &[
    ("Name", "Ann".into()),
    ("Score", 42i64.into()),
]);

let event = &memory.events()[0];
assert_eq!(event.rendered, "User Ann scored 42");
assert_eq!(event.properties.get("Machine"), Some(&"web-01".into()));
```

The builder exposes `minimum_level`, `override_level_for` (per `SourceContext` minimums), `write_to` (any number of sinks) and `enrich_with` (properties attached to every event). `logger.for_context("api")` returns a scoped logger whose events carry `SourceContext`.

## Levels and templates

`verbose`/`debug`/`information`/`warning`/`error`/`fatal` map to the Serilog level ladder. Templates support `{Name}` placeholders, `{{`/`}}` escapes, and unmatched placeholders stay in the text — so you can see exactly what was missing. Properties not referenced by the template are still recorded on the event (structured logging core).

## Sinks

- **ConsoleSink** — prints `[INF] message` lines, with unmatched properties appended as `Name=Value`; errors can go to stderr.
- **FileSink** — appends to a path, with `truncate()` for fresh runs and `flush()` for persistence.
- **MemorySink** — keeps `LogEvent`s in memory for inspection (`events()`, `clear()`).

Implement the `Sink` trait (`emit`, optional `flush`) to add your own.

## What is verified

| Layer      | Fixture                                    | Compared                            |
| ---------- | ------------------------------------------ | ----------------------------------- |
| Templates  | rendering, escapes, unknown placeholders   | exact rendered text                 |
| Filtering  | minimum levels, per-context overrides      | which events reach sinks            |
| Enrichment | context-wide properties                    | presence on events                  |
| Sinks      | console format, file persistence, memory   | written lines and recorded events   |

## Differences from Serilog

- **No async pipeline or rolling files.** File sink appends to a single path.
- **JSON/compact formatters are out of scope** — events expose `rendered` plus a property map for custom sinks.
- **No destructuring operator (`{@...}`).** Properties are scalar strings, numbers and booleans.

## License

MIT OR Apache-2.0

Independent implementation inspired by Serilog; not affiliated with Serilog contributors.
