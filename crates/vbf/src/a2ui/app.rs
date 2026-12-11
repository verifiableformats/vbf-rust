//! The parts of the app pack: texts, images, icons, media, buttons, lists, containers and fields bound to the state of
//! a screen.
//!
//! Each function draws one part as the component `cid`, the id [`Draw::child`] chose for it.

use serde_json::{Map, Value, json};

use super::{Draw, DrawError, Surface, as_written, button, design, event, path, text};
use crate::file::Part;

/// A text, as it is written or as its expression computes it.
pub(super) fn text_part(
    draw: &Draw<'_>,
    surface: &mut Surface,
    part: Part<'_>,
    cid: &str,
) -> Result<(), DrawError> {
    match part.get("value") {
        Some(value) => {
            let words = as_written(&words(draw, &draw.value(part, value)?));
            surface.part_data(part.id(), "text", json!(words));
            surface.add(text(cid, path(&format!("/parts/{}/text", part.id()))));
        }
        None => surface.add(text(cid, as_written(part.text("text").unwrap_or_default()))),
    }
    Ok(())
}

/// A picture, from the address its expression computes.
pub(super) fn image(
    draw: &Draw<'_>,
    surface: &mut Surface,
    part: Part<'_>,
    cid: &str,
) -> Result<(), DrawError> {
    let url = draw.value(part, part.get("src").unwrap_or(&Value::Null))?;
    surface.part_data(part.id(), "url", url);
    let mut component = json!({
        "id": cid,
        "component": "Image",
        "url": path(&format!("/parts/{}/url", part.id())),
    });
    if let Some(alt) = part.text("alt") {
        component["description"] = json!(alt);
    }
    surface.add(component);
    Ok(())
}

/// A button that sends its part, so the runtime runs the action of `on`. With `enabled`, a check on the button
/// turns it off while the expression does not hold.
pub(super) fn action_button(
    draw: &Draw<'_>,
    surface: &mut Surface,
    part: Part<'_>,
    cid: &str,
) -> Result<(), DrawError> {
    let id = part.id();
    button(
        surface,
        cid,
        part.text("label").unwrap_or_default(),
        event(id, json!({})),
        false,
    );
    if part.get("enabled").is_some() {
        surface.part_data(id, "enabled", json!(draw.holds(part, "enabled")?));
        let component = surface
            .components
            .iter_mut()
            .find(|component| component["id"] == cid);
        if let Some(component) = component {
            component["@checks"] = json!([{ "condition": path(&format!("/parts/{id}/enabled")) }]);
        }
    }
    Ok(())
}

/// A list of the records of an entity, each row showing the fields of `show`.
pub(super) fn list(draw: &Draw<'_>, surface: &mut Surface, part: Part<'_>, cid: &str) {
    let id = part.id();
    let fields = part.texts("show");
    let row = format!("{cid}Row");
    let row_fields = format!("{row}Fields");
    surface.add(json!({
        "id": cid,
        "component": "List",
        "children": { "path": format!("/parts/{id}/rows"), "componentId": row },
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
                row.insert(
                    field.into(),
                    Value::String(as_written(&record_words(draw, source, record, field))),
                );
            }
            Value::Object(row)
        })
        .collect();
    surface.part_data(id, "rows", Value::Array(rows));
}

/// A row, a column or a card of other parts. A card in A2UI holds one child, so its parts sit in a column.
pub(super) fn container(
    draw: &Draw<'_>,
    surface: &mut Surface,
    part: Part<'_>,
    cid: &str,
) -> Result<(), DrawError> {
    let mut children = Vec::new();
    for child in part.texts("children") {
        children.push(draw.child(surface, child)?);
    }
    match part.kind() {
        "app:Card" => {
            let body = format!("{cid}Body");
            surface.add(json!({ "id": cid, "component": "Card", "child": body }));
            surface.add(json!({ "id": body, "component": "Column", "children": children }));
        }
        kind => {
            let component = if kind == "app:Row" { "Row" } else { "Column" };
            surface.add(json!({ "id": cid, "component": component, "children": children }));
        }
    }
    Ok(())
}

/// An icon of the A2UI set, labelled for who cannot see it when the part has a label.
pub(super) fn icon(surface: &mut Surface, part: Part<'_>, cid: &str) {
    let mut component =
        json!({ "id": cid, "component": "Icon", "name": part.text("name").unwrap_or_default() });
    if let Some(label) = part.text("label") {
        component["@accessibility"] = json!({ "label": label });
    }
    surface.add(component);
}

/// A line between parts, across or down.
pub(super) fn divider(surface: &mut Surface, part: Part<'_>, cid: &str) {
    let axis = part.text("axis").unwrap_or("horizontal");
    surface.add(json!({ "id": cid, "component": "Divider", "axis": axis }));
}

/// A slider bound to a number of the screen's state. With `enabled`, a check turns it off while the expression does
/// not hold, as on a button.
pub(super) fn slider(
    draw: &Draw<'_>,
    surface: &mut Surface,
    part: Part<'_>,
    cid: &str,
) -> Result<(), DrawError> {
    let id = part.id();
    let name = part
        .text("bind")
        .unwrap_or_default()
        .trim_start_matches('/');
    let mut component = json!({
        "id": cid,
        "component": "Slider",
        "label": part.text("label").unwrap_or_default(),
        "min": part.get("min").cloned().unwrap_or(json!(0)),
        "max": part.get("max").cloned().unwrap_or(json!(0)),
        "value": path(&format!("/state/{name}")),
    });
    if let Some(steps) = part.get("steps") {
        component["steps"] = steps.clone();
    }
    if part.get("enabled").is_some() {
        surface.part_data(id, "enabled", json!(draw.holds(part, "enabled")?));
        component["@checks"] = json!([{ "condition": path(&format!("/parts/{id}/enabled")) }]);
    }
    surface.add(component);
    Ok(())
}

/// A video or a sound, from the address its expression computes, and a video's poster from its own.
pub(super) fn media(
    draw: &Draw<'_>,
    surface: &mut Surface,
    part: Part<'_>,
    cid: &str,
) -> Result<(), DrawError> {
    let id = part.id();
    let url = draw.value(part, part.get("src").unwrap_or(&Value::Null))?;
    surface.part_data(id, "url", url);
    let mut component = json!({ "id": cid, "url": path(&format!("/parts/{id}/url")) });
    if part.kind() == "app:Video" {
        component["component"] = json!("Video");
        if let Some(poster) = part.get("poster") {
            surface.part_data(id, "poster", draw.value(part, poster)?);
            component["posterUrl"] = path(&format!("/parts/{id}/poster"));
        }
    } else {
        component["component"] = json!("AudioPlayer");
        component["description"] = json!(part.text("description").unwrap_or_default());
    }
    surface.add(component);
    Ok(())
}

/// A modal: a button with its label opens it, and its parts sit in a column. The renderer opens it; the button's
/// event changes nothing.
pub(super) fn modal(
    draw: &Draw<'_>,
    surface: &mut Surface,
    part: Part<'_>,
    cid: &str,
) -> Result<(), DrawError> {
    let trigger = format!("{cid}Trigger");
    let content = format!("{cid}Content");
    let mut children = Vec::new();
    for child in part.texts("children") {
        children.push(draw.child(surface, child)?);
    }
    surface.add(json!({ "id": cid, "component": "Modal", "trigger": trigger, "content": content }));
    button(
        surface,
        &trigger,
        part.text("label").unwrap_or_default(),
        event(part.id(), json!({})),
        false,
    );
    surface.style(&trigger, design::kind(draw.file, "app:Button"));
    surface.add(json!({ "id": content, "component": "Column", "children": children }));
    Ok(())
}

/// Tabs, each showing one part.
pub(super) fn tabs(
    draw: &Draw<'_>,
    surface: &mut Surface,
    part: Part<'_>,
    cid: &str,
) -> Result<(), DrawError> {
    let mut tabs = Vec::new();
    for tab in part
        .get("tabs")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
    {
        let child = draw.child(
            surface,
            tab.get("child").and_then(Value::as_str).unwrap_or_default(),
        )?;
        tabs.push(
            json!({ "title": tab.get("title").cloned().unwrap_or_default(), "child": child }),
        );
    }
    surface.add(json!({ "id": cid, "component": "Tabs", "tabs": tabs }));
    Ok(())
}

/// A field bound to a value of the state of the screen, with its checks.
///
/// Texts, dates, check boxes and choices of many are bound to the state itself. A choice of one keeps its value in
/// `/views/<part>/value` as a list of none or one, which is what an A2UI choice picker holds, and a number field
/// keeps the text a person types in `/views/<part>/value`: the runtime turns both back into the state.
/// A field whose `enabled` does not hold shows its value as words instead.
pub(super) fn field(
    draw: &Draw<'_>,
    surface: &mut Surface,
    part: Part<'_>,
    cid: &str,
) -> Result<(), DrawError> {
    let id = part.id();
    let name = part
        .text("bind")
        .unwrap_or_default()
        .trim_start_matches('/');
    let value = draw.state.get(name).cloned().unwrap_or(Value::Null);
    let label = part.text("label").unwrap_or_default();
    let (field_id, words_id) = if part.get("enabled").is_some() {
        let enabled = draw.holds(part, "enabled")?;
        let field_id = format!("{cid}Field");
        let words_id = format!("{cid}Words");
        surface.part_data(
            id,
            "editable",
            if enabled { json!([{}]) } else { json!([]) },
        );
        surface.part_data(id, "locked", if enabled { json!([]) } else { json!([{}]) });
        surface.add(json!({ "id": cid, "component": "Column", "children": [format!("{cid}Editable"), format!("{cid}Locked")] }));
        surface.add(json!({ "id": format!("{cid}Editable"), "component": "Column",
                            "children": { "path": format!("/parts/{id}/editable"), "componentId": field_id } }));
        surface.add(json!({ "id": format!("{cid}Locked"), "component": "Column",
                            "children": { "path": format!("/parts/{id}/locked"), "componentId": words_id } }));
        (field_id, Some(words_id))
    } else {
        (cid.to_owned(), None)
    };
    let mut component = input(draw, surface, part, &field_id, &value);
    checks(draw, surface, part, &mut component)?;
    surface.add(component);
    if let Some(words_id) = words_id {
        let shown = match part.kind() {
            "app:Choice" => chosen_labels(draw, part, &value),
            _ => words(draw, &value),
        };
        surface.part_data(
            id,
            "words",
            json!(format!("**{}**: {}", as_written(label), as_written(&shown))),
        );
        surface.add(text(&words_id, path(&format!("/parts/{id}/words"))));
    }
    Ok(())
}

/// The A2UI component of a field, bound to its value.
fn input(
    draw: &Draw<'_>,
    surface: &mut Surface,
    part: Part<'_>,
    field_id: &str,
    value: &Value,
) -> Value {
    let id = part.id();
    let name = part
        .text("bind")
        .unwrap_or_default()
        .trim_start_matches('/');
    let label = part.text("label").unwrap_or_default();
    let bound = path(&format!("/state/{name}"));
    match part.kind() {
        "app:TextField" => {
            let number = part.text("input") == Some("number");
            let variant = match part.text("input") {
                Some("long") => Some("longText"),
                Some("number") => Some("number"),
                _ => None,
            };
            let mut component = json!({ "id": field_id, "component": "TextField", "label": label });
            if number {
                let typed = match value {
                    Value::Number(number) => number.to_string(),
                    _ => String::new(),
                };
                surface.view_data(id, "value", json!(typed));
                component["value"] = path(&format!("/views/{id}/value"));
            } else {
                component["value"] = bound;
            }
            if let Some(variant) = variant {
                component["variant"] = json!(variant);
            }
            component
        }
        "app:CheckBox" => {
            json!({ "id": field_id, "component": "CheckBox", "label": label, "value": bound })
        }
        "app:DateField" => {
            let time = part.get("time") == Some(&Value::Bool(true));
            json!({ "id": field_id, "component": "DateTimeInput", "label": label, "value": bound,
                    "enableDate": true, "enableTime": time })
        }
        _ => {
            let multiple = part.get("multiple") == Some(&Value::Bool(true));
            let mut component = json!({
                "id": field_id,
                "component": "ChoicePicker",
                "label": label,
                "variant": if multiple { "multipleSelection" } else { "mutuallyExclusive" },
                "options": options(draw, part),
            });
            if multiple {
                component["value"] = bound;
            } else {
                let chosen = match value {
                    Value::String(text) if !text.is_empty() => json!([text]),
                    _ => json!([]),
                };
                surface.view_data(id, "value", chosen);
                component["value"] = path(&format!("/views/{id}/value"));
            }
            component
        }
    }
}

/// The checks of a field: each held or not now, at `/parts/<part>/checks/<index>`, and shown by the renderer.
fn checks(
    draw: &Draw<'_>,
    surface: &mut Surface,
    part: Part<'_>,
    component: &mut Value,
) -> Result<(), DrawError> {
    let id = part.id();
    let checks = part
        .get("check")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    if !checks.is_empty() {
        let mut held = Vec::new();
        let mut rules = Vec::new();
        for (index, check) in checks.iter().enumerate() {
            let holds =
                draw.scope
                    .holds(check.get("must"))
                    .map_err(|says| DrawError::Expression {
                        part: id.to_owned(),
                        says,
                    })?;
            held.push(Value::Bool(holds));
            rules.push(json!({
                "condition": path(&format!("/parts/{id}/checks/{index}")),
                "message": check.get("says").cloned().unwrap_or_default(),
            }));
        }
        surface.part_data(id, "checks", Value::Array(held));
        component["@checks"] = Value::Array(rules);
    }
    Ok(())
}

/// The options of a choice: as written, or one per record of its source, labelled by the field of `show`.
fn options(draw: &Draw<'_>, part: Part<'_>) -> Vec<Value> {
    if let Some(options) = part.get("options").and_then(Value::as_array) {
        return options
            .iter()
            .map(|option| {
                json!({ "label": option.get("label").cloned().unwrap_or_default(),
                                  "value": option.get("value").cloned().unwrap_or_default() })
            })
            .collect();
    }
    let show = part.text("show").unwrap_or("id");
    let source = part.text("source").unwrap_or_default();
    draw.records(source)
        .iter()
        .map(|record| {
            json!({ "label": record_words(draw, source, record, show),
                    "value": record.get("id").cloned().unwrap_or_default() })
        })
        .collect()
}

/// The labels of the options a value of a choice holds.
fn chosen_labels(draw: &Draw<'_>, part: Part<'_>, value: &Value) -> String {
    let options = options(draw, part);
    let label = |chosen: &Value| {
        options
            .iter()
            .find(|option| &option["value"] == chosen)
            .map_or_else(
                || words(draw, chosen),
                |option| words(draw, &option["label"]),
            )
    };
    match value {
        Value::Array(values) => values.iter().map(label).collect::<Vec<_>>().join(", "),
        Value::String(text) if text.is_empty() => String::new(),
        other => label(other),
    }
}

/// A value as words a person reads: a date as the place writes it, a list joined with commas.
pub(super) fn words(draw: &Draw<'_>, value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => draw.locale().date(text).unwrap_or_else(|| text.clone()),
        Value::Array(items) => items
            .iter()
            .map(|item| words(draw, item))
            .collect::<Vec<_>>()
            .join(", "),
        other => other.to_string(),
    }
}

/// A field of a record of an entity as words, or nothing when the record does not have it. A field the entity links
/// to another entity shows the record it points to by its name; a field with labels shows the label of its value.
pub(super) fn record_words(draw: &Draw<'_>, entity: &str, record: &Value, field: &str) -> String {
    let Some(value) = record.get(field) else {
        return String::new();
    };
    let declared = &draw.file.as_value()["data"][entity];
    if let Some(target) = declared["links"][field].as_str() {
        let name = draw
            .records(target)
            .iter()
            .find(|linked| linked.get("id") == Some(value))
            .and_then(|linked| {
                ["name", "title", "label"]
                    .iter()
                    .find_map(|name| linked.get(*name).and_then(Value::as_str))
            });
        if let Some(name) = name {
            return name.to_owned();
        }
    }
    let labels = &declared["labels"][field];
    let label = |value: &Value| {
        value
            .as_str()
            .and_then(|code| labels[code].as_str())
            .map_or_else(|| words(draw, value), str::to_owned)
    };
    match value {
        Value::Array(values) => values.iter().map(label).collect::<Vec<_>>().join(", "),
        other => label(other),
    }
}
