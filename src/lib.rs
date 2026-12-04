#![deny(missing_docs)]

//! Serilog-style structured logging: message templates with named
//! properties, levels with per-source overrides, sinks (console, file,
//! memory) and enrichments. Zero dependencies.

/// Levels, property values and log events.
pub mod event;
/// Sinks, the logger and its configuration builder.
pub mod logger;

pub use event::{Level, LogEvent, PropertyValue, extract_properties, render_template};
pub use logger::{ConsoleSink, FileSink, Logger, LoggerConfiguration, MemorySink, Sink, prop};
