//! How a file looks: its `app:Design`, carried by every surface, and the styles each part is drawn with.
//!
//! The renderer turns both into its own styling, such as CSS on the web. Here they are only gathered: the design with
//! the style of each kind of part as a style named by the kind, a name no style of the file can have, and each part's
//! list with the style of its kind first, then the part's own `style` as the file writes it.

use serde_json::{Map, Value};

use crate::file::{File, Part};

/// What a surface carries of the file's design: its variables, the style of the app, its named styles with those of
/// the kinds, its keyframes and its fonts. A file without a design gives none.
pub(super) fn design(file: &File) -> Option<Value> {
    let design = file.parts().find(|part| part.kind() == "app:Design")?;
    let mut carried = Map::new();
    for field in ["variables", "app", "keyframes", "fonts"] {
        if let Some(value) = design.get(field) {
            carried.insert(field.to_owned(), value.clone());
        }
    }
    let mut styles = Map::new();
    for field in ["kinds", "styles"] {
        if let Some(Value::Object(named)) = design.get(field) {
            styles.extend(named.clone());
        }
    }
    if !styles.is_empty() {
        carried.insert("styles".to_owned(), Value::Object(styles));
    }
    Some(Value::Object(carried))
}

/// The styles a part is drawn with, in order: the style of its kind, when the design has one, then its own.
pub(super) fn styles(file: &File, part: Part<'_>) -> Vec<Value> {
    let mut styles = kind(file, part.kind());
    match part.get("style") {
        Some(Value::Array(own)) => styles.extend(own.iter().cloned()),
        Some(own) => styles.push(own.clone()),
        None => {}
    }
    styles
}

/// The style of a kind of part, as a list of its name, or an empty list when the design has none.
pub(super) fn kind(file: &File, kind: &str) -> Vec<Value> {
    let declared = file
        .parts()
        .find(|part| part.kind() == "app:Design")
        .and_then(|design| design.get("kinds"))
        .and_then(|kinds| kinds.get(kind))
        .is_some();
    if declared {
        vec![Value::String(kind.to_owned())]
    } else {
        Vec::new()
    }
}
