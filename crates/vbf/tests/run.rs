//! Running a file: a session draws screens, runs the actions people press and keeps the records.

mod common;

use serde_json::{Value, json};
use vbf::run::{RunError, Session};
use vbf::{Language, Locale};

fn session(name: &str) -> Session {
    Session::new(common::example(name), Locale::new(Language::English, "USD")).today("2026-12-10")
}

fn team() -> Value {
    json!({ "id": "ana", "role": "team" })
}

/// The data model of the surface the last messages created.
fn model(messages: &[Value]) -> Value {
    messages
        .iter()
        .rev()
        .find_map(|message| {
            let update = message.get("updateDataModel")?;
            (update["path"] == "/").then(|| update["value"].clone())
        })
        .expect("a whole data model")
}

fn surface_id(messages: &[Value]) -> String {
    messages
        .iter()
        .find_map(|message| message["createSurface"]["surfaceId"].as_str())
        .expect("a new surface")
        .to_owned()
}

#[test]
fn a_session_starts_on_the_screen_that_opens_first() {
    let mut session = session("content-content-panel.vbf.json");
    let outcome = session.start().expect("starts");
    assert_eq!(outcome.messages.len(), 3);
    assert_eq!(surface_id(&outcome.messages), "home#1");
    assert_eq!(session.screen(), Some("home"));
}

#[test]
fn going_to_a_screen_for_a_role_needs_that_role() {
    let mut session = session("content-content-panel.vbf.json");
    let outcome = session.start().expect("starts");
    let outcome = session
        .event("sign-in", &json!({}), &model(&outcome.messages))
        .expect("runs");
    assert!(
        outcome
            .messages
            .iter()
            .all(|message| message.get("createSurface").is_none())
    );
    assert_eq!(outcome.says, vec!["Sign in to open this screen."]);
    assert_eq!(session.screen(), Some("home"));

    let mut session = session_as_team();
    let outcome = session.start().expect("starts");
    let outcome = session
        .event("sign-in", &json!({}), &model(&outcome.messages))
        .expect("runs");
    assert_eq!(
        outcome.messages[0],
        json!({ "version": "1.0", "deleteSurface": { "surfaceId": "home#1" } })
    );
    assert_eq!(surface_id(&outcome.messages), "panel#2");
    assert_eq!(session.screen(), Some("panel"));
}

fn session_as_team() -> Session {
    session("content-content-panel.vbf.json").user(team())
}

/// A session of the content panel, on the panel.
fn on_the_panel() -> (Session, Value) {
    let mut session = session_as_team();
    let outcome = session.start().expect("starts");
    let outcome = session
        .event("sign-in", &json!({}), &model(&outcome.messages))
        .expect("runs");
    let model = model(&outcome.messages);
    (session, model)
}

#[test]
fn a_form_saves_a_new_record_and_goes_back() {
    let (mut session, panel) = on_the_panel();
    let posts = session.records()["Post"].as_array().unwrap().len();
    let outcome = session.event("add", &json!({}), &panel).expect("runs");
    let mut form = model(&outcome.messages);
    assert_eq!(form["state"]["status"], "idea");
    form["state"]["title"] = json!("Launch recap");
    form["views"]["new-channel"]["value"] = json!(["yt"]);

    let outcome = session.event("new-save", &json!({}), &form).expect("runs");
    assert!(outcome.saved);
    assert_eq!(session.screen(), Some("panel"));
    let saved = session.records()["Post"].as_array().unwrap();
    assert_eq!(saved.len(), posts + 1);
    let post = saved.last().unwrap();
    assert_eq!(post["title"], "Launch recap");
    assert_eq!(post["channel"], "yt");
    assert_eq!(post["status"], "idea");
    assert!(
        post.get("due").is_none(),
        "an empty value is left out: {post}"
    );
    assert!(post["id"].as_str().is_some_and(|id| !id.is_empty()));
    let panel = model(&outcome.messages);
    assert_eq!(panel["parts"]["count-making"]["value"], "## 2");
}

#[test]
fn a_link_is_written_only_to_a_record_there_is() {
    let (mut session, panel) = on_the_panel();
    let posts = session.records()["Post"].as_array().unwrap().len();
    let outcome = session.event("add", &json!({}), &panel).expect("runs");
    let mut form = model(&outcome.messages);
    form["state"]["title"] = json!("Launch recap");
    form["views"]["new-channel"]["value"] = json!(["tiktok"]);
    let outcome = session.event("new-save", &json!({}), &form).expect("runs");
    assert!(!outcome.saved);
    assert_eq!(outcome.says, vec!["The record it links to is not there."]);
    assert_eq!(session.records()["Post"].as_array().unwrap().len(), posts);
    assert_eq!(session.screen(), Some("new"));
}

#[test]
fn a_save_waits_until_the_checks_hold() {
    let (mut session, panel) = on_the_panel();
    let outcome = session.event("add", &json!({}), &panel).expect("runs");
    let form = model(&outcome.messages);
    let outcome = session.event("new-save", &json!({}), &form).expect("runs");
    assert!(!outcome.saved);
    assert_eq!(
        outcome.says,
        vec!["Give the post a title.", "Choose where it goes out."]
    );
    assert_eq!(session.screen(), Some("new"));
}

#[test]
fn a_card_moves_to_another_lane() {
    let (mut session, panel) = on_the_panel();
    let outcome = session
        .event(
            "pipeline.move",
            &json!({ "record": "p1", "value": "review" }),
            &panel,
        )
        .expect("runs");
    assert!(outcome.saved);
    let post = &session.records()["Post"][0];
    assert_eq!(post["status"], "review");
    // The same surface shows it: no new surface, a new data model.
    assert!(
        outcome
            .messages
            .iter()
            .all(|message| message.get("createSurface").is_none())
    );
    let panel = model(&outcome.messages);
    assert_eq!(
        panel["parts"]["pipeline"]["lanes"][2]["title"],
        "Review · 1"
    );
}

#[test]
fn opening_a_record_fills_the_next_screen_and_removing_it_goes_back() {
    let (mut session, panel) = on_the_panel();
    let outcome = session
        .event("pipeline", &json!({ "record": "p3" }), &panel)
        .expect("runs");
    let post = model(&outcome.messages);
    assert_eq!(session.screen(), Some("post"));
    assert_eq!(post["state"]["post"], "p3");
    assert_eq!(post["state"]["status"], "published");
    assert_eq!(post["views"]["post-channel"]["value"], json!(["yt"]));
    assert_eq!(post["parts"]["post-open"]["show"], json!([{}]));

    let outcome = session.event("post-open", &json!({}), &post).expect("runs");
    assert_eq!(
        outcome.open.as_deref(),
        Some("https://example.org/watch/plan")
    );

    let outcome = session
        .event("post-remove", &json!({}), &post)
        .expect("runs");
    assert!(outcome.saved);
    assert_eq!(session.screen(), Some("panel"));
    assert!(
        session.records()["Post"]
            .as_array()
            .unwrap()
            .iter()
            .all(|post| post["id"] != "p3")
    );
}

#[test]
fn a_change_of_the_state_updates_what_the_parts_show() {
    let (mut session, panel) = on_the_panel();
    let outcome = session.event("add", &json!({}), &panel).expect("runs");
    let mut form = model(&outcome.messages);
    assert_eq!(form["parts"]["new-save"]["enabled"], false);
    form["state"]["title"] = json!("Hello");
    form["views"]["new-channel"]["value"] = json!(["insta"]);
    let outcome = session.changed(&form).expect("runs");
    assert_eq!(outcome.messages.len(), 1);
    let update = &outcome.messages[0]["updateDataModel"];
    assert_eq!(update["path"], "/parts");
    assert_eq!(update["value"]["new-save"]["enabled"], true);
    assert_eq!(update["value"]["new-title"]["checks"], json!([true]));
}

#[test]
fn set_changes_the_state_and_the_state_comes_back_with_back() {
    let mut session = session("core-actions.vbf.json").user(json!({ "id": "bo", "role": "staff" }));
    let outcome = session.start().expect("starts");
    let outcome = session
        .event("add", &json!({}), &model(&outcome.messages))
        .expect("runs");
    assert_eq!(session.screen(), Some("info"));
    assert_eq!(session.records()["Table"].as_array().unwrap().len(), 2);
    let outcome = session
        .event("back", &json!({}), &model(&outcome.messages))
        .expect("runs");
    assert_eq!(session.screen(), Some("home"));
    assert_eq!(model(&outcome.messages)["state"]["added"], true);
}

#[test]
fn records_are_written_only_by_the_roles_that_may() {
    let mut session = session("core-actions.vbf.json");
    let outcome = session.start().expect("starts");
    let outcome = session
        .event("add", &json!({}), &model(&outcome.messages))
        .expect("runs");
    assert!(!outcome.saved);
    assert_eq!(outcome.says, vec!["You may not change these records."]);
    assert_eq!(session.records()["Table"].as_array().unwrap().len(), 1);
    assert_eq!(session.screen(), Some("home"));
}

#[test]
fn a_calendar_moves_by_months() {
    let mut session = session("workspace-tasks.vbf.json");
    let outcome = session.start().expect("starts");
    let outcome = session
        .event(
            "calendar.month",
            &json!({ "shift": 1 }),
            &model(&outcome.messages),
        )
        .expect("runs");
    assert_eq!(
        model(&outcome.messages)["parts"]["calendar"]["title"],
        "### January 2027"
    );
}

#[test]
fn an_event_no_part_sends_is_an_error() {
    let mut session = session("workspace-tasks.vbf.json");
    let outcome = session.start().expect("starts");
    assert_eq!(
        session.event("nothing", &json!({}), &model(&outcome.messages)),
        Err(RunError::NoPart("nothing".into()))
    );
}

#[test]
fn opening_a_modal_changes_nothing() {
    let mut session = session("app-parts.vbf.json");
    let start = session.start().expect("starts");
    let outcome = session
        .event("more", &json!({}), &model(&start.messages))
        .expect("runs");
    assert!(!outcome.saved);
    assert_eq!(outcome.says, Vec::<String>::new());
    assert!(
        outcome
            .messages
            .iter()
            .all(|message| message.get("createSurface").is_none())
    );
}

#[test]
fn a_button_drawn_for_each_record_acts_on_its_record() {
    let mut session = session("app-cards.vbf.json");
    let outcome = session.start().expect("starts");
    let outcome = session
        .event(
            "dish-add",
            &json!({ "record": "d3" }),
            &model(&outcome.messages),
        )
        .expect("runs");
    assert_eq!(model(&outcome.messages)["state"]["picked"], "d3");
}

#[test]
fn remove_with_where_removes_every_record_that_matches() {
    let mut session = session("core-actions.vbf.json").user(json!({ "id": "bo", "role": "staff" }));
    let outcome = session.start().expect("starts");
    let outcome = session
        .event("add", &json!({}), &model(&outcome.messages))
        .expect("runs");
    let outcome = session
        .event("back", &json!({}), &model(&outcome.messages))
        .expect("runs");
    let outcome = session
        .event("add", &json!({}), &model(&outcome.messages))
        .expect("runs");
    let outcome = session
        .event("back", &json!({}), &model(&outcome.messages))
        .expect("runs");
    assert_eq!(session.records()["Table"].as_array().unwrap().len(), 3);
    let outcome = session
        .event("clear", &json!({}), &model(&outcome.messages))
        .expect("runs");
    assert!(outcome.saved);
    assert_eq!(
        session.records()["Table"],
        json!([{ "id": "t1", "label": "Table 1" }])
    );

    // Nothing left to remove is not a failure.
    let outcome = session
        .event("clear", &json!({}), &model(&outcome.messages))
        .expect("runs");
    assert_eq!(outcome.says, Vec::<String>::new());
}

#[test]
fn remove_with_where_needs_a_role_that_may_write() {
    let mut session = session("core-actions.vbf.json");
    let outcome = session.start().expect("starts");
    let outcome = session
        .event("clear", &json!({}), &model(&outcome.messages))
        .expect("runs");
    assert_eq!(outcome.says, vec!["You may not change these records."]);
}
