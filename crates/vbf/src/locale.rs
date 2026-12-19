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
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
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

    /// A date (`2026-12-14`) or a date and time (`2026-12-15T09:00:00-03:00`) as the place writes it, such as
    /// `Dec 14, 2026` or `15/12/2026 09:00`; the time is the one written, never moved to another zone. Anything
    /// else is not a date.
    pub fn date(&self, text: &str) -> Option<String> {
        let (year, month, day) = ymd(text.get(..10)?)?;
        let time = match text.get(10..) {
            None | Some("") => None,
            Some(rest) => {
                let rest = rest.strip_prefix(['T', 't', ' '])?;
                let hours: u8 = rest.get(..2)?.parse().ok()?;
                let minutes: u8 = rest.get(3..5)?.parse().ok()?;
                (rest.get(2..3)? == ":" && hours < 24 && minutes < 60)
                    .then_some((hours, minutes))?;
                Some(format!("{hours:02}:{minutes:02}"))
            }
        };
        let date = match self.language {
            Language::English => format!(
                "{} {day}, {year}",
                &self.words().months[usize::from(month) - 1][..3]
            ),
            Language::Portuguese => format!("{day:02}/{month:02}/{year}"),
        };
        Some(match (time, self.language) {
            (None, _) => date,
            (Some(time), Language::English) => format!("{date}, {time}"),
            (Some(time), Language::Portuguese) => format!("{date} {time}"),
        })
    }

    /// The name of a month, 1 to 12, and its year, such as `December 2026` or `dezembro de 2026`.
    pub(crate) fn month(&self, year: i32, month: u8) -> String {
        let name = self.words().months[usize::from(month.clamp(1, 12)) - 1];
        match self.language {
            Language::English => format!("{name} {year}"),
            Language::Portuguese => format!("{name} de {year}"),
        }
    }

    pub(crate) fn words(&self) -> &'static Words {
        words(self.language)
    }
}

/// The year, month and day of a date written `YYYY-MM-DD`, when it is a day of the calendar.
pub(crate) fn ymd(text: &str) -> Option<(i32, u8, u8)> {
    let bytes = text.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let year: i32 = text[..4].parse().ok()?;
    let month: u8 = text[5..7].parse().ok()?;
    let day: u8 = text[8..10].parse().ok()?;
    ((1..=12).contains(&month) && (1..=days_in_month(year, month)).contains(&day))
        .then_some((year, month, day))
}

/// How many days a month of a year has.
pub(crate) fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        _ => 31,
    }
}

/// The day of the week of a date, 0 for Sunday to 6 for Saturday.
pub(crate) fn weekday(year: i32, month: u8, day: u8) -> u8 {
    // Sakamoto's method.
    const OFFSETS: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let year = if month < 3 { year - 1 } else { year };
    let days = year + year / 4 - year / 100
        + year / 400
        + OFFSETS[usize::from(month) - 1]
        + i32::from(day);
    u8::try_from(days.rem_euclid(7)).expect("a day of the week")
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
    pub search: &'static str,
    pub sign_in: &'static str,
    pub may_not_write: &'static str,
    pub no_record: &'static str,
    pub no_link: &'static str,
    pub months: [&'static str; 12],
    pub weekdays: [&'static str; 7],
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
    search: "Search",
    sign_in: "Sign in to open this screen.",
    may_not_write: "You may not change these records.",
    no_record: "That record is gone.",
    no_link: "The record it links to is not there.",
    months: [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ],
    weekdays: ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"],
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
    search: "Buscar",
    sign_in: "Entre para abrir esta tela.",
    may_not_write: "Você não pode mudar estes registros.",
    no_record: "Esse registro não existe mais.",
    no_link: "O registro a que ele se liga não existe.",
    months: [
        "janeiro",
        "fevereiro",
        "março",
        "abril",
        "maio",
        "junho",
        "julho",
        "agosto",
        "setembro",
        "outubro",
        "novembro",
        "dezembro",
    ],
    weekdays: ["dom", "seg", "ter", "qua", "qui", "sex", "sáb"],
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
