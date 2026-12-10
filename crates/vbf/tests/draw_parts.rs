//! Drawing the parts of the app and workspace packs: containers, fields, conditions and views of records.

mod common;

use serde_json::{Value, json};
use vbf::a2ui::{self, Options};
use vbf::{Language, Locale};

fn english() -> Options {
    Options::new(Locale::new(Language::English, "USD")).today("2026-12-10")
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

fn state(value: &Value) -> serde_json::Map<String, Value> {
    value.as_object().expect("an object").clone()
}

#[test]
fn containers_lay_out_their_children() {
    let file = common::example("app-form.vbf.json");
    let messages = a2ui::screen(&file, "home", &english()).expect("draws");
    assert_eq!(
        component(&messages, "p_tabs"),
        &json!({ "id": "p_tabs", "component": "Tabs",
                 "tabs": [{ "title": "All", "child": "p_tables" }, { "title": "New", "child": "p_new" }] })
    );
    assert_eq!(
        component(&messages, "p_new"),
        &json!({ "id": "p_new", "component": "Column", "children": ["p_new_label", "p_new_copy", "p_new_save"] })
    );

    let messages = a2ui::screen(&file, "edit", &english()).expect("draws");
    assert_eq!(
        component(&messages, "p_edit_card"),
        &json!({ "id": "p_edit_card", "component": "Card", "child": "p_edit_cardBody" })
    );
    assert_eq!(
        component(&messages, "p_edit_actions"),
        &json!({ "id": "p_edit_actions", "component": "Row",
                 "children": ["p_edit_save", "p_edit_remove", "p_edit_back"] })
    );
}

#[test]
fn a_screen_starts_with_its_state() {
    let file = common::example("app-form.vbf.json");
    let messages = a2ui::screen(&file, "edit", &english()).expect("draws");
    assert_eq!(
        data(&messages)["state"],
        json!({ "table": "", "label": "", "outdoor": false, "size": "two", "opens": "" })
    );
}

#[test]
fn fields_are_bound_to_the_state_and_show_their_checks() {
    let file = common::example("app-form.vbf.json");
    let messages = a2ui::screen(&file, "home", &english()).expect("draws");
    assert_eq!(
        component(&messages, "p_new_label"),
        &json!({ "id": "p_new_label", "component": "TextField", "label": "Label",
                 "value": { "@path": "/state/label" },
                 "@checks": [{ "condition": { "@path": "/parts/new-label/checks/0" }, "message": "Write a label." }] })
    );
    assert_eq!(
        data(&messages)["parts"]["new-label"]["checks"],
        json!([false])
    );

    let filled = english().state(state(&json!({ "label": "Patio", "copy": "" })));
    let messages = a2ui::screen(&file, "home", &filled).expect("draws");
    assert_eq!(
        data(&messages)["parts"]["new-label"]["checks"],
        json!([true])
    );
}

#[test]
fn a_choice_of_one_keeps_its_value_as_a_list_of_one() {
    let file = common::example("app-form.vbf.json");
    let messages = a2ui::screen(&file, "home", &english()).expect("draws");
    assert_eq!(
        component(&messages, "p_new_copy"),
        &json!({ "id": "p_new_copy", "component": "ChoicePicker", "label": "Copy from",
                 "variant": "mutuallyExclusive", "options": [{ "label": "Table 1", "value": "t1" }],
                 "value": { "@path": "/views/new-copy/value" } })
    );
    assert_eq!(data(&messages)["views"]["new-copy"], json!({ "value": [] }));

    let chosen = english().state(state(&json!({ "label": "", "copy": "t1" })));
    let messages = a2ui::screen(&file, "home", &chosen).expect("draws");
    assert_eq!(
        data(&messages)["views"]["new-copy"],
        json!({ "value": ["t1"] })
    );
}

#[test]
fn a_button_is_enabled_by_its_expression() {
    let file = common::example("app-form.vbf.json");
    let messages = a2ui::screen(&file, "home", &english()).expect("draws");
    assert_eq!(
        component(&messages, "p_new_save")["@checks"],
        json!([{ "condition": { "@path": "/parts/new-save/enabled" } }])
    );
    assert_eq!(
        data(&messages)["parts"]["new-save"]["enabled"],
        json!(false)
    );
}

#[test]
fn a_part_with_visible_shows_only_while_it_holds() {
    let file = common::example("app-form.vbf.json");
    let messages = a2ui::screen(&file, "edit", &english()).expect("draws");
    assert_eq!(
        component(&messages, "p_edit_photo"),
        &json!({ "id": "p_edit_photo", "component": "Column",
                 "children": { "path": "/parts/edit-photo/show", "componentId": "p_edit_photoShown" } })
    );
    assert_eq!(
        component(&messages, "p_edit_photoShown"),
        &json!({ "id": "p_edit_photoShown", "component": "Image", "url": { "@path": "/parts/edit-photo/url" },
                 "description": "A table outside" })
    );
    assert_eq!(data(&messages)["parts"]["edit-photo"]["show"], json!([]));

    let outdoor = english().state(state(&json!({ "outdoor": true })));
    let messages = a2ui::screen(&file, "edit", &outdoor).expect("draws");
    assert_eq!(data(&messages)["parts"]["edit-photo"]["show"], json!([{}]));
    assert_eq!(
        data(&messages)["parts"]["edit-photo"]["url"],
        "https://example.org/table.png"
    );
}

#[test]
fn check_boxes_dates_and_computed_texts() {
    let file = common::example("app-form.vbf.json");
    let options = english().state(state(&json!({ "label": "Patio" })));
    let messages = a2ui::screen(&file, "edit", &options).expect("draws");
    assert_eq!(
        component(&messages, "p_edit_outdoor"),
        &json!({ "id": "p_edit_outdoor", "component": "CheckBox", "label": "Outdoor",
                 "value": { "@path": "/state/outdoor" } })
    );
    assert_eq!(
        component(&messages, "p_edit_opens"),
        &json!({ "id": "p_edit_opens", "component": "DateTimeInput", "label": "Opens",
                 "value": { "@path": "/state/opens" }, "enableDate": true, "enableTime": true })
    );
    assert_eq!(
        component(&messages, "p_edit_note"),
        &json!({ "id": "p_edit_note", "component": "Text", "text": { "@path": "/parts/edit-note/text" } })
    );
    assert_eq!(
        data(&messages)["parts"]["edit-note"]["text"],
        "Editing Patio"
    );
}

#[test]
fn a_metric_shows_its_value() {
    let file = common::example("workspace-tasks.vbf.json");
    let messages = a2ui::screen(&file, "home", &english()).expect("draws");
    assert_eq!(
        component(&messages, "p_open"),
        &json!({ "id": "p_open", "component": "Card", "child": "p_openBody" })
    );
    assert_eq!(
        component(&messages, "p_openValue"),
        &json!({ "id": "p_openValue", "component": "Text", "text": { "@path": "/parts/open/value" } })
    );
    assert_eq!(data(&messages)["parts"]["open"]["value"], "## 1");
}

#[test]
fn a_board_has_a_lane_per_value_and_moves_cards_with_buttons() {
    let file = common::example("workspace-tasks.vbf.json");
    let tasks = json!({ "Task": [
        { "id": "t1", "title": "Plan", "status": "todo", "owner": "Ana" },
        { "id": "t2", "title": "Write", "status": "doing", "due": "2026-12-12" },
        { "id": "t3", "title": "Ship", "status": "done" }
    ] });
    let options = english().records(tasks.as_object().unwrap().clone());
    let messages = a2ui::screen(&file, "home", &options).expect("draws");
    assert_eq!(
        component(&messages, "p_board")["children"],
        json!(["p_boardLane0", "p_boardLane1", "p_boardLane2"])
    );
    assert_eq!(
        component(&messages, "p_boardLane1Cards")["children"],
        json!({ "path": "/parts/board/lanes/1/cards", "componentId": "p_boardCard" })
    );
    assert_eq!(
        component(&messages, "p_boardCardForwardButton")["action"],
        json!({ "event": { "name": "board.move", "context": { "record": { "@path": "record" }, "value": { "@path": "value" } } } })
    );
    let lanes = &data(&messages)["parts"]["board"]["lanes"];
    assert_eq!(lanes[0]["title"], "To do · 1");
    assert_eq!(
        lanes[0]["cards"][0],
        json!({ "id": "t1", "title": "Plan", "fields": "Ana", "back": [],
                "forward": [{ "record": "t1", "value": "doing", "label": "Doing\u{a0}→" }] })
    );
    assert_eq!(lanes[1]["cards"][0]["fields"], "Dec 12, 2026");
    assert_eq!(
        lanes[2]["cards"][0],
        json!({ "id": "t3", "title": "Ship", "fields": "", "forward": [],
                "back": [{ "record": "t3", "value": "doing", "label": "←\u{a0}Doing" }] })
    );
}

#[test]
fn a_table_lists_sorted_rows_and_filters_them_by_what_is_searched() {
    let file = common::example("workspace-tasks.vbf.json");
    let messages = a2ui::screen(&file, "home", &english()).expect("draws");
    assert_eq!(
        component(&messages, "p_tableSearch")["value"],
        json!({ "@path": "/views/table/query" })
    );
    let rows = data(&messages)["parts"]["table"]["rows"]
        .as_array()
        .expect("rows")
        .clone();
    assert_eq!(rows.len(), file.records("Task").len());
    let first = rows[0]["id"].as_str().expect("an id");
    let mut tasks: Vec<&Value> = file.records("Task").iter().collect();
    tasks.sort_by(|a, b| {
        a["due"]
            .as_str()
            .unwrap_or_default()
            .cmp(b["due"].as_str().unwrap_or_default())
    });
    let ascending = file.as_value()["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|part| part["id"] == "table")
        .unwrap()["sort"]["order"]
        == "asc";
    let expected = if ascending {
        tasks[0]
    } else {
        tasks[tasks.len() - 1]
    };
    assert_eq!(first, expected["id"]);

    let title = tasks[0]["title"].as_str().unwrap().to_owned();
    let views = json!({ "table": { "query": title.to_uppercase() } });
    let searched = english().views(views.as_object().unwrap().clone());
    let messages = a2ui::screen(&file, "home", &searched).expect("draws");
    let rows = data(&messages)["parts"]["table"]["rows"]
        .as_array()
        .expect("rows");
    assert!(
        rows.iter()
            .all(|row| row["c0"].as_str().unwrap().contains(&title)),
        "{rows:?}"
    );
}

#[test]
fn a_calendar_shows_the_month_of_today_in_weeks() {
    let file = common::example("workspace-tasks.vbf.json");
    let messages = a2ui::screen(&file, "home", &english()).expect("draws");
    let calendar = &data(&messages)["parts"]["calendar"];
    assert_eq!(calendar["title"], "### December 2026");
    let weeks = calendar["weeks"].as_array().expect("weeks");
    assert_eq!(weeks.len(), 5);
    let first: Vec<&str> = weeks[0]["days"]
        .as_array()
        .unwrap()
        .iter()
        .map(|day| day["number"].as_str().unwrap())
        .collect();
    assert_eq!(first, vec!["", "", "1", "2", "3", "4", "5"]);
    assert_eq!(
        weeks[1]["days"][6],
        json!({ "number": "12", "items": [{ "id": "t1", "title": "Write the brief" }] })
    );
    assert_eq!(
        component(&messages, "p_calendarWeek")["children"],
        json!({ "path": "days", "componentId": "p_calendarDay" })
    );
    let next = json!({ "calendar": { "month": "2027-01" } });
    let messages = a2ui::screen(
        &file,
        "home",
        &english().views(next.as_object().unwrap().clone()),
    )
    .expect("draws");
    assert_eq!(
        data(&messages)["parts"]["calendar"]["title"],
        "### January 2027"
    );
}

#[test]
fn a_linked_field_shows_its_record_and_a_labelled_value_its_words() {
    let file = common::example("content-content-panel.vbf.json");
    let messages = a2ui::screen(&file, "panel", &english()).expect("draws");
    let parts = &data(&messages)["parts"];
    let writing = &parts["pipeline"]["lanes"][1]["cards"][0];
    assert_eq!(writing["fields"], "Instagram · Ana");
    let rows = parts["all"]["rows"].as_array().expect("rows");
    let row = rows
        .iter()
        .find(|row| row["id"] == "p1")
        .expect("the row of p1");
    assert_eq!(row["c1"], "Instagram");
    assert_eq!(row["c2"], "Writing");
}

#[test]
fn a_list_shows_linked_records_by_name_and_values_by_label() {
    let file = common::example("core-links.vbf.json");
    let messages = a2ui::screen(&file, "home", &english()).expect("draws");
    let rows = data(&messages)["parts"]["books"]["rows"]
        .as_array()
        .expect("rows");
    assert_eq!(
        rows[0],
        json!({ "id": "b1", "title": "Dom Casmurro", "shelf": "Desk", "status": "Read" })
    );
    assert_eq!(rows[1]["shelf"], "");
    assert_eq!(rows[1]["status"], "To read");
}
