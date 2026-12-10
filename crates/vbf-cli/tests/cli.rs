//! The `vbf` command, run as a person runs it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn vbf(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_vbf"))
        .args(args)
        .current_dir(root())
        .output()
        .expect("vbf runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

const MENU: &str = "examples/restaurant-menu.vbf.json";

#[test]
fn screen_prints_the_a2ui_messages() {
    let output = vbf(&[
        "screen",
        MENU,
        "menu",
        "--lang",
        "pt-BR",
        "--currency",
        "BRL",
        "--table",
        "t2",
    ]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let messages: Value = serde_json::from_str(&stdout(&output)).expect("JSON");
    assert_eq!(messages.as_array().map(Vec::len), Some(3));
    assert_eq!(messages[0]["createSurface"]["surfaceId"], "menu");
    assert_eq!(
        messages[2]["updateDataModel"]["value"]["parts"]["cart"]["table"],
        "Table 2"
    );
}

#[test]
fn item_prints_the_surface_of_one_item() {
    let output = vbf(&["item", MENU, "dishes", "burger", "--currency", "USD"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let messages: Value = serde_json::from_str(&stdout(&output)).expect("JSON");
    assert_eq!(messages[0]["createSurface"]["surfaceId"], "dishes.item");
}

#[test]
fn screen_needs_a_currency() {
    let output = vbf(&["screen", MENU, "menu"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("--currency"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn screen_says_what_it_cannot_draw() {
    let output = vbf(&["screen", MENU, "welcome", "--currency", "BRL"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        format!("{MENU}: the part welcome is not a screen\n")
    );
}

#[test]
fn explain_prints_the_file_in_words() {
    let output = vbf(&["explain", MENU, "--lang", "pt-BR"]);
    assert_eq!(output.status.code(), Some(0));
    let expected =
        fs::read_to_string(root().join("crates/vbf/tests/expected/restaurant-menu.pt-BR.txt"))
            .unwrap();
    assert_eq!(stdout(&output), expected);
}

#[test]
fn an_unknown_language_is_refused() {
    let output = vbf(&["explain", MENU, "--lang", "fr"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("en, pt-BR"), "{}", stderr(&output));
}

#[test]
fn edit_prints_the_edited_file() {
    let dir = std::env::temp_dir().join(format!("vbf-cli-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let patch = dir.join("price.json");
    fs::write(
        &patch,
        r#"[{ "op": "replace", "path": "/records/Item/1/price", "value": 2190 }]"#,
    )
    .unwrap();
    let output = vbf(&["edit", MENU, patch.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let edited: Value = serde_json::from_str(&stdout(&output)).expect("JSON");
    assert_eq!(edited["records"]["Item"][1]["price"], 2190);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_edit_that_fails_changes_nothing_and_says_why() {
    let dir = std::env::temp_dir().join(format!("vbf-cli-fail-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let patch = dir.join("bad.json");
    fs::write(&patch, r#"[{ "op": "remove", "path": "/parts/99" }]"#).unwrap();
    let before = fs::read_to_string(root().join(MENU)).unwrap();
    let output = vbf(&["edit", MENU, patch.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).starts_with(&format!("{MENU}: operation 0: ")),
        "{}",
        stderr(&output)
    );
    assert_eq!(fs::read_to_string(root().join(MENU)).unwrap(), before);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_file_that_does_not_read_is_reported() {
    let output = vbf(&["explain", "README.md"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).starts_with("README.md: this is not JSON: "),
        "{}",
        stderr(&output)
    );
    let output = vbf(&["explain", "nowhere.vbf.json"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).starts_with("nowhere.vbf.json: "),
        "{}",
        stderr(&output)
    );
}
