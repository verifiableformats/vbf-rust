//! The parts of the food pack: the menu, the surface of one item, the cart and the kitchen.

use serde_json::{Map, Value, json};

use super::{Draw, DrawError, Surface, as_written, button, component_id, event, path, text};
use crate::file::Part;
use crate::locale::Locale;
use crate::words::sections;

/// The order statuses a kitchen still works on, each with the status that comes next.
const NEXT: [(&str, &str); 3] = [
    ("placed", "preparing"),
    ("preparing", "ready"),
    ("ready", "served"),
];

/// Statuses after which an order is no longer the one a table is adding to.
const CLOSED: [&str; 2] = ["paid", "cancelled"];

fn available(item: &Value) -> bool {
    item.get("available") != Some(&Value::Bool(false))
}

fn field<'a>(value: &'a Value, name: &str) -> &'a str {
    value.get(name).and_then(Value::as_str).unwrap_or_default()
}

fn cents(value: &Value, name: &str) -> i64 {
    value.get(name).and_then(Value::as_i64).unwrap_or_default()
}

fn list<'a>(value: &'a Value, name: &str) -> &'a [Value] {
    value
        .get(name)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// The allergens and diets of an item, such as `Contains gluten · Vegan`.
fn tags(locale: &Locale, item: &Value) -> String {
    let words = locale.words();
    let allergens: Vec<&str> = list(item, "allergens")
        .iter()
        .filter_map(Value::as_str)
        .map(|a| words.allergen(a))
        .collect();
    let diets: Vec<&str> = list(item, "diet")
        .iter()
        .filter_map(Value::as_str)
        .map(|d| words.diet(d))
        .collect();
    let mut tags = Vec::new();
    if !allergens.is_empty() {
        tags.push(format!("{} {}", words.contains, allergens.join(", ")));
    }
    if !diets.is_empty() {
        let mut diets = diets.join(", ");
        capitalize(&mut diets);
        tags.push(diets);
    }
    tags.join(" · ")
}

fn capitalize(text: &mut String) {
    if let Some(first) = text.chars().next() {
        let upper: String = first.to_uppercase().collect();
        text.replace_range(..first.len_utf8(), &upper);
    }
}

/// The menu: one titled list per section, each item a card with a button that opens it.
pub(super) fn menu(draw: &Draw<'_>, surface: &mut Surface, part: Part<'_>) {
    let id = part.id();
    let locale = draw.locale();
    let items: Vec<&Value> = draw
        .records(part.text("items").unwrap_or_default())
        .iter()
        .filter(|i| available(i))
        .collect();
    let owned: Vec<Value> = items.iter().map(|&item| item.clone()).collect();
    let names = sections(&owned);

    let cid = component_id(id);
    let template = format!("{cid}Item");
    let mut section_ids = Vec::new();
    let mut section_data = Vec::new();
    for (index, name) in names.iter().enumerate() {
        let section = format!("{cid}Section{index}");
        let title = format!("{section}Title");
        let list_id = format!("{section}Items");
        surface.add(json!({ "id": section, "component": "Column", "children": [title, list_id] }));
        surface.add(text(&title, format!("## {}", as_written(name))));
        surface.add(json!({
            "id": list_id,
            "component": "List",
            "children": { "path": format!("/parts/{id}/sections/{index}/items"), "componentId": template },
        }));
        let rows: Vec<Value> = items
            .iter()
            .filter(|item| field(item, "section") == name)
            .map(|item| {
                json!({
                    "id": field(item, "id"),
                    "name": field(item, "name"),
                    "description": field(item, "description"),
                    "tags": tags(locale, item),
                    "price": locale.money(cents(item, "price")),
                })
            })
            .collect();
        section_data.push(json!({ "title": name, "items": rows }));
        section_ids.push(section);
    }
    surface.add(json!({ "id": cid, "component": "Column", "children": section_ids }));

    let row = format!("{template}Row");
    let words = format!("{template}Text");
    let add = format!("{template}Add");
    surface.add(json!({ "id": template, "component": "Card", "child": row }));
    surface.add(json!({
        "id": row,
        "component": "Row",
        "children": [words, add],
        "justify": "spaceBetween",
        "align": "center",
    }));
    let fields = [
        ("name", "Name"),
        ("description", "Description"),
        ("tags", "Tags"),
        ("price", "Price"),
    ];
    let field_ids: Vec<String> = fields
        .iter()
        .map(|(_, suffix)| format!("{template}{suffix}"))
        .collect();
    surface.add(json!({ "id": words, "component": "Column", "children": field_ids }));
    for (field, suffix) in fields {
        let mut component = text(&format!("{template}{suffix}"), path(field));
        if field == "tags" {
            component["variant"] = json!("caption");
        }
        surface.add(component);
    }
    button(
        surface,
        &add,
        locale.words().add,
        event(id, json!({ "item": path("id") })),
        false,
    );
    surface.part_data(id, "sections", Value::Array(section_data));
}

/// The surface of one item: its options as choice pickers, and buttons to go back or add it to the order.
pub(super) fn item(draw: &Draw<'_>, part: Part<'_>, id: &str) -> Result<Vec<Value>, DrawError> {
    let menu = part.id();
    let locale = draw.locale();
    let words = locale.words();
    let item = draw
        .records(part.text("items").unwrap_or_default())
        .iter()
        .find(|item| field(item, "id") == id)
        .ok_or_else(|| DrawError::NoItem(id.to_owned()))?;

    let base = format!("{}Item", component_id(menu));
    let mut surface = Surface::for_file(draw.file);
    let mut children = Vec::new();
    let mut add = |surface: &mut Surface, component: Value| {
        children.push(component["id"].clone());
        surface.add(component);
    };
    add(
        &mut surface,
        text(
            &format!("{base}Name"),
            format!("## {}", as_written(field(item, "name"))),
        ),
    );
    if !field(item, "description").is_empty() {
        add(
            &mut surface,
            text(&format!("{base}Description"), field(item, "description")),
        );
    }
    add(
        &mut surface,
        text(&format!("{base}Price"), locale.money(cents(item, "price"))),
    );

    let mut choices = Map::new();
    for option in list(item, "options") {
        let option_id = field(option, "id");
        let max = option.get("max").and_then(Value::as_u64);
        let mut label = field(option, "name").to_owned();
        if option.get("required") == Some(&Value::Bool(true)) {
            label = format!("{label} · {}", words.required);
        } else if let Some(max) = max.filter(|&max| max > 1) {
            label = format!("{label} · {} {max}", words.up_to);
        }
        let picks: Vec<Value> = list(option, "choices")
            .iter()
            .map(|choice| {
                let price = cents(choice, "price");
                let name = field(choice, "name");
                let label = if price > 0 {
                    format!("{name} (+{})", locale.money(price))
                } else {
                    name.to_owned()
                };
                json!({ "label": label, "value": field(choice, "id") })
            })
            .collect();
        let variant = if max == Some(1) {
            "mutuallyExclusive"
        } else {
            "multipleSelection"
        };
        add(
            &mut surface,
            json!({
                "id": format!("{base}Option_{}", option_id.replace('-', "_")),
                "component": "ChoicePicker",
                "label": label,
                "variant": variant,
                "options": picks,
                "value": path(&format!("/choices/{option_id}")),
            }),
        );
        choices.insert(option_id.to_owned(), json!([]));
    }

    let actions = format!("{base}Actions");
    let back = format!("{base}Back");
    let add_id = format!("{base}Add");
    children.push(json!(actions));
    surface.add(json!({ "id": actions, "component": "Row", "children": [back, add_id], "justify": "spaceBetween" }));
    button(
        &mut surface,
        &back,
        words.back,
        event(&format!("{menu}.close"), json!({})),
        false,
    );
    button(
        &mut surface,
        &add_id,
        words.add_to_order,
        event(
            &format!("{menu}.add"),
            json!({ "item": id, "choices": path("/choices") }),
        ),
        true,
    );
    surface.add(json!({ "id": "root", "component": "Column", "children": children }));
    surface.data("choices", Value::Object(choices));
    Ok(surface.messages(&format!("{menu}.item")))
}

/// An order line in words, such as `2× Burger (Rare, Bacon)`.
fn line_words(draw: &Draw<'_>, line: &Value) -> String {
    let item_id = field(line, "item");
    let item = draw
        .records_of_kind("food:MenuItem")
        .iter()
        .find(|item| field(item, "id") == item_id);
    let name = item.map_or(item_id, |item| field(item, "name"));
    let picked: Vec<&str> = list(line, "choices")
        .iter()
        .map(|choice| {
            let (option_id, choice_id) = (field(choice, "option"), field(choice, "choice"));
            item.and_then(|item| {
                list(item, "options")
                    .iter()
                    .find(|option| field(option, "id") == option_id)
            })
            .and_then(|option| {
                list(option, "choices")
                    .iter()
                    .find(|c| field(c, "id") == choice_id)
            })
            .map_or(choice_id, |found| field(found, "name"))
        })
        .collect();
    let quantity = line.get("quantity").and_then(Value::as_u64).unwrap_or(1);
    if picked.is_empty() {
        format!("{quantity}× {name}")
    } else {
        format!("{quantity}× {name} ({})", picked.join(", "))
    }
}

fn table_label<'a>(draw: &Draw<'a>, table: &'a str) -> &'a str {
    draw.records_of_kind("food:Table")
        .iter()
        .find(|record| field(record, "id") == table)
        .map_or(table, |record| field(record, "label"))
}

/// The cart: the lines of the order of the person's table, its total, and a button that pays.
pub(super) fn cart(draw: &Draw<'_>, surface: &mut Surface, part: Part<'_>) {
    let id = part.id();
    let locale = draw.locale();
    let words = locale.words();
    let table = draw.options.table.as_deref();
    let order = table.and_then(|table| {
        draw.records(part.text("orders").unwrap_or_default())
            .iter()
            .rev()
            .find(|order| {
                field(order, "table") == table && !CLOSED.contains(&field(order, "status"))
            })
    });
    let lines: Vec<Value> = order
        .map(|order| list(order, "lines"))
        .unwrap_or_default()
        .iter()
        .map(|line| json!({ "label": format!("{} — {}", line_words(draw, line), locale.money(cents(line, "total"))) }))
        .collect();
    let total = order.map_or(0, |order| cents(order, "total"));

    let cid = component_id(id);
    let column = format!("{cid}Column");
    let ids = ["Table", "Lines", "Total", "Pay"].map(|name| format!("{cid}{name}"));
    let line = format!("{cid}Line");
    surface.add(json!({ "id": cid, "component": "Card", "child": column }));
    surface.add(json!({ "id": column, "component": "Column", "children": ids }));
    let mut table_text = text(&ids[0], path(&format!("/parts/{id}/table")));
    table_text["variant"] = json!("caption");
    surface.add(table_text);
    surface.add(json!({
        "id": ids[1],
        "component": "List",
        "children": { "path": format!("/parts/{id}/lines"), "componentId": line },
    }));
    surface.add(text(&line, path("label")));
    surface.add(text(&ids[2], path(&format!("/parts/{id}/total"))));
    let context = table.map_or_else(|| json!({}), |table| json!({ "table": table }));
    button(surface, &ids[3], words.pay, event(id, context), true);
    surface.part_data(
        id,
        "table",
        json!(table.map_or("", |table| table_label(draw, table))),
    );
    surface.part_data(id, "lines", json!(lines));
    surface.part_data(
        id,
        "total",
        json!(format!("{}: {}", words.total, locale.money(total))),
    );
}

/// The kitchen: open orders, oldest first, each with a button that moves it to its next status.
pub(super) fn kitchen(draw: &Draw<'_>, surface: &mut Surface, part: Part<'_>) {
    let id = part.id();
    let words = draw.locale().words();
    let orders: Vec<Value> = draw
        .records(part.text("orders").unwrap_or_default())
        .iter()
        .filter_map(|order| {
            let status = field(order, "status");
            let (_, next) = NEXT.iter().find(|(now, _)| *now == status)?;
            let label = match *next {
                "preparing" => words.start,
                "ready" => words.ready,
                _ => words.served,
            };
            let lines: Vec<String> = list(order, "lines")
                .iter()
                .map(|line| line_words(draw, line))
                .collect();
            Some(json!({
                "id": field(order, "id"),
                "title": table_label(draw, field(order, "table")),
                "lines": lines.join(", "),
                "next": label,
                "next_status": next,
            }))
        })
        .collect();

    let cid = component_id(id);
    let order = format!("{cid}Order");
    let row = format!("{order}Row");
    let words_id = format!("{order}Text");
    let next = format!("{order}Next");
    let (title, lines) = (format!("{order}Title"), format!("{order}Lines"));
    surface.add(json!({
        "id": cid,
        "component": "List",
        "children": { "path": format!("/parts/{id}/orders"), "componentId": order },
    }));
    surface.add(json!({ "id": order, "component": "Card", "child": row }));
    surface.add(json!({
        "id": row,
        "component": "Row",
        "children": [words_id, next],
        "justify": "spaceBetween",
        "align": "center",
    }));
    surface.add(json!({ "id": words_id, "component": "Column", "children": [title, lines] }));
    surface.add(text(&title, path("title")));
    surface.add(text(&lines, path("lines")));
    button(
        surface,
        &next,
        path("next"),
        event(
            id,
            json!({ "order": path("id"), "status": path("next_status") }),
        ),
        true,
    );
    surface.part_data(id, "orders", Value::Array(orders));
}
