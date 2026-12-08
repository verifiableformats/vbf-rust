//! The language and currency of a place, and the words a screen shows by itself.

use std::fmt;
use std::str::FromStr;

/// A language this crate writes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    /// English.
    English,
    /// Brazilian Portuguese.
    Portuguese,
}

impl Language {
    /// Every language, in the order of their tags.
    pub const ALL: [Self; 2] = [Self::English, Self::Portuguese];

    /// The BCP 47 tag of the language, such as `pt-BR`.
    pub fn tag(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Portuguese => "pt-BR",
        }
    }
}

/// A tag that names no language this crate writes in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownLanguage(pub String);

impl fmt::Display for UnknownLanguage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let tags: Vec<&str> = Language::ALL
            .iter()
            .map(|language| language.tag())
            .collect();
        write!(f, "no language {}: use one of {}", self.0, tags.join(", "))
    }
}

impl std::error::Error for UnknownLanguage {}

impl FromStr for Language {
    type Err = UnknownLanguage;

    fn from_str(tag: &str) -> Result<Self, Self::Err> {
        match tag.to_ascii_lowercase().as_str() {
            "en" | "en-us" | "en-gb" => Ok(Self::English),
            "pt" | "pt-br" => Ok(Self::Portuguese),
            _ => Err(UnknownLanguage(tag.to_owned())),
        }
    }
}

/// Where a file is used: the language its screens speak and the currency its prices are in.
///
/// Prices in a file are whole numbers of cents of the currency.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Locale {
    language: Language,
    currency: String,
}

impl Locale {
    /// A locale with a language and an ISO 4217 currency code, such as `BRL`.
    pub fn new(language: Language, currency: impl Into<String>) -> Self {
        Self {
            language,
            currency: currency.into().to_ascii_uppercase(),
        }
    }

    /// The language.
    pub fn language(&self) -> Language {
        self.language
    }

    /// The currency code.
    pub fn currency(&self) -> &str {
        &self.currency
    }

    /// An amount of cents, written as the place writes money, such as `R$ 28,90`.
    pub fn money(&self, cents: i64) -> String {
        let (thousands, decimal) = match self.language {
            Language::English => (',', '.'),
            Language::Portuguese => ('.', ','),
        };
        let sign = if cents < 0 { "-" } else { "" };
        let cents = cents.unsigned_abs();
        let whole = group(cents / 100, thousands);
        let number = format!("{whole}{decimal}{:02}", cents % 100);
        let symbol = match self.currency.as_str() {
            "BRL" => Some("R$"),
            "USD" => Some("$"),
            "EUR" => Some("€"),
            "GBP" => Some("£"),
            _ => None,
        };
        match (symbol, self.language) {
            (Some(symbol), Language::English) => format!("{sign}{symbol}{number}"),
            (Some(symbol), Language::Portuguese) => format!("{sign}{symbol} {number}"),
            (None, _) => format!("{sign}{} {number}", self.currency),
        }
    }

    pub(crate) fn words(&self) -> &'static Words {
        words(self.language)
    }
}

fn group(mut whole: u64, separator: char) -> String {
    let mut groups = Vec::new();
    loop {
        if whole < 1000 {
            groups.push(whole.to_string());
            break;
        }
        groups.push(format!("{:03}", whole % 1000));
        whole /= 1000;
    }
    groups.reverse();
    groups.join(&separator.to_string())
}

/// The words a screen shows by itself, in one language.
pub(crate) struct Words {
    pub add: &'static str,
    pub add_to_order: &'static str,
    pub back: &'static str,
    pub pay: &'static str,
    pub total: &'static str,
    pub required: &'static str,
    pub up_to: &'static str,
    pub contains: &'static str,
    pub start: &'static str,
    pub ready: &'static str,
    pub served: &'static str,
    allergens: [(&'static str, &'static str); 14],
    diets: [(&'static str, &'static str); 4],
}

impl Words {
    /// The name of an allergen of the food pack, or the allergen itself when it is unknown.
    pub fn allergen<'a>(&self, allergen: &'a str) -> &'a str {
        lookup(&self.allergens, allergen)
    }

    /// The name of a diet of the food pack, or the diet itself when it is unknown.
    pub fn diet<'a>(&self, diet: &'a str) -> &'a str {
        lookup(&self.diets, diet)
    }
}

fn lookup<'a>(table: &[(&'static str, &'static str)], key: &'a str) -> &'a str {
    table
        .iter()
        .find(|(found, _)| *found == key)
        .map_or(key, |(_, name)| name)
}

pub(crate) fn words(language: Language) -> &'static Words {
    match language {
        Language::English => &ENGLISH,
        Language::Portuguese => &PORTUGUESE,
    }
}

static ENGLISH: Words = Words {
    add: "Add",
    add_to_order: "Add to order",
    back: "Back",
    pay: "Pay",
    total: "Total",
    required: "required",
    up_to: "up to",
    contains: "Contains",
    start: "Start",
    ready: "Ready",
    served: "Served",
    allergens: [
        ("gluten", "gluten"),
        ("crustaceans", "crustaceans"),
        ("egg", "egg"),
        ("fish", "fish"),
        ("peanut", "peanut"),
        ("soy", "soy"),
        ("lactose", "lactose"),
        ("tree-nuts", "tree nuts"),
        ("celery", "celery"),
        ("mustard", "mustard"),
        ("sesame", "sesame"),
        ("sulphites", "sulphites"),
        ("lupin", "lupin"),
        ("molluscs", "molluscs"),
    ],
    diets: [
        ("vegan", "vegan"),
        ("vegetarian", "vegetarian"),
        ("gluten-free", "gluten-free"),
        ("lactose-free", "lactose-free"),
    ],
};

static PORTUGUESE: Words = Words {
    add: "Adicionar",
    add_to_order: "Adicionar ao pedido",
    back: "Voltar",
    pay: "Pagar",
    total: "Total",
    required: "obrigatório",
    up_to: "até",
    contains: "Contém",
    start: "Começar",
    ready: "Pronto",
    served: "Entregue",
    allergens: [
        ("gluten", "glúten"),
        ("crustaceans", "crustáceos"),
        ("egg", "ovo"),
        ("fish", "peixe"),
        ("peanut", "amendoim"),
        ("soy", "soja"),
        ("lactose", "lactose"),
        ("tree-nuts", "castanhas"),
        ("celery", "aipo"),
        ("mustard", "mostarda"),
        ("sesame", "gergelim"),
        ("sulphites", "sulfitos"),
        ("lupin", "tremoço"),
        ("molluscs", "moluscos"),
    ],
    diets: [
        ("vegan", "vegano"),
        ("vegetarian", "vegetariano"),
        ("gluten-free", "sem glúten"),
        ("lactose-free", "sem lactose"),
    ],
};
