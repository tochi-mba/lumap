---
id: widget-source-kind-key-clash
title: A show with a room widget may not save and load: two 'kind' keys in its source
status: open
priority: 2
area: ambient
files: []
depends: []
added: 2026-12-14
---
Found while writing the lumap render Photo frame test (it builds its project in code to stay clear of this). SourceKind is #[serde(tag = "kind")] and Source flattens it, while SourceKind::Widget(WidgetConfig) carries its own 'kind' field (WidgetKind). serde's internally tagged serializer writes the tag and then every field of the struct, so a widget source should come out as kind = "widget" and kind = "photo_frame" in the same [[sources]] table, which TOML refuses as a duplicate key on load. No test saves and reloads a project holding a SourceKind::Widget (widget.rs only round-trips a bare WidgetConfig), so it has never been checked. First write that test in crates/lumap-core/src/project/tests.rs (demo_project plus a Source with SourceKind::Widget(WidgetConfig::preset(WidgetKind::PhotoFrame)), to_toml then from_toml, assert equal). If it fails: serialize WidgetConfig's kind as 'widget' (#[serde(rename = "widget", alias = "kind")]), check the phone remote and the companion do not read the field by name, and decide whether old files need a migrate arm (they could never have been written, so likely not). Done: the round-trip test passes.
