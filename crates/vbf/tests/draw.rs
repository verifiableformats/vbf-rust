//! Drawing screens as A2UI 1.0 messages.

mod common;

use serde_json::{Value, json};
use vbf::a2ui::{self, CATALOG, DrawError, Options};
use vbf::{Language, Locale};

fn portuguese() -> Options {
    Options::new(Locale::new(Language::Portuguese, "BRL"))
}

fn english() -> Options {
    Options::new(Locale::new(Language::English, "USD"))
}

fn component<'a>(messages: &'a [Value], id: &str) -> &'a Value {
    messages[1]["updateComponents"]["components"]
        .as_array()
        .expect("a list of components")
        .iter()
        .find(|component| component["id"] == id)
        .unwrap_or_else(|| panic!("no component {id}"))
}

fn data(messages: &[Value]) -> &Value {
    &messages[2]["updateDataModel"]["value"]
}

#[test]
fn a_screen_is_one_surface_in_three_messages() {
    let file = common::example("restaurant-menu.vbf.json");
    let messages = a2ui::screen(&file, "menu", &portuguese()).expect("draws");
    assert_eq!(messages.len(), 3);
    assert_eq!(
        messages[0],
        json!({ "version": "1.0", "createSurface": { "surfaceId": "menu", "catalogId": CATALOG } })
    );
    assert_eq!(messages[1]["version"], "1.0");
    assert_eq!(messages[1]["updateComponents"]["surfaceId"], "menu");
    assert_eq!(messages[2]["updateDataModel"]["surfaceId"], "menu");
    assert_eq!(messages[2]["updateDataModel"]["path"], "/");

    assert_eq!(
        component(&messages, "root"),
        &json!({ "id": "root", "component": "Column", "children": ["p_menuTitle", "p_welcome", "p_dishes", "p_cart"] })
    );
    assert_eq!(
        component(&messages, "p_menuTitle"),
        &json!({ "id": "p_menuTitle", "component": "Text", "text": "# Corner Diner" })
    );
    assert_eq!(
        component(&messages, "p_welcome"),
        &json!({ "id": "p_welcome", "component": "Text", "text": "Choose, order from your table and pay with Pix." })
    );
}

#[test]
fn a_menu_has_one_list_per_section_in_the_order_of_the_records() {
    let file = common::example("restaurant-menu.vbf.json");
    let messages = a2ui::screen(&file, "menu", &portuguese()).expect("draws");
    assert_eq!(
        component(&messages, "p_dishes")["children"],
        json!(["p_dishesSection0", "p_dishesSection1", "p_dishesSection2"])
    );
    assert_eq!(
        component(&messages, "p_dishesSection1"),
        &json!({ "id": "p_dishesSection1", "component": "Column",
                 "children": ["p_dishesSection1Title", "p_dishesSection1Items"] })
    );
    assert_eq!(
        component(&messages, "p_dishesSection1Title")["text"],
        "## Drinks"
    );
    assert_eq!(
        component(&messages, "p_dishesSection1Items"),
        &json!({ "id": "p_dishesSection1Items", "component": "List",
                 "children": { "path": "/parts/dishes/sections/1/items", "componentId": "p_dishesItem" } })
    );

    let sections = &data(&messages)["parts"]["dishes"]["sections"];
    let titles: Vec<&str> = sections
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, vec!["Burgers", "Drinks", "Desserts"]);
    assert_eq!(
        sections[0]["items"][0],
        json!({ "id": "burger", "name": "Burger", "description": "Bun, 150 g beef patty, cheese and salad",
                "tags": "Contém glúten, lactose", "price": "R$ 28,90" })
    );
    assert_eq!(sections[0]["items"][1]["tags"], "Contém glúten · Vegano");
    assert_eq!(sections[0]["items"][2]["tags"], "Vegano, sem glúten");
    assert_eq!(
        sections[2]["items"][0]["tags"],
        "Contém lactose, ovo · Vegetariano, sem glúten"
    );
}

#[test]
fn a_menu_item_opens_with_a_button() {
    let file = common::example("restaurant-menu.vbf.json");
    let messages = a2ui::screen(&file, "menu", &english()).expect("draws");
    assert_eq!(
        component(&messages, "p_dishesItem"),
        &json!({ "id": "p_dishesItem", "component": "Card", "child": "p_dishesItemRow" })
    );
    assert_eq!(
        component(&messages, "p_dishesItemAdd"),
        &json!({ "id": "p_dishesItemAdd", "component": "Button", "child": "p_dishesItemAddLabel",
                 "action": { "event": { "name": "dishes", "context": { "item": { "@path": "id" } } } } })
    );
    assert_eq!(component(&messages, "p_dishesItemAddLabel")["text"], "Add");
    assert_eq!(
        data(&messages)["parts"]["dishes"]["sections"][0]["items"][0]["price"],
        "$28.90"
    );
    assert_eq!(
        data(&messages)["parts"]["dishes"]["sections"][0]["items"][0]["tags"],
        "Contains gluten, lactose"
    );
}

#[test]
fn items_that_are_not_available_are_left_out() {
    let file = common::example("restaurant-menu.vbf.json");
    let patch = json!([{ "op": "add", "path": "/records/Item/0/available", "value": false }]);
    let file = file.edit(&patch).expect("edits");
    let messages = a2ui::screen(&file, "menu", &english()).expect("draws");
    assert_eq!(
        data(&messages)["parts"]["dishes"]["sections"][0]["items"][0]["id"],
        "veggie-burger"
    );
}

#[test]
fn the_cart_shows_the_order_of_its_table() {
    let file = common::example("food-menu.vbf.json");
    let messages = a2ui::screen(&file, "menu", &portuguese().table("t1")).expect("draws");
    assert_eq!(
        data(&messages)["parts"]["cart"],
        json!({ "table": "Table 1",
                "lines": [{ "label": "2× Burger (Rare, Bacon) — R$ 69,80" }, { "label": "1× Fries — R$ 19,90" }],
                "total": "Total: R$ 89,70" })
    );
    assert_eq!(
        component(&messages, "p_cartPay")["action"],
        json!({ "event": { "name": "cart", "context": { "table": "t1" } } })
    );
    assert_eq!(component(&messages, "p_cartPay")["variant"], "primary");
    assert_eq!(component(&messages, "p_cartPayLabel")["text"], "Pagar");
    assert_eq!(
        component(&messages, "p_cartLines")["children"],
        json!({ "path": "/parts/cart/lines", "componentId": "p_cartLine" })
    );
}

#[test]
fn a_cart_without_a_table_is_empty() {
    let file = common::example("food-menu.vbf.json");
    let messages = a2ui::screen(&file, "menu", &english()).expect("draws");
    assert_eq!(
        data(&messages)["parts"]["cart"],
        json!({ "table": "", "lines": [], "total": "Total: $0.00" })
    );
    assert_eq!(
        component(&messages, "p_cartPay")["action"],
        json!({ "event": { "name": "cart", "context": {} } })
    );
}

#[test]
fn the_kitchen_shows_open_orders_and_their_next_status() {
    let file = common::example("food-menu.vbf.json");
    let messages = a2ui::screen(&file, "kitchen", &portuguese()).expect("draws");
    assert_eq!(
        data(&messages)["parts"]["queue"]["orders"],
        json!([{ "id": "o1", "title": "Table 1", "lines": "2× Burger (Rare, Bacon), 1× Fries",
                 "next": "Começar", "next_status": "preparing" }])
    );
    assert_eq!(
        component(&messages, "p_queueOrderNext")["action"],
        json!({ "event": { "name": "queue", "context": { "order": { "@path": "id" }, "status": { "@path": "next_status" } } } })
    );
    assert_eq!(
        component(&messages, "p_queueOrderNextLabel")["text"],
        json!({ "@path": "next" })
    );
}

#[test]
fn the_kitchen_leaves_out_orders_that_are_done() {
    let file = common::example("food-menu.vbf.json");
    let mut records = file.as_value()["records"].as_object().unwrap().clone();
    records["Order"][0]["status"] = json!("served");
    let messages = a2ui::screen(&file, "kitchen", &english().records(records)).expect("draws");
    assert_eq!(data(&messages)["parts"]["queue"]["orders"], json!([]));
}

#[test]
fn a_list_shows_the_fields_of_each_record() {
    let file = common::example("core-tables.vbf.json");
    let messages = a2ui::screen(&file, "home", &english()).expect("draws");
    assert_eq!(
        component(&messages, "p_tables"),
        &json!({ "id": "p_tables", "component": "List", "children": { "path": "/parts/tables/rows", "componentId": "p_tablesRow" } })
    );
    assert_eq!(
        component(&messages, "p_tablesRow"),
        &json!({ "id": "p_tablesRow", "component": "Card", "child": "p_tablesRowFields" })
    );
    assert_eq!(
        component(&messages, "p_tablesRowFields")["children"],
        json!(["p_tablesRow_label"])
    );
    assert_eq!(
        component(&messages, "p_tablesRow_label")["text"],
        json!({ "@path": "label" })
    );
    assert_eq!(
        data(&messages)["parts"]["tables"]["rows"],
        json!([{ "id": "t1", "label": "Table 1" }, { "id": "t2", "label": "Table 2" }])
    );
}

#[test]
fn a_button_sends_its_part() {
    let file = common::example("core-tables.vbf.json");
    let messages = a2ui::screen(&file, "home", &english()).expect("draws");
    assert_eq!(
        component(&messages, "p_about"),
        &json!({ "id": "p_about", "component": "Button", "child": "p_aboutLabel",
                 "action": { "event": { "name": "about", "context": {} } } })
    );
    assert_eq!(component(&messages, "p_aboutLabel")["text"], "About");
}

#[test]
fn an_item_opens_its_own_surface_with_its_options() {
    let file = common::example("restaurant-menu.vbf.json");
    let messages = a2ui::item(&file, "dishes", "burger", &portuguese()).expect("draws");
    assert_eq!(messages[0]["createSurface"]["surfaceId"], "dishes.item");
    assert_eq!(
        component(&messages, "root")["children"],
        json!([
            "p_dishesItemName",
            "p_dishesItemDescription",
            "p_dishesItemPrice",
            "p_dishesItemOption_doneness",
            "p_dishesItemOption_extras",
            "p_dishesItemActions"
        ])
    );
    assert_eq!(
        component(&messages, "p_dishesItemName")["text"],
        "## Burger"
    );
    assert_eq!(
        component(&messages, "p_dishesItemPrice")["text"],
        "R$ 28,90"
    );
    assert_eq!(
        component(&messages, "p_dishesItemOption_doneness"),
        &json!({ "id": "p_dishesItemOption_doneness", "component": "ChoicePicker",
                 "label": "Doneness · obrigatório", "variant": "mutuallyExclusive",
                 "options": [{ "label": "Rare", "value": "rare" }, { "label": "Medium", "value": "medium" },
                             { "label": "Well done", "value": "well-done" }],
                 "value": { "@path": "/choices/doneness" } })
    );
    let extras = component(&messages, "p_dishesItemOption_extras");
    assert_eq!(extras["label"], "Extras · até 2");
    assert_eq!(extras["variant"], "multipleSelection");
    assert_eq!(
        extras["options"][0],
        json!({ "label": "Bacon (+R$ 6,00)", "value": "bacon" })
    );
    assert_eq!(
        component(&messages, "p_dishesItemActions")["children"],
        json!(["p_dishesItemBack", "p_dishesItemAdd"])
    );
    assert_eq!(
        component(&messages, "p_dishesItemAdd")["action"],
        json!({ "event": { "name": "dishes.add", "context": { "item": "burger", "choices": { "@path": "/choices" } } } })
    );
    assert_eq!(
        component(&messages, "p_dishesItemBack")["action"],
        json!({ "event": { "name": "dishes.close", "context": {} } })
    );
    assert_eq!(
        data(&messages),
        &json!({ "choices": { "doneness": [], "extras": [] } })
    );
}

#[test]
fn an_item_without_options_still_opens() {
    let file = common::example("restaurant-menu.vbf.json");
    let messages = a2ui::item(&file, "dishes", "fries", &english()).expect("draws");
    assert_eq!(
        component(&messages, "root")["children"],
        json!([
            "p_dishesItemName",
            "p_dishesItemDescription",
            "p_dishesItemPrice",
            "p_dishesItemActions"
        ])
    );
    assert_eq!(
        component(&messages, "p_dishesItemAddLabel")["text"],
        "Add to order"
    );
    assert_eq!(data(&messages), &json!({ "choices": {} }));
}

#[test]
fn drawing_says_what_it_cannot_draw() {
    let file = common::example("restaurant-menu.vbf.json");
    let options = english();
    assert_eq!(
        a2ui::screen(&file, "nowhere", &options).unwrap_err(),
        DrawError::NoPart("nowhere".into())
    );
    assert_eq!(
        a2ui::screen(&file, "welcome", &options).unwrap_err(),
        DrawError::NotAScreen("welcome".into())
    );
    assert_eq!(
        a2ui::item(&file, "welcome", "burger", &options).unwrap_err(),
        DrawError::NotAMenu("welcome".into())
    );
    assert_eq!(
        a2ui::item(&file, "dishes", "pizza", &options).unwrap_err(),
        DrawError::NoItem("pizza".into())
    );

    let patch = json!([{ "op": "replace", "path": "/parts/1/kind", "value": "shop:Banner" }]);
    let file = file.edit(&patch).expect("edits");
    assert_eq!(
        a2ui::screen(&file, "menu", &options).unwrap_err(),
        DrawError::Kind {
            part: "welcome".into(),
            kind: "shop:Banner".into()
        }
    );
    assert_eq!(
        DrawError::Kind {
            part: "welcome".into(),
            kind: "shop:Banner".into()
        }
        .to_string(),
        "the part welcome is of kind shop:Banner, which this kit cannot draw"
    );
}

#[test]
fn every_screen_and_item_of_every_example_draws() {
    for name in common::every_example() {
        let file = common::example(&name);
        for options in [english(), portuguese().table("t1")] {
            for screen in file.screens() {
                a2ui::screen(&file, screen.id(), &options)
                    .unwrap_or_else(|e| panic!("{name} {}: {e}", screen.id()));
            }
            for menu in file.parts().filter(|part| part.kind() == "food:Menu") {
                let entity = menu.text("items").expect("items");
                for record in file.records(entity) {
                    let id = record["id"].as_str().expect("id");
                    a2ui::item(&file, menu.id(), id, &options)
                        .unwrap_or_else(|e| panic!("{name} {id}: {e}"));
                }
            }
        }
    }
}

/// A2UI 1.0 renderers take only UAX #31 identifiers as component ids, which the JSON Schemas do not say.
fn is_identifier(id: &str) -> bool {
    let mut chars = id.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[test]
fn every_component_id_is_an_identifier() {
    let file = common::example("restaurant-menu.vbf.json");
    let patch = json!([
        { "op": "replace", "path": "/parts/1/id", "value": "the-welcome" },
        { "op": "replace", "path": "/parts/0/children/0", "value": "the-welcome" },
        { "op": "add", "path": "/parts/-", "value": { "id": "root", "kind": "app:Text", "text": "A part called root." } },
        { "op": "add", "path": "/parts/0/children/-", "value": "root" }
    ]);
    let file = file.edit(&patch).expect("edits");
    let mut surfaces = vec![a2ui::screen(&file, "menu", &english()).expect("draws")];
    surfaces.push(a2ui::item(&file, "dishes", "burger", &english()).expect("draws"));
    surfaces.push(a2ui::screen(&file, "kitchen", &english()).expect("draws"));
    for messages in &surfaces {
        let components = messages[1]["updateComponents"]["components"]
            .as_array()
            .unwrap();
        let mut ids: Vec<&str> = components
            .iter()
            .map(|c| c["id"].as_str().unwrap())
            .collect();
        for id in &ids {
            assert!(is_identifier(id), "{id} is not an identifier");
        }
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count, "two components share an id");
    }
    assert_eq!(
        component(&surfaces[0], "p_the_welcome")["component"],
        "Text"
    );
    assert_eq!(
        component(&surfaces[0], "p_root")["text"],
        "A part called root."
    );
}
