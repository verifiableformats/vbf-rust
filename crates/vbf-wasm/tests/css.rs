//! The CSS a web page asks for, as JSON text in and out: the same classes and rules the publisher writes.

use serde_json::{Value, json};
use vbf_wasm::{css_of_design, css_of_styles};

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).expect("the answer is JSON")
}

#[test]
fn a_design_gives_its_rules_and_the_fonts_to_link() {
    let design = json!({
        "variables": { "--ink": "#222" },
        "fonts": [{ "family": "Fraunces", "src": "https://fonts.googleapis.com/css2?family=Fraunces" }],
        "keyframes": { "rise": { "from": { "opacity": 0 }, "to": { "opacity": 1 } } }
    });
    let sheet = parsed(&css_of_design(&design.to_string(), "#vbf").expect("the design reads"));
    let css = sheet["css"].as_str().expect("css is text");
    assert!(css.contains("#vbf{--ink:#222}"), "{css}");
    assert!(css.contains("@keyframes rise"), "{css}");
    assert_eq!(
        sheet["links"],
        json!(["https://fonts.googleapis.com/css2?family=Fraunces"])
    );
}

#[test]
fn no_design_gives_no_rules() {
    let sheet = parsed(&css_of_design("null", "#vbf").expect("null reads"));
    assert_eq!(sheet, json!({ "css": "", "links": [] }));
}

#[test]
fn styles_give_classes_rules_and_the_conditions_to_follow() {
    let styles = json!([
        "title",
        { "gap": 16 },
        { "when": { "@path": "chosen" }, "style": { "outline": "2px solid" } }
    ]);
    let drawn =
        parsed(&css_of_styles(&styles.to_string(), "#vbf", "null").expect("the styles read"));
    let classes: Vec<&str> = drawn["classes"]
        .as_array()
        .expect("classes is a list")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(classes[0], "vbf-s-title");
    assert!(classes[1].starts_with("vbf-i-"), "{classes:?}");
    let css = drawn["css"].as_str().expect("css is text");
    assert!(css.contains("{gap:16px}"), "{css}");
    assert_eq!(drawn["conditions"][0]["path"], "chosen");
    assert!(
        drawn["conditions"][0]["name"]
            .as_str()
            .is_some_and(|name| name.starts_with("vbf-w-")),
        "{drawn}"
    );
}

#[test]
fn text_that_is_not_json_is_refused() {
    assert!(css_of_styles("[", "#vbf", "null").is_err());
    assert!(css_of_design("{", "#vbf").is_err());
}
