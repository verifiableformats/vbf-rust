//! Reading a file.

mod common;

use serde_json::json;
use vbf::{File, ReadError};

#[test]
fn reads_the_restaurant_example() {
    let file = common::example("restaurant-menu.vbf.json");
    assert_eq!(file.name(), "Corner Diner: menu with table orders and Pix");
    assert_eq!(file.uses(), vec!["app@0.1.0", "food@0.1.0"]);
    assert_eq!(file.needs(), vec!["orders", "payments"]);

    let screens: Vec<&str> = file.screens().iter().map(vbf::Part::id).collect();
    assert_eq!(screens, vec!["menu", "kitchen"]);
    assert_eq!(file.start_screen().map(|part| part.id()), Some("menu"));

    let cart = file.part("cart").expect("the cart part");
    assert_eq!(cart.kind(), "food:Cart");
    assert_eq!(cart.text("orders"), Some("Order"));
    assert!(file.part("nowhere").is_none());

    assert_eq!(file.entity_of_kind("food:MenuItem"), Some("Item"));
    assert_eq!(file.records("Item").len(), 6);
    assert_eq!(file.records("Order").len(), 0);
    assert_eq!(file.records("Nothing").len(), 0);
}

#[test]
fn every_example_reads() {
    for name in common::every_example() {
        let text = common::example_text(&name);
        assert!(File::from_json(&text).is_ok(), "{name} does not read");
    }
}

#[test]
fn text_that_is_not_json_is_refused() {
    assert!(matches!(
        File::from_json("{ not json"),
        Err(ReadError::Json(_))
    ));
}

#[test]
fn another_version_is_refused() {
    let value =
        json!({ "$schema": "vbf/9", "name": "x", "parts": [{ "id": "a", "kind": "app:Text" }] });
    assert_eq!(
        File::from_value(value).unwrap_err(),
        ReadError::Version(Some("vbf/9".into()))
    );
    let value = json!({ "name": "x", "parts": [] });
    assert_eq!(
        File::from_value(value).unwrap_err(),
        ReadError::Version(None)
    );
}

#[test]
fn a_file_without_parts_is_refused() {
    let value = json!({ "$schema": "vbf/0", "name": "x" });
    assert_eq!(
        File::from_value(value).unwrap_err(),
        ReadError::Shape {
            at: "/parts".into(),
            says: "a list of parts is required".into()
        }
    );
}

#[test]
fn a_part_without_an_id_or_a_kind_is_refused() {
    let value = json!({ "$schema": "vbf/0", "name": "x", "parts": [{ "kind": "app:Text" }] });
    assert_eq!(
        File::from_value(value).unwrap_err(),
        ReadError::Shape {
            at: "/parts/0/id".into(),
            says: "every part has a text id".into()
        }
    );
    let value = json!({ "$schema": "vbf/0", "name": "x", "parts": [{ "id": "a" }] });
    assert_eq!(
        File::from_value(value).unwrap_err(),
        ReadError::Shape {
            at: "/parts/0/kind".into(),
            says: "every part has a text kind".into()
        }
    );
}

#[test]
fn two_parts_with_one_id_are_refused() {
    let value = json!({ "$schema": "vbf/0", "name": "x", "parts": [
        { "id": "a", "kind": "app:Text", "text": "1" },
        { "id": "a", "kind": "app:Text", "text": "2" }
    ] });
    assert_eq!(
        File::from_value(value).unwrap_err(),
        ReadError::Shape {
            at: "/parts/1/id".into(),
            says: "the id a is already used".into()
        }
    );
}

#[test]
fn the_file_keeps_its_json() {
    let text = common::example_text("app-smallest.vbf.json");
    let file = File::from_json(&text).expect("reads");
    let again: serde_json::Value = serde_json::from_str(&text).expect("JSON");
    assert_eq!(file.as_value(), &again);
}

#[test]
fn read_errors_say_what_is_wrong() {
    assert_eq!(
        ReadError::Version(Some("vbf/9".into())).to_string(),
        "this is not a VBF 0 file: $schema is \"vbf/9\", and \"vbf/0\" is expected"
    );
    assert_eq!(
        ReadError::Shape {
            at: "/parts".into(),
            says: "a list of parts is required".into()
        }
        .to_string(),
        "/parts: a list of parts is required"
    );
}
