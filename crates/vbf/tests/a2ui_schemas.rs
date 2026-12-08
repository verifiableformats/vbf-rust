//! Every surface drawn from every example passes the A2UI 1.0 schemas and the basic catalog.
//!
//! The schemas come from the npm package `@a2ui/web_core`: run `scripts/fetch-a2ui.sh` once before the tests.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use jsonschema::{Registry, Validator};
use serde_json::Value;
use vbf::a2ui::{self, Options};
use vbf::{Language, Locale};

const BASE: &str = "https://a2ui.org/specification/v1_0/";

fn schemas() -> PathBuf {
    let dir = common::root().join("target/a2ui");
    assert!(
        dir.join("agent_to_renderer.json").is_file(),
        "the A2UI schemas are missing: run scripts/fetch-a2ui.sh first"
    );
    dir
}

fn read(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).expect("a schema")).expect("JSON")
}

fn registry() -> (Registry<'static>, Value) {
    let dir = schemas();
    let common_types = read(&dir.join("common_types.json"));
    let catalog = read(&dir.join("catalogs/basic/catalog.json"));
    let registry = Registry::new()
        .add(format!("{BASE}common_types.json"), common_types.clone())
        .and_then(|builder| {
            builder.add(
                format!("{BASE}catalogs/basic/common_types.json"),
                common_types,
            )
        })
        .and_then(|builder| builder.add(format!("{BASE}catalog.json"), catalog))
        .and_then(jsonschema::RegistryBuilder::prepare)
        .expect("the A2UI schemas load");
    (registry, read(&dir.join("agent_to_renderer.json")))
}

fn validator<'a>(registry: &'a Registry<'a>, envelope: &Value) -> Validator {
    jsonschema::options()
        .with_registry(registry)
        .build(envelope)
        .expect("the A2UI schemas compile")
}

fn check(validator: &Validator, what: &str, messages: &[Value], failures: &mut Vec<String>) {
    for (index, message) in messages.iter().enumerate() {
        for error in validator.iter_errors(message) {
            failures.push(format!(
                "{what}, message {index}: {error} at {}",
                error.instance_path()
            ));
        }
    }
}

#[test]
fn every_drawn_surface_passes_the_a2ui_schemas() {
    let (registry, envelope) = registry();
    let validator = validator(&registry, &envelope);
    let mut failures = Vec::new();
    let mut surfaces = 0;
    for name in common::every_example() {
        let file = common::example(&name);
        for language in [Language::English, Language::Portuguese] {
            let options = Options::new(Locale::new(language, "BRL")).table("t1");
            for screen in file.screens() {
                let messages = a2ui::screen(&file, screen.id(), &options).expect("draws");
                check(
                    &validator,
                    &format!("{name} screen {}", screen.id()),
                    &messages,
                    &mut failures,
                );
                surfaces += 1;
            }
            for menu in file.parts().filter(|part| part.kind() == "food:Menu") {
                for record in file.records(menu.text("items").expect("items")) {
                    let id = record["id"].as_str().expect("id");
                    let messages = a2ui::item(&file, menu.id(), id, &options).expect("draws");
                    check(
                        &validator,
                        &format!("{name} item {id}"),
                        &messages,
                        &mut failures,
                    );
                    surfaces += 1;
                }
            }
        }
    }
    assert!(surfaces > 20, "only {surfaces} surfaces were drawn");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_schemas_catch_a_broken_surface() {
    let (registry, envelope) = registry();
    let validator = validator(&registry, &envelope);
    let broken = serde_json::json!({ "version": "1.0", "updateComponents": { "surfaceId": "s",
        "components": [{ "id": "root", "component": "Text", "text": "Hi", "variant": "headline" }] } });
    assert!(!validator.is_valid(&broken));
}
