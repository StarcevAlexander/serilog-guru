use crate::event::{Level, LogEvent, PropertyValue, render_template};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;

pub trait Sink: Send + Sync {
    fn emit(&self, event: &LogEvent);
    fn flush(&self) {}
}

#[derive(Clone)]
pub struct ConsoleSink {
    pub use_stderr_for_error: bool,
    pub format_timestamp: bool,
}

impl Default for ConsoleSink {
    fn default() -> Self {
        Self {
            use_stderr_for_error: false,
            format_timestamp: true,
        }
    }
}

impl Sink for ConsoleSink {
    fn emit(&self, event: &LogEvent) {
        let mut line = format!("[{}]", event.level.as_str());
        if self.format_timestamp {
            let seconds = (event.timestamp_unix_ms / 1000) as u64;
            line.push_str(&format!(" [{seconds}]"));
        }
        line.push(' ');
        line.push_str(&event.rendered);
        for (name, value) in &event.properties {
            if !event.template.contains(&format!("{{{name}}}")) {
                line.push_str(&format!(" {name}={}", value.to_display()));
            }
        }
        line.push('\n');
        if self.use_stderr_for_error && matches!(event.level, Level::Error | Level::Fatal) {
            eprint!("{line}");
        } else {
            print!("{line}");
        }
    }
}

#[derive(Clone)]
pub struct FileSink {
    path: Arc<PathBuf>,
    contents: Arc<Mutex<String>>,
    append: bool,
}

impl FileSink {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: Arc::new(path.into()),
            contents: Arc::new(Mutex::new(String::new())),
            append: true,
        }
    }

    pub fn truncate(mut self) -> Self {
        self.append = false;
        self
    }

    pub fn written(&self) -> String {
        self.contents
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    fn persist(&self, path: &PathBuf, text: &str) {
        let _ = fs::write(path, text);
    }
}

impl Sink for FileSink {
    fn emit(&self, event: &LogEvent) {
        let Ok(mut contents) = self.contents.lock() else {
            return;
        };
        let line = format!("[{}] {}\n", event.level.as_str(), event.rendered);
        if self.append {
            contents.push_str(&line);
        } else {
            *contents = line.clone();
        }
        self.persist(&self.path, &contents);
    }

    fn flush(&self) {
        let contents = self
            .contents
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default();
        self.persist(&self.path, &contents);
    }
}

#[derive(Default)]
pub struct MemorySink {
    events: Mutex<Vec<LogEvent>>,
}

impl Clone for MemorySink {
    fn clone(&self) -> Self {
        Self {
            events: Mutex::new(
                self.events
                    .lock()
                    .map(|guard| guard.clone())
                    .unwrap_or_default(),
            ),
        }
    }
}

impl MemorySink {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn events(&self) -> Vec<LogEvent> {
        self.events
            .lock()
            .map(|guard| (*guard).clone())
            .unwrap_or_default()
    }

    pub fn clear(&self) {
        if let Ok(mut guard) = self.events.lock() {
            guard.clear();
        }
    }
}

impl Sink for MemorySink {
    fn emit(&self, event: &LogEvent) {
        if let Ok(mut guard) = self.events.lock() {
            guard.push(event.clone());
        }
    }
}

pub struct Logger {
    minimum_level: Level,
    overrides: BTreeMap<String, Level>,
    sinks: Vec<std::sync::Arc<dyn Sink>>,
    enrichments: BTreeMap<String, PropertyValue>,
    source_context: Option<String>,
}

pub struct LoggerConfiguration {
    minimum_level: Level,
    overrides: BTreeMap<String, Level>,
    sinks: Vec<std::sync::Arc<dyn Sink>>,
    enrichments: BTreeMap<String, PropertyValue>,
}

impl Default for LoggerConfiguration {
    fn default() -> Self {
        Self {
            minimum_level: Level::Information,
            overrides: BTreeMap::new(),
            sinks: Vec::new(),
            enrichments: BTreeMap::new(),
        }
    }
}

impl LoggerConfiguration {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn minimum_level(mut self, level: Level) -> Self {
        self.minimum_level = level;
        self
    }

    pub fn override_level_for(mut self, source_context: impl Into<String>, level: Level) -> Self {
        self.overrides.insert(source_context.into(), level);
        self
    }

    pub fn write_to(mut self, sink: std::sync::Arc<dyn Sink>) -> Self {
        self.sinks.push(sink);
        self
    }

    pub fn enrich_with(mut self, name: impl Into<String>, value: impl Into<PropertyValue>) -> Self {
        self.enrichments.insert(name.into(), value.into());
        self
    }

    pub fn create(self) -> Logger {
        Logger {
            minimum_level: self.minimum_level,
            overrides: self.overrides,
            sinks: self.sinks,
            enrichments: self.enrichments,
            source_context: None,
        }
    }
}

impl Logger {
    pub fn for_context(&self, source_context: impl Into<String>) -> Logger {
        Logger {
            minimum_level: self.minimum_level,
            overrides: self.overrides.clone(),
            sinks: self.sinks.clone(),
            enrichments: self.enrichments.clone(),
            source_context: Some(source_context.into()),
        }
    }

    pub fn enabled(&self, level: Level, source_context: Option<&str>) -> bool {
        let minimum = match source_context.and_then(|context| self.overrides.get(context)) {
            Some(override_level) => *override_level,
            None => self.minimum_level,
        };
        level >= minimum
    }

    fn write(&self, level: Level, template: &str, values: &[(&str, PropertyValue)]) {
        if !self.enabled(level, self.source_context.as_deref()) {
            return;
        }
        let mut properties: BTreeMap<String, PropertyValue> = values
            .iter()
            .map(|(name, value)| ((*name).to_string(), value.clone()))
            .collect();
        for (name, value) in &self.enrichments {
            properties.insert(name.clone(), value.clone());
        }
        if let Some(context) = &self.source_context {
            properties
                .entry(String::from("SourceContext"))
                .or_insert_with(|| PropertyValue::Str(context.clone()));
        }
        let rendered = render_template(template, &properties);
        let event = LogEvent {
            level,
            rendered,
            template: template.to_string(),
            properties,
            timestamp_unix_ms: now_unix_ms(),
        };
        for sink in &self.sinks {
            sink.emit(&event);
        }
    }

    pub fn verbose(&self, template: &str, values: &[(&str, PropertyValue)]) {
        self.write(Level::Verbose, template, values);
    }

    pub fn debug(&self, template: &str, values: &[(&str, PropertyValue)]) {
        self.write(Level::Debug, template, values);
    }

    pub fn information(&self, template: &str, values: &[(&str, PropertyValue)]) {
        self.write(Level::Information, template, values);
    }

    pub fn warning(&self, template: &str, values: &[(&str, PropertyValue)]) {
        self.write(Level::Warning, template, values);
    }

    pub fn error(&self, template: &str, values: &[(&str, PropertyValue)]) {
        self.write(Level::Error, template, values);
    }

    pub fn fatal(&self, template: &str, values: &[(&str, PropertyValue)]) {
        self.write(Level::Fatal, template, values);
    }
}

fn now_unix_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0)
}

pub fn prop(value: impl Into<PropertyValue>) -> PropertyValue {
    value.into()
}
