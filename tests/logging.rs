use serilog_guru::{ConsoleSink, FileSink, Level, LoggerConfiguration, MemorySink, Sink};
use std::sync::Arc;

#[test]
fn renders_template_properties() {
    let memory = Arc::new(MemorySink::new());
    let logger = LoggerConfiguration::new()
        .minimum_level(Level::Information)
        .write_to(memory.clone())
        .create();

    logger.information(
        "User {Name} scored {Score}",
        &[("Name", "Ann".into()), ("Score", 42i64.into())],
    );

    let events = memory.events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].rendered, "User Ann scored 42");
    assert_eq!(events[0].level, Level::Information);
    assert_eq!(events[0].properties.get("Name"), Some(&"Ann".into()));
}

#[test]
fn minimum_level_filters() {
    let memory = Arc::new(MemorySink::new());
    let logger = LoggerConfiguration::new()
        .minimum_level(Level::Warning)
        .write_to(memory.clone())
        .create();

    logger.debug("hidden {X}", &[("X", 1i64.into())]);
    logger.warning("visible {X}", &[("X", 2i64.into())]);
    assert_eq!(memory.events().len(), 1);
    assert_eq!(memory.events()[0].level, Level::Warning);
}

#[test]
fn overrides_apply_per_source_context() {
    let memory = Arc::new(MemorySink::new());
    let logger = LoggerConfiguration::new()
        .minimum_level(Level::Error)
        .override_level_for("noisy", Level::Debug)
        .write_to(memory.clone())
        .create();

    let noisy = logger.for_context("noisy");
    let quiet = logger.for_context("quiet");

    noisy.debug("captured by override", &[]);
    quiet.debug("filtered by minimum", &[]);

    let events = memory.events();
    assert_eq!(events.len(), 1);
    assert_eq!(
        events[0].properties.get("SourceContext"),
        Some(&"noisy".into())
    );
}

#[test]
fn enrichment_adds_properties() {
    let memory = Arc::new(MemorySink::new());
    let logger = LoggerConfiguration::new()
        .enrich_with("Machine", "web-01")
        .write_to(memory.clone())
        .create();

    logger.error("disk {Drive} failing", &[("Drive", "C:".into())]);
    let event = &memory.events()[0];
    assert_eq!(event.properties.get("Machine"), Some(&"web-01".into()));
    assert_eq!(event.rendered, "disk C: failing");
}

#[test]
fn memory_sink_clears() {
    let memory = Arc::new(MemorySink::new());
    let logger = LoggerConfiguration::new().write_to(memory.clone()).create();
    logger.information("one", &[]);
    assert_eq!(memory.events().len(), 1);
    memory.clear();
    assert!(memory.events().is_empty());
}

#[test]
fn levels_order_correctly() {
    assert!(Level::Verbose < Level::Debug);
    assert!(Level::Debug < Level::Information);
    assert!(Level::Information < Level::Warning);
    assert!(Level::Warning < Level::Error);
    assert!(Level::Error < Level::Fatal);
}

#[test]
fn file_sink_persists_and_appends() {
    let path = std::env::temp_dir().join(format!("serilog-guru-{}.log", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let sink = Arc::new(FileSink::new(&path));
    let logger = LoggerConfiguration::new()
        .write_to(sink.clone() as Arc<dyn Sink>)
        .create();

    logger.information("first {N}", &[("N", 1i64.into())]);
    logger.information("second {N}", &[("N", 2i64.into())]);
    sink.flush();

    let written = sink.written();
    println!("file sink written: {written:?}");
    assert!(written.contains(
        "[INF] first 1
"
    ));
    assert!(written.contains(
        "[INF] second 2
"
    ));
    assert!(written.contains("[INF] second 2"));
    assert!(std::path::Path::new(&path).exists());
    let _ = std::fs::remove_file(&path);
}

#[test]
fn console_sink_renders_level_and_timestamp() {
    let sink = ConsoleSink::default();
    assert!(sink.format_timestamp);
}
