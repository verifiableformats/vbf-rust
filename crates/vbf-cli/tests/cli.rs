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

const SITE: &str = "examples/site-roastery.vbf.json";

/// A new empty folder for one test, under the system's temporary folder.
fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("vbf-cli-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("the scratch folder is made");
    folder
}

/// The smallest PNG: one pixel, 1 by 1.
const PIXEL: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89,
];

/// The roastery site beside its pictures, in a folder of its own.
fn roastery(folder: &Path) -> PathBuf {
    let file = folder.join("site.vbf.json");
    fs::copy(root().join(SITE), &file).expect("the example is copied");
    fs::create_dir_all(folder.join("images")).expect("the images folder is made");
    for picture in ["images/icon.png", "images/bags.jpg"] {
        fs::write(folder.join(picture), PIXEL).expect("the picture is written");
    }
    file
}

fn text(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

#[test]
fn publish_writes_the_pages_the_sheet_and_the_pictures() {
    let folder = scratch("publish");
    let file = roastery(&folder);
    let out = folder.join("public");
    let output = vbf(&[
        "publish",
        file.to_str().unwrap(),
        out.to_str().unwrap(),
        "--currency",
        "BRL",
        "--lang",
        "pt-BR",
        "--address",
        "https://example.org",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let home = text(&out.join("index.html"));
    assert!(home.starts_with("<!doctype html>"), "{home}");
    assert!(home.contains("<html lang=\"pt-BR\">"), "{home}");
    assert!(home.contains("width=\"1\" height=\"1\""), "{home}");
    assert!(out.join("about/index.html").is_file());
    assert!(out.join("404.html").is_file());
    assert!(text(&out.join("site.css")).contains(":root"));
    assert!(text(&out.join("sitemap.xml")).contains("https://example.org/about/"));
    assert!(text(&out.join("robots.txt")).contains("Sitemap: https://example.org/sitemap.xml"));
    assert_eq!(fs::read(out.join("images/bags.jpg")).unwrap(), PIXEL);
    assert_eq!(fs::read(out.join("images/icon.png")).unwrap(), PIXEL);
    assert!(
        stdout(&output).contains("index.html"),
        "{}",
        stdout(&output)
    );
}

#[test]
fn publish_in_preview_marks_parts_and_keeps_search_engines_out() {
    let folder = scratch("preview");
    let file = roastery(&folder);
    let out = folder.join("preview");
    let output = vbf(&[
        "publish",
        file.to_str().unwrap(),
        out.to_str().unwrap(),
        "--currency",
        "BRL",
        "--preview",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let home = text(&out.join("index.html"));
    assert!(home.contains("data-vbf-part="), "{home}");
    assert!(home.contains("noindex"), "{home}");
    assert!(!out.join("sitemap.xml").exists());
}

#[test]
fn publish_refuses_a_folder_that_already_holds_files() {
    let folder = scratch("full");
    let file = roastery(&folder);
    let output = vbf(&[
        "publish",
        file.to_str().unwrap(),
        folder.to_str().unwrap(),
        "--currency",
        "BRL",
    ]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("not empty"), "{}", stderr(&output));
    assert!(!folder.join("index.html").exists());
}

#[test]
fn publish_says_which_picture_is_missing_and_writes_nothing() {
    let folder = scratch("missing");
    let file = roastery(&folder);
    fs::remove_file(folder.join("images/bags.jpg")).unwrap();
    let out = folder.join("public");
    let output = vbf(&[
        "publish",
        file.to_str().unwrap(),
        out.to_str().unwrap(),
        "--currency",
        "BRL",
    ]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("images/bags.jpg"),
        "{}",
        stderr(&output)
    );
    assert!(!out.join("index.html").exists());
}

#[test]
fn publish_refuses_an_address_that_is_not_https() {
    let folder = scratch("address");
    let file = roastery(&folder);
    let out = folder.join("public");
    let output = vbf(&[
        "publish",
        file.to_str().unwrap(),
        out.to_str().unwrap(),
        "--currency",
        "BRL",
        "--address",
        "http://example.org",
    ]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("https"), "{}", stderr(&output));
}

#[test]
fn publish_takes_the_currency_from_the_design_or_asks_for_it() {
    let folder = scratch("currency");
    let file = roastery(&folder);
    let out = folder.join("public");
    let asked = vbf(&["publish", file.to_str().unwrap(), out.to_str().unwrap()]);
    assert!(!asked.status.success());
    assert!(stderr(&asked).contains("--currency"), "{}", stderr(&asked));

    let mut site: Value = serde_json::from_str(&text(&file)).unwrap();
    let design = site["parts"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|part| part["kind"] == "app:Design")
        .unwrap();
    design["currency"] = "BRL".into();
    design["language"] = "pt-BR".into();
    fs::write(&file, site.to_string()).unwrap();
    let output = vbf(&["publish", file.to_str().unwrap(), out.to_str().unwrap()]);
    assert!(output.status.success(), "{}", stderr(&output));
    let home = text(&out.join("index.html"));
    assert!(home.contains("<html lang=\"pt-BR\">"), "{home}");
    assert!(home.contains("R$ 49,90"), "{home}");
}
