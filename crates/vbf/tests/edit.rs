//! Editing a file with JSON Patch (RFC 6902).

mod common;

use serde_json::json;
use vbf::EditError;

fn smallest() -> vbf::File {
    common::example("app-smallest.vbf.json")
}

#[test]
fn an_edit_changes_a_copy() {
    let file = common::example("restaurant-menu.vbf.json");
    let patch = json!([{ "op": "replace", "path": "/records/Item/1/price", "value": 2190 }]);
    let edited = file.edit(&patch).expect("the edit applies");
    assert_eq!(edited.records("Item")[1]["price"], 2190);
    assert_eq!(file.records("Item")[1]["price"], 3190);
}

#[test]
fn every_operation_of_rfc_6902_applies() {
    let patch = json!([
        { "op": "test", "path": "/parts/1/text", "value": "Hello, world." },
        { "op": "add", "path": "/parts/-", "value": { "id": "bye", "kind": "app:Text", "text": "Bye." } },
        { "op": "add", "path": "/parts/0/children/-", "value": "bye" },
        { "op": "copy", "from": "/parts/2", "path": "/parts/-" },
        { "op": "replace", "path": "/parts/3/id", "value": "again" },
        { "op": "move", "from": "/parts/3/text", "path": "/parts/3/note" },
        { "op": "remove", "path": "/parts/3" }
    ]);
    let edited = smallest().edit(&patch).expect("the edit applies");
    assert_eq!(
        edited.as_value()["parts"][0]["children"],
        json!(["hello", "bye"])
    );
    assert_eq!(
        edited.part("bye").and_then(|part| part.text("text")),
        Some("Bye.")
    );
    assert!(edited.part("again").is_none());
}

#[test]
fn a_failing_operation_changes_nothing() {
    let file = smallest();
    let patch = json!([
        { "op": "replace", "path": "/name", "value": "Changed" },
        { "op": "remove", "path": "/parts/9" }
    ]);
    let error = file.edit(&patch).unwrap_err();
    assert_eq!(error.operation(), Some(1));
    assert_eq!(file.name(), "Hello");
}

#[test]
fn a_test_that_does_not_hold_stops_the_edit() {
    let patch = json!([
        { "op": "test", "path": "/name", "value": "Another file" },
        { "op": "replace", "path": "/name", "value": "Changed" }
    ]);
    let error = smallest().edit(&patch).unwrap_err();
    assert_eq!(error.operation(), Some(0));
}

#[test]
fn something_that_is_not_a_patch_is_refused() {
    let error = smallest().edit(&json!({ "op": "add" })).unwrap_err();
    assert!(matches!(error, EditError::Patch(_)), "{error:?}");
    assert_eq!(error.operation(), None);
}

#[test]
fn an_edit_that_leaves_an_unreadable_file_is_refused() {
    let patch = json!([{ "op": "remove", "path": "/parts" }]);
    let error = smallest().edit(&patch).unwrap_err();
    assert!(matches!(error, EditError::Result(_)), "{error:?}");
}

#[test]
fn edit_errors_say_which_operation_failed() {
    let patch = json!([{ "op": "remove", "path": "/parts/9" }]);
    let error = smallest().edit(&patch).unwrap_err();
    assert!(error.to_string().starts_with("operation 0: "), "{error}");
}
