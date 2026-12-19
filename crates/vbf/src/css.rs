//! How a file looks, as CSS: the sheet of its design, and the classes and rules of each part's styles.
//!
//! A file writes CSS property names in camelCase and CSS values; a number is in pixels where the property takes a
//! length, as in React. A value never loads an address: one that tries, or that would end its declaration, is left
//! out here as the verifier refuses it in the file. A state outside the known ones, or a media condition of another
//! shape, is left out too.
//!
//! Every rule that moves something plays only for people who have not asked their system for less motion, and an
//! effect that follows scrolling plays only where the browser can: a part is never left hidden waiting for an effect
//! that will not run. A style for the pointer over a part also answers the keyboard's focus, unless the style says how
//! focus looks itself.
//!
//! The app runtime and the static publisher both write their CSS here, so a part gets the same class from both.

use std::fmt::Write as _;

use serde_json::{Map, Value};

/// The classes of a part's styles, the rules its own declarations need, and its conditional styles.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Classes {
    /// The classes the part always has, in the order of its styles.
    pub classes: Vec<String>,
    /// The rules of the classes made for the part's own declarations.
    pub css: String,
    /// The styles that hold only while a value is true.
    pub conditions: Vec<Condition>,
}

/// A style that holds only while a value of the data model is true: where that value is, and the class it gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Condition {
    /// The path of the value, as the file writes it.
    pub path: String,
    /// The class the part has while the value is true.
    pub name: String,
}

/// The sheet of a design, and the font stylesheets it links.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sheet {
    /// The rules: font faces, variables, the app's style, named styles and keyframes.
    pub css: String,
    /// The https addresses of font stylesheets to link before the sheet.
    pub links: Vec<String>,
}

/// Properties whose numbers have no unit, as in React.
const UNITLESS: &[&str] = &[
    "animationIterationCount",
    "aspectRatio",
    "flex",
    "flexGrow",
    "flexShrink",
    "fontWeight",
    "gridArea",
    "gridColumn",
    "gridColumnEnd",
    "gridColumnStart",
    "gridRow",
    "gridRowEnd",
    "gridRowStart",
    "lineHeight",
    "opacity",
    "order",
    "scale",
    "zIndex",
];

/// The guard around every rule that moves something.
const MOTION: &str = "@media (prefers-reduced-motion: no-preference)";
/// The guard around an effect that follows scrolling.
const SCROLL: &str = "@supports (animation-timeline: view())";

/// The selector of a state on the element of a part, or on a field inside it.
fn state(key: &str, selector: &str) -> Option<String> {
    let s = selector;
    Some(match key {
        ":hover" => format!("{s}:hover"),
        ":active" => format!("{s}:active"),
        ":focus-visible" => format!("{s}:focus-visible,{s}:has(:focus-visible)"),
        ":disabled" => format!("{s}:is(:disabled,[aria-disabled=\"true\"]),{s}:has(:disabled)"),
        ":checked" => {
            format!(
                "{s}:is(:checked,[aria-checked=\"true\"],[aria-selected=\"true\"]),{s}:has(:checked)"
            )
        }
        _ => return None,
    })
}

/// Whether a value would load an address or leave its declaration.
fn unsafe_text(text: &str) -> bool {
    if text
        .chars()
        .any(|c| matches!(c, '{' | '}' | ';' | '<' | '>' | '\\'))
    {
        return true;
    }
    let lower = text.to_ascii_lowercase();
    if lower.contains("@import") {
        return true;
    }
    ["url", "image-set", "expression"].iter().any(|word| {
        lower
            .match_indices(word)
            .any(|(at, _)| lower[at + word.len()..].trim_start().starts_with('('))
    })
}

/// Whether a key is a media condition this format writes: `@media (name: value)`, joined by ` and `.
fn media(key: &str) -> bool {
    let Some(conditions) = key.strip_prefix("@media ") else {
        return false;
    };
    conditions.split(" and ").all(|condition| {
        let Some(inner) = condition
            .strip_prefix('(')
            .and_then(|c| c.strip_suffix(')'))
        else {
            return false;
        };
        let Some((name, value)) = inner.split_once(": ") else {
            return false;
        };
        !name.is_empty()
            && name.chars().all(|c| c.is_ascii_lowercase() || c == '-')
            && !value.is_empty()
            && value
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    })
}

/// Whether a key names a property: camelCase letters and digits, or a custom property.
fn property_name(name: &str) -> bool {
    match name.strip_prefix("--") {
        Some(custom) => {
            !custom.is_empty()
                && custom
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        }
        None => {
            name.starts_with(|c: char| c.is_ascii_alphabetic())
                && name.chars().all(|c| c.is_ascii_alphanumeric())
        }
    }
}

/// A camelCase property as CSS writes it; a custom property stays as it is.
fn property(name: &str) -> String {
    if name.starts_with("--") {
        return name.to_owned();
    }
    let mut written = String::with_capacity(name.len() + 4);
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            written.push('-');
            written.push(c.to_ascii_lowercase());
        } else {
            written.push(c);
        }
    }
    written
}

/// Whether a property moves something, so it plays only when motion is welcome.
fn moving(name: &str) -> bool {
    name.starts_with("animation")
        || name.starts_with("transition")
        || name.starts_with("viewTransition")
}

/// A value as CSS writes it, or nothing when it is not safe to write.
#[must_use]
pub fn value(name: &str, given: &Value) -> Option<String> {
    match given {
        Value::Number(number) => {
            let text = if let Some(whole) = number.as_i64() {
                whole.to_string()
            } else if let Some(whole) = number.as_u64() {
                whole.to_string()
            } else {
                let float = number.as_f64()?;
                if !float.is_finite() {
                    return None;
                }
                if float == 0.0 {
                    "0".to_owned()
                } else {
                    float.to_string()
                }
            };
            let bare = name.starts_with("--") || UNITLESS.contains(&name) || text == "0";
            Some(if bare { text } else { format!("{text}px") })
        }
        Value::String(text) if !text.is_empty() && !unsafe_text(text) => Some(text.clone()),
        _ => None,
    }
}

/// The plain declarations of a block, still and moving apart, each written `name:value;...`.
fn declarations(block: &Map<String, Value>) -> (Vec<String>, Vec<String>) {
    let mut still = Vec::new();
    let mut moves = Vec::new();
    for (name, given) in block {
        if given.is_object() || !property_name(name) {
            continue;
        }
        if let Some(css) = value(name, given) {
            let declaration = format!("{}:{css}", property(name));
            if moving(name) {
                moves.push(declaration);
            } else {
                still.push(declaration);
            }
        }
    }
    (still, moves)
}

/// The rules of one block's own declarations on a selector, with the guards its moving ones need.
fn own(selector: &str, block: &Map<String, Value>) -> String {
    let (still, mut moves) = declarations(block);
    let mut css = String::new();
    if !still.is_empty() {
        let _ = write!(css, "{selector}{{{}}}", still.join(";"));
    }
    if !moves.is_empty() {
        if block.contains_key("animationTimeline") {
            if !block.contains_key("animationFillMode") {
                moves.push("animation-fill-mode:backwards".to_owned());
            }
            let _ = write!(
                css,
                "{MOTION}{{{SCROLL}{{{selector}{{{}}}}}}}",
                moves.join(";")
            );
        } else {
            let _ = write!(css, "{MOTION}{{{selector}{{{}}}}}", moves.join(";"));
        }
    }
    css
}

/// The rules of a block on a selector: its declarations, its states, and its media conditions around both.
fn rules(selector: &str, block: &Map<String, Value>) -> String {
    let mut css = own(selector, block);
    let focus_written = block.get(":focus-visible").is_some_and(Value::is_object);
    for (key, nested) in block {
        let Value::Object(nested) = nested else {
            continue;
        };
        if let Some(mut on) = state(key, selector) {
            if key == ":hover" && !focus_written {
                on.push(',');
                on.push_str(&state(":focus-visible", selector).unwrap_or_default());
            }
            css.push_str(&own(&on, nested));
        } else if media(key) {
            let inner = rules(selector, nested);
            if !inner.is_empty() {
                let _ = write!(css, "{key}{{{inner}}}");
            }
        }
    }
    css
}

/// The class of a named style; a style named by a kind, such as `app:Button`, has its colon written `-`.
#[must_use]
pub fn style_name(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect();
    format!("vbf-s-{safe}")
}

/// A short name for a block, the same for the same declarations: FNV-1a over the UTF-16 units of its JSON, in base 36.
fn hash(block: &Value) -> String {
    let json = serde_json::to_string(block).unwrap_or_default();
    let mut h: u32 = 0x811c_9dc5;
    for unit in json.encode_utf16() {
        h ^= u32::from(unit);
        h = h.wrapping_mul(0x0100_0193);
    }
    base36(h)
}

fn base36(mut number: u32) -> String {
    const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if number == 0 {
        return "0".to_owned();
    }
    let mut digits = Vec::new();
    while number > 0 {
        digits.push(DIGITS[(number % 36) as usize]);
        number /= 36;
    }
    digits.reverse();
    String::from_utf8(digits).unwrap_or_default()
}

/// The classes of a part's styles, in order, the rules of its own declarations, and its conditional styles: for each,
/// the path of the value it reads and the class it gives while that value is true.
#[must_use]
pub fn style_classes(styles: &[Value], scope: &str, design: Option<&Value>) -> Classes {
    let mut drawn = Classes::default();
    for style in styles {
        if let Some(path) = style
            .get("when")
            .and_then(|when| when.get("@path"))
            .and_then(Value::as_str)
        {
            let block = match style.get("style") {
                Some(Value::String(named)) => design
                    .and_then(|d| d.get("styles"))
                    .and_then(|s| s.get(named)),
                Some(block @ Value::Object(_)) => Some(block),
                _ => None,
            };
            let Some(block @ Value::Object(declared)) = block else {
                continue;
            };
            // Doubled, the class outweighs the part's other classes, so the style wins while it holds.
            let name = format!("vbf-w-{}", hash(block));
            drawn
                .css
                .push_str(&rules(&format!("{scope} .{name}.{name}"), declared));
            drawn.conditions.push(Condition {
                path: path.to_owned(),
                name,
            });
        } else if let Value::String(named) = style {
            drawn.classes.push(style_name(named));
        } else if let Value::Object(declared) = style {
            let name = format!("vbf-i-{}", hash(style));
            drawn
                .css
                .push_str(&rules(&format!("{scope} .{name}"), declared));
            drawn.classes.push(name);
        }
    }
    drawn
}

/// A font file at an https address: its format, or nothing.
fn font_file(src: &str) -> Option<&'static str> {
    let rest = src.strip_prefix("https://")?;
    if rest.is_empty()
        || rest
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '(' | ')'))
    {
        return None;
    }
    let (_, extension) = rest.rsplit_once('.')?;
    match extension {
        "woff2" => Some("woff2"),
        "woff" => Some("woff"),
        "ttf" => Some("truetype"),
        "otf" => Some("opentype"),
        _ => None,
    }
}

/// Whether an address is a font stylesheet this format links.
fn font_sheet(src: &str) -> bool {
    src.strip_prefix("https://fonts.googleapis.com/css2?")
        .is_some_and(|rest| {
            !rest.is_empty()
                && !rest
                    .chars()
                    .any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '(' | ')'))
        })
}

/// A font face, for a font file at an https address.
fn font_face(family: &str, src: &str, format: &str, font: &Value) -> String {
    let mut parts = vec![
        format!("font-family:\"{family}\""),
        format!("src:url(\"{src}\") format(\"{format}\")"),
    ];
    if let Some(weight) = font.get("weight").and_then(Value::as_str) {
        let weights: Vec<&str> = weight.split(' ').collect();
        if weights.len() <= 2
            && weights
                .iter()
                .all(|w| w.len() == 3 && w.chars().all(|c| c.is_ascii_digit()))
        {
            parts.push(format!("font-weight:{weight}"));
        }
    }
    if let Some(style @ ("italic" | "normal")) = font.get("style").and_then(Value::as_str) {
        parts.push(format!("font-style:{style}"));
    }
    parts.push("font-display:swap".to_owned());
    format!("@font-face{{{}}}", parts.join(";"))
}

fn keyframe_name(name: &str) -> bool {
    (1..=40).contains(&name.len())
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn keyframe_step(at: &str) -> bool {
    at == "from"
        || at == "to"
        || at
            .strip_suffix('%')
            .is_some_and(|n| (1..=3).contains(&n.len()) && n.chars().all(|c| c.is_ascii_digit()))
}

/// The sheet of a design inside a scope, and the font stylesheets to link.
#[must_use]
pub fn design_sheet(design: Option<&Value>, scope: &str) -> Sheet {
    let mut sheet = Sheet::default();
    let Some(design) = design else {
        return sheet;
    };
    for font in design
        .get("fonts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let (Some(family), Some(src)) = (
            font.get("family").and_then(Value::as_str),
            font.get("src").and_then(Value::as_str),
        ) else {
            continue;
        };
        let family_ok = (1..=60).contains(&family.len())
            && family
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == '-');
        if !family_ok {
            continue;
        }
        if font_sheet(src) {
            sheet.links.push(src.to_owned());
        } else if let Some(format) = font_file(src) {
            sheet.css.push_str(&font_face(family, src, format, font));
        }
    }
    for field in ["variables", "app"] {
        if let Some(Value::Object(block)) = design.get(field) {
            sheet.css.push_str(&rules(scope, block));
        }
    }
    if let Some(Value::Object(styles)) = design.get("styles") {
        for (name, block) in styles {
            if let Value::Object(block) = block {
                sheet
                    .css
                    .push_str(&rules(&format!("{scope} .{}", style_name(name)), block));
            }
        }
    }
    if let Some(Value::Object(keyframes)) = design.get("keyframes") {
        for (name, frames) in keyframes {
            let Value::Object(frames) = frames else {
                continue;
            };
            if !keyframe_name(name) {
                continue;
            }
            let _ = write!(sheet.css, "@keyframes {name}{{");
            for (at, block) in frames {
                if let (true, Value::Object(block)) = (keyframe_step(at), block) {
                    let (mut still, moves) = declarations(block);
                    still.extend(moves);
                    let _ = write!(sheet.css, "{at}{{{}}}", still.join(";"));
                }
            }
            sheet.css.push('}');
        }
    }
    sheet
}
