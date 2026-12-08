//! Money and words of a place.

use vbf::{Language, Locale};

#[test]
fn money_is_written_as_the_place_writes_it() {
    let brazil = Locale::new(Language::Portuguese, "BRL");
    assert_eq!(brazil.money(2890), "R$ 28,90");
    assert_eq!(brazil.money(5), "R$ 0,05");
    assert_eq!(brazil.money(123_456_789), "R$ 1.234.567,89");

    let english = Locale::new(Language::English, "USD");
    assert_eq!(english.money(2890), "$28.90");
    assert_eq!(english.money(123_456), "$1,234.56");
    assert_eq!(Locale::new(Language::English, "BRL").money(2890), "R$28.90");
    assert_eq!(Locale::new(Language::English, "EUR").money(100), "€1.00");
    assert_eq!(
        Locale::new(Language::Portuguese, "XYZ").money(100),
        "XYZ 1,00"
    );
    assert_eq!(Locale::new(Language::English, "XYZ").money(100), "XYZ 1.00");
}

#[test]
fn a_locale_knows_its_language_and_currency() {
    let locale = Locale::new(Language::Portuguese, "BRL");
    assert_eq!(locale.language(), Language::Portuguese);
    assert_eq!(locale.currency(), "BRL");
}
