//! The parts of the app pack: texts, buttons and lists.

use serde_json::{Map, Value, json};

use super::{Draw, Surface, button, component_id, event, path, text};
use crate::file::Part;

/// A text, as it is written.
pub(super) fn plain_text(surface: &mut Surface, part: Part<'_>) {
    surface.add(text(
        &component_id(part.id()),
        part.text("text").unwrap_or_default(),
    ));
}

/// A button that sends its part, so the runtime runs the action of `on`.
pub(super) fn action_button(surface: &mut Surface, part: Part<'_>) {
    let id = part.id();
    button(
        surface,
        &component_id(id),
        part.text("label").unwrap_or_default(),
        event(id, json!({})),
        false,
    );
}

/// A list of the records of an entity, each row showing the fields of `show`.
pub(super) fn list(draw: &Draw<'_>, surface: &mut Surface, part: Part<'_>) {
    let id = part.id();
    let fields = part.texts("show");
    let cid = component_id(id);
    let row = format!("{cid}Row");
    let row_fields = format!("{row}Fields");
    surface.add(json!({
        "id": cid,
        "component": "List",
        "children": { "path": format!("/{id}/rows"), "componentId": row },
    }));
    if part.get("on_select").is_some() {
        surface.add(json!({
            "id": row,
            "component": "Button",
            "child": row_fields,
            "variant": "borderless",
            "action": event(id, json!({ "record": path("id") })),
        }));
    } else {
        surface.add(json!({ "id": row, "component": "Card", "child": row_fields }));
    }
    let children: Vec<String> = fields
        .iter()
        .map(|field| format!("{row}_{field}"))
        .collect();
    surface.add(json!({ "id": row_fields, "component": "Column", "children": children }));
    for field in &fields {
        surface.add(text(&format!("{row}_{field}"), path(field)));
    }
    let source = part.text("source").unwrap_or_default();
    let rows: Vec<Value> = draw
        .records(source)
        .iter()
        .map(|record| {
            let mut row = Map::new();
            row.insert(
                "id".into(),
                record.get("id").cloned().unwrap_or(Value::Null),
            );
            for &field in &fields {
                row.insert(field.into(), Value::String(words(record.get(field))));
            }
            Value::Object(row)
        })
        .collect();
    surface.data(id, json!({ "rows": rows }));
}

/// A field of a record as words a row shows.
fn words(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| words(Some(item)))
            .collect::<Vec<_>>()
            .join(", "),
        Some(other) => other.to_string(),
    }
}
