//! The parts of the app pack: texts, images, icons, media, buttons, lists, containers and fields bound to the state of
//! a screen.
//!
//! Each function draws one part as the component `cid`, the id [`Draw::child`] chose for it.

use std::cmp::Ordering;

use serde_json::{Map, Value, json};

use super::{
    Draw, DrawError, Surface, as_written, button, component_id, design, event, path, text,
};
use crate::file::{File, Part};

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

/// A button that sends its part, so the runtime runs the action of `on`. Its face is its words, fixed (`label`) or
/// computed (`value`), with an `icon` before them, or the icon alone (`label_hidden`) with the words kept for
/// assistive technology. With `enabled`, a check on the button turns it off while the expression does not hold.
pub(super) fn action_button(
    draw: &Draw<'_>,
    surface: &mut Surface,
    part: Part<'_>,
    cid: &str,
) -> Result<(), DrawError> {
    let id = part.id();
    let label: Value = match part.get("value") {
        Some(value) => {
            let words = as_written(&words(draw, &draw.value(part, value)?));
            surface.part_data(id, "label", json!(words));
            path(&format!("/parts/{id}/label"))
        }
        None => json!(as_written(part.text("label").unwrap_or_default())),
    };
    let icon = part.get("icon").map(glyph);
    let hidden = part.get("label_hidden") == Some(&Value::Bool(true));
    let label_id = format!("{cid}Label");
    let icon_id = format!("{cid}Icon");
    let child = match (&icon, hidden) {
        (Some(_), true) => icon_id.clone(),
        (Some(_), false) => format!("{cid}Face"),
        (None, _) => label_id.clone(),
    };
    let mut component =
        json!({ "id": cid, "component": "Button", "child": child, "action": event(id, json!({})) });
    match part.text("variant") {
        Some("primary") => component["variant"] = json!("primary"),
        Some("plain") => component["variant"] = json!("borderless"),
        _ => {}
    }
    if hidden && icon.is_some() {
        component["@accessibility"] = json!({ "label": label });
    }
    if part.get("enabled").is_some() {
        surface.part_data(id, "enabled", json!(draw.holds(part, "enabled")?));
        component["@checks"] = json!([{ "condition": path(&format!("/parts/{id}/enabled")) }]);
    }
    surface.add(component);
    if let Some(icon) = icon {
        if !hidden {
            surface.add(json!({ "id": child, "component": "Row", "children": [icon_id, label_id], "align": "center" }));
            surface.add(text(&label_id, label));
        }
        surface.add(json!({ "id": icon_id, "component": "Icon", "name": icon }));
    } else {
        surface.add(text(&label_id, label));
    }
    Ok(())
}

/// The A2UI name of an icon: a name of the set as it is, or a path as the basic catalog's `svgPath`.
fn glyph(value: &Value) -> Value {
    match value.get("path") {
        Some(path) => json!({ "svgPath": path }),
        None => value.clone(),
    }
}

/// A list of the records of an entity: each row shows the fields of `show`, or is the part `template` drawn for its
/// record. Only the records `filter` keeps are shown, ordered by `sort` and cut to `limit`; with `empty`, its words
/// show while no record is left.
///
/// A2UI repeats one component for every row, binding paths without a leading `/` to the row. So the template is
/// drawn once for each record, into a surface of its own whose `parts` become that row's data, and its components,
/// the same for every row, bind to the row: `parts/<part>/...`. Its events carry the row's `record`.
pub(super) fn list(
    draw: &Draw<'_>,
    surface: &mut Surface,
    part: Part<'_>,
    cid: &str,
) -> Result<(), DrawError> {
    let id = part.id();
    let source = part.text("source").unwrap_or_default();
    let mut records = shown(draw, part, source)?;
    let empty = part.text("empty");
    let rows_cid = if empty.is_some() {
        format!("{cid}Rows")
    } else {
        cid.to_owned()
    };
    let row = format!("{cid}Row");
    let selects = part.get("on_select").is_some();
    let template = part.text("template");
    let repeated = match template {
        Some(template) if !selects => component_id(template),
        _ => row.clone(),
    };
    if let Some(words) = empty {
        let empty_cid = format!("{cid}Empty");
        // The column only holds the rows and the empty words, so a renderer that reads it lays both out in the
        // list's place.
        surface.add(json!({
            "id": cid,
            "component": "Column",
            "children": [rows_cid, empty_cid],
            "@metadata": { "extensions": { "vbf_visible": true } },
        }));
        surface.add(json!({
            "id": rows_cid,
            "component": "List",
            "children": { "path": format!("/parts/{id}/rows"), "componentId": repeated },
        }));
        surface.add(json!({
            "id": empty_cid,
            "component": "Column",
            "children": { "path": format!("/parts/{id}/empty"), "componentId": format!("{empty_cid}Text") },
            "@metadata": { "extensions": { "vbf_visible": true } },
        }));
        surface.add(text(&format!("{empty_cid}Text"), as_written(words)));
        let none = if records.is_empty() {
            json!([{}])
        } else {
            json!([])
        };
        surface.part_data(id, "empty", none);
    } else {
        surface.add(json!({
            "id": rows_cid,
            "component": "List",
            "children": { "path": format!("/parts/{id}/rows"), "componentId": repeated },
        }));
    }
    let rows = match template {
        Some(template) => {
            let drawn = template_rows(draw, surface, template, &mut records)?;
            if selects {
                surface.add(json!({
                    "id": row,
                    "component": "Button",
                    "child": drawn,
                    "variant": "borderless",
                    "action": event(id, json!({ "record": path("id") })),
                }));
            }
            Value::Array(
                records
                    .iter()
                    .map(|record| record.row.clone())
                    .collect::<Vec<_>>(),
            )
        }
        None => field_rows(draw, surface, part, &row, source, &records),
    };
    surface.part_data(id, "rows", rows);
    let styles = draw.styles(surface, part)?;
    surface.style(&rows_cid, styles);
    Ok(())
}

/// A record a list shows, and the data of its row once it is drawn.
struct Shown<'a> {
    record: &'a Value,
    row: Value,
}

/// The records of the entity a list shows: those `filter` keeps, ordered by `sort` and cut to `limit`.
fn shown<'a>(draw: &Draw<'a>, part: Part<'_>, source: &str) -> Result<Vec<Shown<'a>>, DrawError> {
    let mut records = Vec::new();
    for record in draw.records(source) {
        if part.get("filter").is_none() || draw.for_item(Some(record)).holds(part, "filter")? {
            records.push(record);
        }
    }
    if let Some(sort) = part.get("sort") {
        let by = sort.get("by").and_then(Value::as_str).unwrap_or_default();
        let descending = sort.get("order").and_then(Value::as_str) == Some("descending");
        records.sort_by(|a, b| {
            let order = compare(a.get(by), b.get(by));
            if descending { order.reverse() } else { order }
        });
    }
    if let Some(limit) = part
        .get("limit")
        .and_then(Value::as_u64)
        .and_then(|limit| usize::try_from(limit).ok())
    {
        records.truncate(limit);
    }
    Ok(records
        .into_iter()
        .map(|record| Shown {
            record,
            row: Value::Null,
        })
        .collect())
}

/// The order of two values of a field: numbers by size, texts and booleans in their order, and a record without the
/// field after one with it.
fn compare(a: Option<&Value>, b: Option<&Value>) -> Ordering {
    match (a, b) {
        (Some(Value::Number(a)), Some(Value::Number(b))) => a
            .as_f64()
            .partial_cmp(&b.as_f64())
            .unwrap_or(Ordering::Equal),
        (Some(Value::String(a)), Some(Value::String(b))) => a.cmp(b),
        (Some(Value::Bool(a)), Some(Value::Bool(b))) => a.cmp(b),
        (Some(Value::Null) | None, Some(Value::Null) | None) => Ordering::Equal,
        (Some(Value::Null) | None, Some(_)) => Ordering::Greater,
        (Some(_), Some(Value::Null) | None) => Ordering::Less,
        _ => Ordering::Equal,
    }
}

/// Rows that show fields of their record, each a card, or a button when the list has `on_select`.
fn field_rows(
    draw: &Draw<'_>,
    surface: &mut Surface,
    part: Part<'_>,
    row: &str,
    source: &str,
    records: &[Shown<'_>],
) -> Value {
    let fields = part.texts("show");
    let row_fields = format!("{row}Fields");
    if part.get("on_select").is_some() {
        surface.add(json!({
            "id": row,
            "component": "Button",
            "child": row_fields,
            "variant": "borderless",
            "action": event(part.id(), json!({ "record": path("id") })),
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
    Value::Array(
        records
            .iter()
            .map(|shown| {
                let mut row = Map::new();
                row.insert(
                    "id".into(),
                    shown.record.get("id").cloned().unwrap_or(Value::Null),
                );
                for &field in &fields {
                    row.insert(
                        field.into(),
                        Value::String(as_written(&record_words(draw, source, shown.record, field))),
                    );
                }
                Value::Object(row)
            })
            .collect(),
    )
}

/// Draws the template of a list for each record, filling in the data of each row, and adds its components once,
/// bound to the row. Gives the id of the component that draws the template.
fn template_rows(
    draw: &Draw<'_>,
    surface: &mut Surface,
    template: &str,
    records: &mut [Shown<'_>],
) -> Result<String, DrawError> {
    let mut components = None;
    let mut drawn = component_id(template);
    for shown in records.iter_mut() {
        let mut row = Surface::default();
        drawn = draw
            .for_item(Some(shown.record))
            .child(&mut row, template)?;
        let id = shown.record.get("id").cloned().unwrap_or(Value::Null);
        let mut parts = row.data.remove("parts").unwrap_or_else(|| json!({}));
        carry_row(draw.file, template, &id, &mut parts);
        shown.row = json!({ "id": id, "parts": parts });
        components.get_or_insert(row.components);
    }
    let components = if let Some(components) = components {
        components
    } else {
        let mut row = Surface::default();
        drawn = draw.for_item(None).child(&mut row, template)?;
        row.components
    };
    // The template's own component first, so a renderer meets each parent before its children.
    let (own, inside): (Vec<Value>, Vec<Value>) = components
        .into_iter()
        .partition(|component| component["id"] == drawn.as_str());
    for mut component in own.into_iter().chain(inside) {
        bind_to_row(&mut component);
        if let Some(context) = component
            .pointer_mut("/action/event/context")
            .and_then(Value::as_object_mut)
        {
            context.entry("record").or_insert_with(|| path("id"));
        }
        surface.add(component);
    }
    Ok(drawn)
}

/// Gives the one entry of each `show` list in a row what the parts inside it read: the row's record `id` and their
/// own `parts`. A part shown on a condition repeats over that list, and A2UI reads the paths inside it from the entry,
/// so without them a part inside would lose its row. Inner lists are filled first, so outer ones carry them.
fn carry_row(file: &File, template: &str, id: &Value, parts: &mut Value) {
    let Some(map) = parts.as_object() else {
        return;
    };
    // Each part of the row with the parts that hold it, up to the template.
    let holders: Vec<(String, Vec<String>)> = map
        .keys()
        .map(|part| {
            let mut chain = vec![part.clone()];
            let mut at = part.clone();
            // A file the verifier accepted holds no loop of parts; the bound keeps a file it did not check from one.
            for _ in 0..map.len() {
                if at == template {
                    break;
                }
                match file.holder(&at) {
                    Some(holder) => at = holder.id().to_owned(),
                    None => break,
                }
                chain.push(at.clone());
            }
            (part.clone(), chain)
        })
        .collect();
    let mut shown: Vec<(usize, String)> = holders
        .iter()
        .filter(|(part, _)| {
            map[part.as_str()]
                .get("show")
                .and_then(Value::as_array)
                .is_some_and(|show| !show.is_empty())
        })
        .map(|(part, chain)| (chain.len(), part.clone()))
        .collect();
    // The deepest first, so an outer entry carries the inner entries already filled.
    shown.sort_by_key(|(depth, _)| std::cmp::Reverse(*depth));
    for (_, part) in shown {
        let mut carried = Map::new();
        for (other, chain) in &holders {
            if chain.contains(&part) {
                let mut data = parts[other.as_str()].clone();
                if *other == part {
                    if let Some(own) = data.as_object_mut() {
                        own.remove("show");
                    }
                }
                carried.insert(other.clone(), data);
            }
        }
        parts[part.as_str()]["show"] = json!([{ "id": id, "parts": carried }]);
    }
}

/// Makes the paths of a component that point at what its parts show point at the row it is repeated for.
fn bind_to_row(value: &mut Value) {
    match value {
        Value::Object(object) => {
            for (key, value) in object.iter_mut() {
                match value {
                    Value::String(at)
                        if (key == "@path" || key == "path") && at.starts_with("/parts/") =>
                    {
                        at.remove(0);
                    }
                    _ => bind_to_row(value),
                }
            }
        }
        Value::Array(values) => values.iter_mut().for_each(bind_to_row),
        _ => {}
    }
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

/// An icon of the A2UI set or drawn as a path, labelled for who cannot see it when the part has a label.
pub(super) fn icon(surface: &mut Surface, part: Part<'_>, cid: &str) {
    let name = part.get("name").map_or_else(|| json!(""), glyph);
    let mut component = json!({ "id": cid, "component": "Icon", "name": name });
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
            if let Some(placeholder) = part.text("placeholder") {
                component["placeholder"] = json!(placeholder);
            }
            // The label stays for assistive technology; a renderer that reads the extension hides it from view.
            if part.get("label_hidden") == Some(&Value::Bool(true)) {
                component["@metadata"] = json!({ "extensions": { "vbf_label_hidden": true } });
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
