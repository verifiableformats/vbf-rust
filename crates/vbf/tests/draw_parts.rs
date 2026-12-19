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
                 "children": { "path": "/parts/edit-photo/show", "componentId": "p_edit_photoShown" },
                 "@metadata": { "extensions": { "vbf_visible": true } } })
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
        &json!({ "id": "p_open", "component": "Card", "child": "p_openBody",
                 "@metadata": { "extensions": { "vbf_style": [
                     { "padding": 16, "borderRadius": 16, "backgroundColor": "#eef6f1" }
                 ] } } })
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

fn styles(component: &Value) -> &Value {
    &component["@metadata"]["extensions"]["vbf_style"]
}

#[test]
fn the_surface_carries_the_design_and_each_part_its_styles() {
    let file = common::example("app-styled.vbf.json");
    let messages = a2ui::screen(&file, "home", &english()).expect("draws");
    let design = &messages[0]["createSurface"]["metadata"]["extensions"]["vbf_design"];
    assert_eq!(design["variables"]["--leaf"], json!("#0b5d3b"));
    assert_eq!(
        design["variables"]["@media (prefers-color-scheme: dark)"]["--leaf"],
        json!("#5fd39a")
    );
    assert_eq!(design["app"]["backgroundColor"], json!("var(--ground)"));
    assert_eq!(design["styles"]["title"]["fontSize"], json!(40));
    assert_eq!(design["styles"]["app:Button"]["borderRadius"], json!(999));
    assert_eq!(design["keyframes"]["rise"]["to"], json!({ "opacity": 1 }));
    assert_eq!(design["fonts"][0]["family"], json!("Fraunces"));
    assert!(
        design.get("kinds").is_none(),
        "the kinds' styles are named styles"
    );

    assert_eq!(styles(component(&messages, "p_heading")), &json!(["title"]));
    assert_eq!(
        styles(component(&messages, "p_walk")),
        &json!(["habit", { "gap": 16 }])
    );
    assert_eq!(
        styles(component(&messages, "p_walk_icon")),
        &json!([{ "color": "var(--leaf)" }])
    );
    assert_eq!(
        styles(component(&messages, "p_moreTrigger")),
        &json!(["app:Button"])
    );
    assert!(
        component(&messages, "p_walk_text")
            .get("@metadata")
            .is_none(),
        "a part without a style carries none"
    );
}

#[test]
fn a_file_without_a_design_draws_without_one() {
    let file = common::example("app-smallest.vbf.json");
    let messages = a2ui::screen(&file, "home", &english()).expect("draws");
    assert!(messages[0]["createSurface"].get("metadata").is_none());
}

#[test]
fn icons_dividers_sliders_media_and_modals() {
    let file = common::example("app-parts.vbf.json");
    let messages = a2ui::screen(&file, "home", &english()).expect("draws");
    assert_eq!(
        component(&messages, "p_star"),
        &json!({ "id": "p_star", "component": "Icon", "name": "star",
                 "@accessibility": { "label": "Favourite" } })
    );
    assert_eq!(
        component(&messages, "p_line"),
        &json!({ "id": "p_line", "component": "Divider", "axis": "horizontal" })
    );
    assert_eq!(
        component(&messages, "p_volume"),
        &json!({ "id": "p_volume", "component": "Slider", "label": "Volume", "min": 0, "max": 10, "steps": 10,
                 "value": { "@path": "/state/volume" } })
    );
    assert_eq!(
        component(&messages, "p_clip"),
        &json!({ "id": "p_clip", "component": "Video", "url": { "@path": "/parts/clip/url" } })
    );
    assert_eq!(
        component(&messages, "p_song"),
        &json!({ "id": "p_song", "component": "AudioPlayer", "url": { "@path": "/parts/song/url" },
                 "description": "A song" })
    );
    assert_eq!(
        data(&messages)["parts"]["clip"]["url"],
        json!("https://example.com/clip.mp4")
    );
    assert_eq!(
        component(&messages, "p_more"),
        &json!({ "id": "p_more", "component": "Modal", "trigger": "p_moreTrigger", "content": "p_moreContent" })
    );
    assert_eq!(
        component(&messages, "p_moreTrigger")["component"],
        json!("Button")
    );
    assert_eq!(
        component(&messages, "p_moreContent"),
        &json!({ "id": "p_moreContent", "component": "Column", "children": ["p_about"] })
    );
}

#[test]
fn words_a_file_writes_are_shown_as_written_never_as_markdown() {
    let file = vbf::File::from_value(json!({
            "$schema": "vbf/0", "name": "Marks", "uses": ["app@0.1.0"],
            "parts": [
                { "id": "home", "kind": "app:Screen", "title": "#1 pick", "start": true,
                  "children": ["plus", "first", "sale", "plain", "under"] },
                { "id": "plus", "kind": "app:Button", "label": "+", "on": { "back": true } },
                { "id": "first", "kind": "app:Text", "text": "1. Start here" },
                { "id": "sale", "kind": "app:Text", "text": "*sale* <b>now</b>" },
                { "id": "plain", "kind": "app:Text", "text": "Small steps, every day." },
                { "id": "under", "kind": "app:Text", "value": { "expr": "'snake_case - [x]'" } }
            ]
    }))
    .expect("reads");
    let messages = a2ui::screen(&file, "home", &english()).expect("draws");
    assert_eq!(component(&messages, "p_plusLabel")["text"], json!("\\+"));
    assert_eq!(
        component(&messages, "p_first")["text"],
        json!("1\\. Start here")
    );
    assert_eq!(
        component(&messages, "p_sale")["text"],
        json!("\\*sale\\* \\<b\\>now\\</b\\>")
    );
    assert_eq!(
        component(&messages, "p_plain")["text"],
        json!("Small steps, every day.")
    );
    assert_eq!(
        data(&messages)["parts"]["under"]["text"],
        json!("snake\\_case - \\[x\\]")
    );
    let title = messages[1]["updateComponents"]["components"]
        .as_array()
        .expect("components")
        .iter()
        .find(|component| {
            component["text"]
                .as_str()
                .is_some_and(|text| text.contains("pick"))
        })
        .expect("the title");
    assert_eq!(title["text"], json!("# \\#1 pick"));
}

#[test]
fn a_part_shown_on_a_condition_inside_a_template_still_reads_its_row() {
    // The button sits in a column shown only for dear dishes. The column repeats over its `show` list, so A2UI reads
    // the paths inside it from the one entry of that list: the entry carries the row's record and parts.
    let mut value: Value =
        serde_json::from_str(&common::example_text("app-cards.vbf.json")).expect("json");
    let parts = value["parts"].as_array_mut().expect("parts");
    let card = parts
        .iter_mut()
        .find(|part| part["id"] == "dish")
        .expect("the card");
    card["children"] = json!(["dish-name", "dish-price", "dish-actions"]);
    parts.push(
        json!({ "id": "dish-actions", "kind": "app:Column", "children": ["dish-add"],
                       "visible": { "expr": "item.price > 2000" } }),
    );
    let file = vbf::File::from_value(value).expect("reads");
    let messages = a2ui::screen(&file, "home", &english()).expect("draws");

    assert_eq!(
        component(&messages, "p_dish_actions")["children"],
        json!({ "path": "parts/dish-actions/show", "componentId": "p_dish_actionsShown" })
    );
    assert_eq!(
        component(&messages, "p_dish_add")["action"],
        json!({ "event": { "name": "dish-add", "context": { "record": { "@path": "id" } } } })
    );
    let rows = data(&messages)["parts"]["dishes"]["rows"]
        .as_array()
        .expect("rows")
        .clone();
    let shown = |row: &Value| row["parts"]["dish-actions"]["show"].clone();
    // Risotto (d2) and Tart (d3) cost more than 20; Soup (d1) does not.
    assert_eq!(rows[0]["id"], "d2");
    assert_eq!(shown(&rows[0])[0]["id"], "d2");
    assert_eq!(
        shown(&rows[0])[0]["parts"]["dish-add"],
        rows[0]["parts"]["dish-add"]
    );
    assert!(
        shown(&rows[0])[0]["parts"].get("dish-name").is_none(),
        "only the parts inside the column"
    );
    assert_eq!(rows[2]["id"], "d1");
    assert_eq!(shown(&rows[2]), json!([]));
}

#[test]
fn a_list_draws_each_record_with_its_template_filtered_and_sorted() {
    let file = common::example("app-cards.vbf.json");
    let messages = a2ui::screen(&file, "home", &english()).expect("draws");
    assert_eq!(
        component(&messages, "p_dishes"),
        &json!({ "id": "p_dishes", "component": "Column", "children": ["p_dishesRows", "p_dishesEmpty"],
                 "@metadata": { "extensions": { "vbf_visible": true } } })
    );
    let rows = component(&messages, "p_dishesRows");
    assert_eq!(rows["component"], "List");
    assert_eq!(
        rows["children"],
        json!({ "path": "/parts/dishes/rows", "componentId": "p_dish" })
    );
    assert!(
        rows["@metadata"]["extensions"]["vbf_style"].is_array(),
        "the list itself carries the style"
    );
    assert_eq!(component(&messages, "p_dish")["component"], "Card");
    assert_eq!(component(&messages, "p_dish")["child"], "p_dishBody");
    assert_eq!(
        component(&messages, "p_dish_name"),
        &json!({ "id": "p_dish_name", "component": "Text", "text": { "@path": "parts/dish-name/text" } })
    );
    assert_eq!(
        component(&messages, "p_dish_add")["action"],
        json!({ "event": { "name": "dish-add", "context": { "record": { "@path": "id" } } } })
    );
    assert_eq!(
        component(&messages, "p_dishesEmptyText"),
        &json!({ "id": "p_dishesEmptyText", "component": "Text", "text": "No dish has that name." })
    );

    let names = |messages: &[Value]| -> Vec<Value> {
        data(messages)["parts"]["dishes"]["rows"]
            .as_array()
            .expect("rows")
            .iter()
            .map(|row| row["parts"]["dish-name"]["text"].clone())
            .collect()
    };
    assert_eq!(names(&messages), vec!["Risotto", "Tart", "Soup"]);
    assert_eq!(data(&messages)["parts"]["dishes"]["rows"][0]["id"], "d2");
    assert_eq!(data(&messages)["parts"]["dishes"]["empty"], json!([]));

    let search = english().state(state(&json!({ "search": "o" })));
    let messages = a2ui::screen(&file, "home", &search).expect("draws");
    assert_eq!(names(&messages), vec!["Risotto", "Soup"]);

    let none = english().state(state(&json!({ "search": "zzz" })));
    let messages = a2ui::screen(&file, "home", &none).expect("draws");
    assert_eq!(names(&messages), Vec::<Value>::new());
    assert_eq!(data(&messages)["parts"]["dishes"]["empty"], json!([{}]));
    assert_eq!(
        component(&messages, "p_dish_name")["text"],
        json!({ "@path": "parts/dish-name/text" }),
        "the template is drawn even while no record is shown"
    );
}

#[test]
fn a_list_stops_at_its_limit() {
    let mut value: Value =
        serde_json::from_str(&common::example_text("app-cards.vbf.json")).expect("json");
    value["parts"][2]["limit"] = json!(2);
    value["parts"][2]["sort"] = json!({ "by": "name" });
    let file = vbf::File::from_value(value).expect("reads");
    let messages = a2ui::screen(&file, "home", &english()).expect("draws");
    let ids: Vec<Value> = data(&messages)["parts"]["dishes"]["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| row["id"].clone())
        .collect();
    assert_eq!(ids, vec![json!("d2"), json!("d1")]);
}

#[test]
fn a_style_with_a_condition_holds_only_for_the_rows_where_it_is_true() {
    let file = common::example("app-cards.vbf.json");
    let picked = english().state(state(&json!({ "picked": "d3" })));
    let messages = a2ui::screen(&file, "home", &picked).expect("draws");
    assert_eq!(
        component(&messages, "p_dish")["@metadata"]["extensions"]["vbf_style"],
        json!([{ "padding": 16 },
               { "when": { "@path": "parts/dish/when/0" }, "style": { "outline": "2px solid currentColor" } }])
    );
    let rows = data(&messages)["parts"]["dishes"]["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| (row["id"].clone(), row["parts"]["dish"]["when"].clone()))
        .collect::<Vec<_>>();
    assert_eq!(
        rows,
        vec![
            (json!("d2"), json!([false])),
            (json!("d3"), json!([true])),
            (json!("d1"), json!([false]))
        ]
    );
}

#[test]
fn a_screen_may_leave_its_title_out_and_a_search_box_its_label() {
    let file = common::example("app-parts.vbf.json");
    let messages = a2ui::screen(&file, "home", &english()).expect("draws");
    let root = component(&messages, "root");
    assert!(
        !root["children"]
            .as_array()
            .expect("children")
            .contains(&json!("p_homeTitle"))
    );

    let file = common::example("app-cards.vbf.json");
    let messages = a2ui::screen(&file, "home", &english()).expect("draws");
    assert_eq!(
        component(&messages, "p_search"),
        &json!({ "id": "p_search", "component": "TextField", "label": "Search", "placeholder": "Search the menu",
                 "value": { "@path": "/state/search" },
                 "@metadata": { "extensions": { "vbf_label_hidden": true } } })
    );
}

#[test]
fn a_button_stands_out_as_its_variant_says() {
    let file = common::example("app-form.vbf.json");
    let messages = a2ui::screen(&file, "edit", &english()).expect("draws");
    assert_eq!(component(&messages, "p_edit_save")["variant"], "primary");
    assert_eq!(component(&messages, "p_edit_back")["variant"], "borderless");
    assert!(
        component(&messages, "p_edit_remove")
            .get("variant")
            .is_none()
    );
}

#[test]
fn a_button_shows_an_icon_and_computed_words_and_an_icon_may_be_drawn() {
    let file = common::example("app-shop.vbf.json");
    let place = Options::new(Locale::new(Language::Portuguese, "BRL"));
    let messages = a2ui::screen(&file, "home", &place).expect("draws");
    let bag = json!({ "svgPath": "M6 7h12l-1 13H7L6 7zm3 0a3 3 0 0 1 6 0" });

    // Icon and words, side by side; the words come from the expression.
    assert_eq!(component(&messages, "p_cart")["child"], "p_cartFace");
    assert_eq!(
        component(&messages, "p_cartFace"),
        &json!({ "id": "p_cartFace", "component": "Row", "children": ["p_cartIcon", "p_cartLabel"],
                 "align": "center" })
    );
    assert_eq!(
        component(&messages, "p_cartIcon"),
        &json!({ "id": "p_cartIcon", "component": "Icon", "name": bag })
    );
    assert_eq!(
        component(&messages, "p_cartLabel")["text"],
        json!({ "@path": "/parts/cart/label" })
    );
    assert_eq!(data(&messages)["parts"]["cart"]["label"], "Cart (0)");

    // The icon alone, its words kept for assistive technology.
    let saved = component(&messages, "p_saved");
    assert_eq!(saved["child"], "p_savedIcon");
    assert_eq!(saved["@accessibility"], json!({ "label": "Saved" }));
    assert_eq!(saved["variant"], "borderless");
    assert_eq!(component(&messages, "p_savedIcon")["name"], "favorite");

    // Prices are written as the place writes money.
    let prices: Vec<Value> = data(&messages)["parts"]["items"]["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| row["parts"]["item-price"]["text"].clone())
        .collect();
    assert_eq!(prices, vec![json!("R$ 89,90"), json!("R$ 189,00")]);

    let basket = a2ui::screen(&file, "basket", &place).expect("draws");
    assert_eq!(component(&basket, "p_drawn")["name"], bag);
    assert_eq!(data(&basket)["parts"]["total"]["text"], "Total R$ 0,00");
}
