//! Explaining a file in plain words.

mod common;

use std::fs;
use vbf::Language;

fn expected(name: &str) -> String {
    fs::read_to_string(common::root().join("crates/vbf/tests/expected").join(name))
        .expect("expected text")
}

#[test]
fn explains_the_restaurant_in_english() {
    let file = common::example("restaurant-menu.vbf.json");
    assert_eq!(
        vbf::explain(&file, Language::English),
        expected("restaurant-menu.en.txt")
    );
}

#[test]
fn explains_the_restaurant_in_portuguese() {
    let file = common::example("restaurant-menu.vbf.json");
    assert_eq!(
        vbf::explain(&file, Language::Portuguese),
        expected("restaurant-menu.pt-BR.txt")
    );
}

#[test]
fn explains_lists_and_going_back() {
    let file = common::example("core-tables.vbf.json");
    assert_eq!(
        vbf::explain(&file, Language::English),
        expected("core-tables.en.txt")
    );
}

#[test]
fn explains_a_file_without_data_or_roles() {
    let file = common::example("app-smallest.vbf.json");
    let words = vbf::explain(&file, Language::English);
    assert!(
        words.contains("\nPeople\n- Anyone: every screen.\n"),
        "{words}"
    );
    assert!(!words.contains("\nData\n"), "{words}");
}

#[test]
fn explains_every_example_in_both_languages() {
    for name in common::every_example() {
        let file = common::example(&name);
        for language in [Language::English, Language::Portuguese] {
            let words = vbf::explain(&file, language);
            assert!(words.starts_with(file.name()), "{name}: {words}");
            assert!(words.ends_with('\n'), "{name}");
        }
    }
}

#[test]
fn languages_are_named_by_their_tags() {
    assert_eq!("en".parse::<Language>(), Ok(Language::English));
    assert_eq!("pt-BR".parse::<Language>(), Ok(Language::Portuguese));
    assert_eq!("pt".parse::<Language>(), Ok(Language::Portuguese));
    assert!("fr".parse::<Language>().is_err());
    assert_eq!(Language::Portuguese.tag(), "pt-BR");
}
