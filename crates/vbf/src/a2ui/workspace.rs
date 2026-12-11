//! The parts of the workspace pack: numbers, tables, boards and calendars of records, drawn with the basic catalog
//! alone, so every A2UI renderer shows them.
//!
//! | Event name     | Sent by                                   | Context                                |
//! | -------------- | ----------------------------------------- | -------------------------------------- |
//! | the part's id  | a row, a card or an entry, to open it     | `record`                               |
//! | `<board>.move` | the buttons that move a card to a lane    | `record` and the lane's `value`        |
//! | `<cal>.month`  | the buttons beside a calendar's title     | `shift`: `-1` or `1`                   |

use std::cmp::Ordering;

use serde_json::{Value, json};

use super::app::{record_words, words};
use super::{Draw, DrawError, Surface, as_written, button, event, path, text};
use crate::file::Part;
use crate::locale::{days_in_month, weekday, ymd};

/// A number that sums up the records, with its label.
pub(super) fn metric(
    draw: &Draw<'_>,
    surface: &mut Surface,
    part: Part<'_>,
    cid: &str,
) -> Result<(), DrawError> {
    let id = part.id();
    let value = draw.value(part, part.get("value").unwrap_or(&Value::Null))?;
    surface.part_data(
        id,
        "value",
        json!(format!("## {}", as_written(&words(draw, &value)))),
    );
    let body = format!("{cid}Body");
    let label = format!("{cid}Label");
    let number = format!("{cid}Value");
    surface.add(json!({ "id": cid, "component": "Card", "child": body }));
    surface.add(json!({ "id": body, "component": "Column", "children": [label, number] }));
    let mut caption = text(&label, part.text("label").unwrap_or_default());
    caption["variant"] = json!("caption");
    surface.add(caption);
    surface.add(text(&number, path(&format!("/parts/{id}/value"))));
    Ok(())
}

/// The records a part shows: its source's, kept by its `filter`, which reads each record as `item`.
fn shown(draw: &Draw<'_>, part: Part<'_>) -> Result<Vec<Value>, DrawError> {
    let mut kept = Vec::new();
    for record in draw.records(part.text("source").unwrap_or_default()) {
        let keep = match part.get("filter") {
            None => true,
            Some(filter) => draw
                .scope
                .clone()
                .with("item", record.clone())
                .holds(Some(filter))
                .map_err(|says| DrawError::Expression {
                    part: part.id().to_owned(),
                    says,
                })?,
        };
        if keep {
            kept.push(record.clone());
        }
    }
    Ok(kept)
}

/// Compares two values of a field: numbers as numbers, anything else as text, and a missing value last.
fn compare(a: Option<&Value>, b: Option<&Value>) -> Ordering {
    match (a, b) {
        (None | Some(Value::Null), None | Some(Value::Null)) => Ordering::Equal,
        (None | Some(Value::Null), _) => Ordering::Greater,
        (_, None | Some(Value::Null)) => Ordering::Less,
        (Some(Value::Number(a)), Some(Value::Number(b))) => a
            .as_f64()
            .unwrap_or_default()
            .total_cmp(&b.as_f64().unwrap_or_default()),
        (Some(a), Some(b)) => plain(a).cmp(&plain(b)),
    }
}

fn plain(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// A table: a search field, a row of headings and a row per record, sorted and searched.
pub(super) fn table(
    draw: &Draw<'_>,
    surface: &mut Surface,
    part: Part<'_>,
    cid: &str,
) -> Result<(), DrawError> {
    let id = part.id();
    let columns: Vec<&Value> = part
        .get("columns")
        .and_then(Value::as_array)
        .map_or(Vec::new(), |c| c.iter().collect());
    let fields: Vec<&str> = columns
        .iter()
        .map(|c| c.get("field").and_then(Value::as_str).unwrap_or_default())
        .collect();

    let rows = table_rows(draw, part, &fields)?;
    surface.part_data(id, "rows", Value::Array(rows));

    let mut children = Vec::new();
    if part.get("search") == Some(&Value::Bool(true)) {
        let search = format!("{cid}Search");
        surface.view_data(
            id,
            "query",
            json!(
                draw.view(id, "query")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
            ),
        );
        surface.add(
            json!({ "id": search, "component": "TextField", "label": draw.locale().words().search,
                            "value": path(&format!("/views/{id}/query")) }),
        );
        children.push(search);
    }
    let head = format!("{cid}Head");
    let heads: Vec<String> = (0..columns.len())
        .map(|index| format!("{head}{index}"))
        .collect();
    surface.add(json!({ "id": head, "component": "Row", "children": heads }));
    for (column, head_id) in columns.iter().zip(&heads) {
        let label = column
            .get("label")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let mut component = text(head_id, format!("**{}**", as_written(label)));
        component["weight"] = json!(1);
        surface.add(component);
    }
    children.push(head);
    let list = format!("{cid}Rows");
    let row = format!("{cid}Row");
    surface.add(json!({ "id": list, "component": "List",
                        "children": { "path": format!("/parts/{id}/rows"), "componentId": row } }));
    children.push(list);
    let cells: Vec<String> = (0..columns.len())
        .map(|index| format!("{row}Cell{index}"))
        .collect();
    surface.add(json!({ "id": row, "component": "Row", "children": cells, "align": "center" }));
    for (index, cell) in cells.iter().enumerate() {
        // The first cell opens the record when the table has `on_select`, so the row keeps its width.
        let opens = index == 0 && part.get("on_select").is_some();
        let words = if opens {
            format!("{cell}Words")
        } else {
            cell.clone()
        };
        let mut component = text(&words, path(&format!("c{index}")));
        if opens {
            surface.add(json!({ "id": cell, "component": "Button", "child": words, "variant": "borderless",
                                "weight": 1, "action": event(id, json!({ "record": path("id") })) }));
        } else {
            component["weight"] = json!(1);
        }
        surface.add(component);
    }
    surface.add(json!({ "id": cid, "component": "Column", "children": children }));
    Ok(())
}

/// The rows of a table: its records sorted, then kept when a cell holds what a person searched for.
fn table_rows(draw: &Draw<'_>, part: Part<'_>, fields: &[&str]) -> Result<Vec<Value>, DrawError> {
    let id = part.id();
    let source = part.text("source").unwrap_or_default();
    let mut records = shown(draw, part)?;
    if let Some(sort) = part.get("sort") {
        let field = sort
            .get("field")
            .and_then(Value::as_str)
            .unwrap_or_default();
        records.sort_by(|a, b| compare(a.get(field), b.get(field)));
        if sort.get("order").and_then(Value::as_str) == Some("desc") {
            // Missing values stay last when the order is reversed.
            let (with, without): (Vec<Value>, Vec<Value>) = records
                .into_iter()
                .partition(|record| !matches!(record.get(field), None | Some(Value::Null)));
            records = with.into_iter().rev().chain(without).collect();
        }
    }
    let query = draw
        .view(id, "query")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_lowercase();
    let mut rows = Vec::new();
    for record in &records {
        let cells: Vec<String> = fields
            .iter()
            .map(|field| record_words(draw, source, record, field))
            .collect();
        if !query.is_empty()
            && !cells
                .iter()
                .any(|cell| cell.to_lowercase().contains(&query))
        {
            continue;
        }
        let mut row = json!({ "id": record.get("id").cloned().unwrap_or_default() });
        for (index, cell) in cells.into_iter().enumerate() {
            row[format!("c{index}")] = json!(cell);
        }
        rows.push(row);
    }
    Ok(rows)
}

/// A board: a lane per value of a field, each with a card per record; with `move`, each card has buttons that move
/// it to the lane before or after.
pub(super) fn board(
    draw: &Draw<'_>,
    surface: &mut Surface,
    part: Part<'_>,
    cid: &str,
) -> Result<(), DrawError> {
    let id = part.id();
    let source = part.text("source").unwrap_or_default();
    let group = part.text("group").unwrap_or_default();
    let title = part.text("title").unwrap_or("id");
    let show = part.texts("show");
    let moves = part.get("move") == Some(&Value::Bool(true));
    let lanes: Vec<&Value> = part
        .get("lanes")
        .and_then(Value::as_array)
        .map_or(Vec::new(), |l| l.iter().collect());
    let label = |lane: &Value| {
        lane.get("label")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let records = shown(draw, part)?;

    let mut lane_data = Vec::new();
    for (index, lane) in lanes.iter().enumerate() {
        let value = lane.get("value").cloned().unwrap_or_default();
        let mut cards = Vec::new();
        for record in records
            .iter()
            .filter(|record| record.get(group) == Some(&value))
        {
            let record_id = record.get("id").cloned().unwrap_or_default();
            let fields: Vec<String> = show
                .iter()
                .map(|field| record_words(draw, source, record, field))
                .filter(|words| !words.is_empty())
                .collect();
            let step = |to: Option<&&Value>, arrow_first: bool| -> Value {
                match to.filter(|_| moves) {
                    Some(lane) => {
                        let name = label(lane);
                        let label = if arrow_first {
                            format!("←\u{a0}{name}")
                        } else {
                            format!("{name}\u{a0}→")
                        };
                        json!([{ "record": record_id, "value": lane.get("value").cloned().unwrap_or_default(),
                                 "label": label }])
                    }
                    None => json!([]),
                }
            };
            let back = step(
                index.checked_sub(1).and_then(|before| lanes.get(before)),
                true,
            );
            let forward = step(lanes.get(index + 1), false);
            cards.push(json!({
                "id": record_id,
                "title": record_words(draw, source, record, title),
                "fields": fields.join(" · "),
                "back": back,
                "forward": forward,
            }));
        }
        lane_data
            .push(json!({ "title": format!("{} · {}", label(lane), cards.len()), "cards": cards }));
    }
    surface.part_data(id, "lanes", Value::Array(lane_data));

    let lane_ids: Vec<String> = (0..lanes.len())
        .map(|index| format!("{cid}Lane{index}"))
        .collect();
    surface.add(json!({ "id": cid, "component": "Row", "children": lane_ids }));
    let card = format!("{cid}Card");
    for (index, lane) in lane_ids.iter().enumerate() {
        let heading = format!("{lane}Title");
        let cards = format!("{lane}Cards");
        surface.add(
            json!({ "id": lane, "component": "Column", "children": [heading, cards], "weight": 1 }),
        );
        surface.add(text(
            &heading,
            path(&format!("/parts/{id}/lanes/{index}/title")),
        ));
        surface.add(json!({ "id": cards, "component": "List", "align": "stretch",
                            "children": { "path": format!("/parts/{id}/lanes/{index}/cards"), "componentId": card } }));
    }
    board_card(surface, part, &card);
    Ok(())
}

/// The card a board repeats for each record: its title, its fields and the buttons that move it.
fn board_card(surface: &mut Surface, part: Part<'_>, card: &str) {
    let id = part.id();
    let moves = part.get("move") == Some(&Value::Bool(true));
    let body = format!("{card}Body");
    let heading = format!("{card}Title");
    let fields = format!("{card}Fields");
    surface.add(json!({ "id": card, "component": "Card", "child": body }));
    let mut children = Vec::new();
    if part.get("on_select").is_some() {
        let open = format!("{card}Open");
        surface.add(
            json!({ "id": open, "component": "Button", "child": heading, "variant": "borderless",
                            "action": event(id, json!({ "record": path("id") })) }),
        );
        children.push(open);
    } else {
        children.push(heading.clone());
    }
    surface.add(text(&heading, path("title")));
    let mut caption = text(&fields, path("fields"));
    caption["variant"] = json!("caption");
    surface.add(caption);
    children.push(fields);
    if moves {
        let row = format!("{card}Moves");
        let sides = [("Back", "back"), ("Forward", "forward")];
        let side_ids: Vec<String> = sides
            .iter()
            .map(|(name, _)| format!("{card}{name}"))
            .collect();
        surface.add(json!({ "id": row, "component": "Row", "children": side_ids, "justify": "spaceBetween" }));
        for ((name, data), side) in sides.iter().zip(&side_ids) {
            let move_button = format!("{card}{name}Button");
            surface.add(json!({ "id": side, "component": "Row",
                                "children": { "path": data, "componentId": move_button } }));
            let label = format!("{move_button}Label");
            surface.add(json!({ "id": move_button, "component": "Button", "child": label, "variant": "borderless",
                                "action": event(&format!("{id}.move"),
                                                json!({ "record": path("record"), "value": path("value") })) }));
            surface.add(text(&label, path("label")));
        }
        children.push(row);
    }
    surface.add(json!({ "id": body, "component": "Column", "children": children }));
}

/// The month a calendar shows: the one a person moved to, else the month of today, else of the first record.
fn month_shown(draw: &Draw<'_>, part: Part<'_>, records: &[Value]) -> (i32, u8) {
    let parse = |text: &str| {
        let year: i32 = text.get(..4)?.parse().ok()?;
        let month: u8 = text.get(5..7)?.parse().ok()?;
        (text.get(4..5) == Some("-") && (1..=12).contains(&month)).then_some((year, month))
    };
    let date = part.text("date").unwrap_or_default();
    draw.view(part.id(), "month")
        .and_then(Value::as_str)
        .and_then(parse)
        .or_else(|| draw.options.today.as_deref().and_then(parse))
        .or_else(|| {
            records
                .iter()
                .find_map(|record| record.get(date).and_then(Value::as_str).and_then(parse))
        })
        .unwrap_or((1970, 1))
}

/// A calendar: a month in weeks, each day with the records of that day, or in `agenda` view a list of every dated
/// record in order.
pub(super) fn calendar(draw: &Draw<'_>, surface: &mut Surface, part: Part<'_>, cid: &str) {
    let id = part.id();
    let source = part.text("source").unwrap_or_default();
    let date = part.text("date").unwrap_or_default();
    let title = part.text("title").unwrap_or("id");
    let records = shown(draw, part).unwrap_or_default();
    let day_of = |record: &Value| {
        record
            .get(date)
            .and_then(Value::as_str)
            .and_then(|text| ymd(text.get(..10)?))
    };
    let entry = |record: &Value| json!({ "id": record.get("id").cloned().unwrap_or_default(), "title": record_words(draw, source, record, title) });
    let open = part.get("on_select").is_some();
    let item = format!("{cid}Item");
    let item_title = format!("{item}Title");

    if part.text("view") == Some("agenda") {
        let mut dated: Vec<&Value> = records
            .iter()
            .filter(|record| day_of(record).is_some())
            .collect();
        dated.sort_by(|a, b| compare(a.get(date), b.get(date)));
        let items: Vec<Value> = dated
            .into_iter()
            .map(|record| {
                let mut entry = entry(record);
                let when = record_words(draw, source, record, date);
                entry["title"] = json!(format!(
                    "{when} · {}",
                    entry["title"].as_str().unwrap_or_default()
                ));
                entry
            })
            .collect();
        surface.part_data(id, "items", Value::Array(items));
        surface.add(json!({ "id": cid, "component": "List",
                            "children": { "path": format!("/parts/{id}/items"), "componentId": item } }));
    } else {
        let (year, month) = month_shown(draw, part, &records);
        let first = weekday(year, month, 1);
        let days = days_in_month(year, month);
        let mut weeks = Vec::new();
        let mut week = Vec::new();
        for _ in 0..first {
            week.push(json!({ "number": "", "items": [] }));
        }
        for day in 1..=days {
            let items: Vec<Value> = records
                .iter()
                .filter(|record| day_of(record) == Some((year, month, day)))
                .map(entry)
                .collect();
            week.push(json!({ "number": day.to_string(), "items": items }));
            if week.len() == 7 {
                weeks.push(json!({ "days": std::mem::take(&mut week) }));
            }
        }
        if !week.is_empty() {
            while week.len() < 7 {
                week.push(json!({ "number": "", "items": [] }));
            }
            weeks.push(json!({ "days": week }));
        }
        surface.part_data(
            id,
            "title",
            json!(format!("### {}", draw.locale().month(year, month))),
        );
        surface.part_data(id, "weeks", Value::Array(weeks));

        month_components(draw, surface, id, cid, &item);
    }
    if open {
        surface.add(
            json!({ "id": item, "component": "Button", "child": item_title, "variant": "borderless",
                            "action": event(id, json!({ "record": path("id") })) }),
        );
        surface.add(text(&item_title, path("title")));
    } else {
        surface.add(text(&item, path("title")));
    }
}

/// The components of a calendar in weeks: a title between buttons to the month before and after, the days of the
/// week, and a row per week of the days of the month and their records.
fn month_components(draw: &Draw<'_>, surface: &mut Surface, id: &str, cid: &str, item: &str) {
    let head = format!("{cid}Head");
    let heading = format!("{cid}Title");
    let weekdays = format!("{cid}Weekdays");
    let weeks_id = format!("{cid}Weeks");
    let days_row = format!("{cid}Week");
    let day = format!("{cid}Day");
    surface
        .add(json!({ "id": cid, "component": "Column", "children": [head, weekdays, weeks_id] }));
    surface.add(
        json!({ "id": head, "component": "Row", "justify": "spaceBetween", "align": "center",
                        "children": [format!("{cid}Before"), heading, format!("{cid}After")] }),
    );
    button(
        surface,
        &format!("{cid}Before"),
        "‹",
        event(&format!("{id}.month"), json!({ "shift": -1 })),
        false,
    );
    surface.add(text(&heading, path(&format!("/parts/{id}/title"))));
    button(
        surface,
        &format!("{cid}After"),
        "›",
        event(&format!("{id}.month"), json!({ "shift": 1 })),
        false,
    );
    let names: Vec<String> = (0..7).map(|index| format!("{weekdays}{index}")).collect();
    surface.add(json!({ "id": weekdays, "component": "Row", "children": names }));
    for (index, name) in names.iter().enumerate() {
        let mut component = text(name, draw.locale().words().weekdays[index]);
        component["variant"] = json!("caption");
        component["weight"] = json!(1);
        surface.add(component);
    }
    surface.add(json!({ "id": weeks_id, "component": "List",
                        "children": { "path": format!("/parts/{id}/weeks"), "componentId": days_row } }));
    surface.add(json!({ "id": days_row, "component": "Row", "children": { "path": "days", "componentId": day } }));
    let number = format!("{day}Number");
    let items = format!("{day}Items");
    surface
        .add(json!({ "id": day, "component": "Column", "children": [number, items], "weight": 1 }));
    let mut number_text = text(&number, path("number"));
    number_text["variant"] = json!("caption");
    surface.add(number_text);
    surface.add(json!({ "id": items, "component": "Column", "children": { "path": "items", "componentId": item } }));
}
