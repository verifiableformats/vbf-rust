//! Drawing screens as [A2UI](https://a2ui.org) 1.0 messages, on the basic catalog.
//!
//! Each screen of a file becomes one surface, sent as three messages: `createSurface`, `updateComponents` and
//! `updateDataModel`. A file never names A2UI components: this module chooses them from the kinds of the parts.
//!
//! Pressing something sends an A2UI event whose name is the id of the part, so the runtime finds the action in the
//! file:
//!
//! | Event name     | Sent by                                   | Context                                  |
//! | -------------- | ----------------------------------------- | ---------------------------------------- |
//! | a button's id  | `app:Button`                              | nothing                                  |
//! | a list's id    | a row of an `app:List` with `on_select`   | `record`                                 |
//! | a menu's id    | an item of a `food:Menu`                  | `item`: the runtime answers with [`item`] |
//! | `<menu>.add`   | the item surface                          | `item`, and `choices` by option          |
//! | `<menu>.close` | the item surface                          | nothing                                  |
//! | a cart's id    | the pay button of a `food:Cart`           | `table`, when the screen has one         |
//! | a kitchen's id | an order of a `food:Kitchen`              | `order` and its next `status`            |

mod app;
mod food;

use std::fmt;

use serde_json::{Map, Value, json};

use crate::file::{File, Part};
use crate::locale::Locale;

/// The A2UI 1.0 basic catalog every surface is drawn with.
pub const CATALOG: &str = "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json";

/// The A2UI version of every message.
const VERSION: &str = "1.0";

/// What a screen is drawn for: the locale, and what the runtime knows at the moment.
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    locale: Locale,
    table: Option<String>,
    records: Option<Map<String, Value>>,
}

impl Options {
    /// Draws in this locale, with the records the file starts with and no table.
    pub fn new(locale: Locale) -> Self {
        Self {
            locale,
            table: None,
            records: None,
        }
    }

    /// Draws for a person at this table, so a cart shows that table's order.
    #[must_use]
    pub fn table(mut self, table: impl Into<String>) -> Self {
        self.table = Some(table.into());
        self
    }

    /// Draws with the records the runtime holds now, by entity, instead of those the file starts with.
    #[must_use]
    pub fn records(mut self, records: Map<String, Value>) -> Self {
        self.records = Some(records);
        self
    }
}

/// Why something could not be drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrawError {
    /// The file has no part with this id.
    NoPart(String),
    /// The part is not an `app:Screen`.
    NotAScreen(String),
    /// The part is not a `food:Menu`.
    NotAMenu(String),
    /// The menu has no item with this id.
    NoItem(String),
    /// The part is of a kind this crate does not draw.
    Kind {
        /// The id of the part.
        part: String,
        /// Its kind.
        kind: String,
    },
}

impl fmt::Display for DrawError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoPart(id) => write!(f, "there is no part {id}"),
            Self::NotAScreen(id) => write!(f, "the part {id} is not a screen"),
            Self::NotAMenu(id) => write!(f, "the part {id} is not a menu"),
            Self::NoItem(id) => write!(f, "there is no item {id}"),
            Self::Kind { part, kind } => {
                write!(
                    f,
                    "the part {part} is of kind {kind}, which this kit cannot draw"
                )
            }
        }
    }
}

impl std::error::Error for DrawError {}

/// Draws a screen of the file.
///
/// # Errors
///
/// When the file has no such screen, or the screen holds a part this crate cannot draw.
pub fn screen(file: &File, id: &str, options: &Options) -> Result<Vec<Value>, DrawError> {
    let part = file
        .part(id)
        .ok_or_else(|| DrawError::NoPart(id.to_owned()))?;
    if part.kind() != "app:Screen" {
        return Err(DrawError::NotAScreen(id.to_owned()));
    }
    let draw = Draw { file, options };
    let mut surface = Surface::default();
    let title = format!("{}Title", component_id(id));
    let mut children = vec![Value::String(title.clone())];
    surface.add(json!({
        "id": title,
        "component": "Text",
        "text": format!("# {}", part.text("title").unwrap_or(id)),
    }));
    for child in part.texts("children") {
        let child = file
            .part(child)
            .ok_or_else(|| DrawError::NoPart(child.to_owned()))?;
        draw.part(&mut surface, child)?;
        children.push(Value::String(component_id(child.id())));
    }
    surface.add(json!({ "id": "root", "component": "Column", "children": children }));
    Ok(surface.messages(id))
}

/// Draws the surface of one item of a menu, where a person makes the item's choices.
///
/// The runtime sends it when a person opens an item of the menu.
///
/// # Errors
///
/// When the part is not a menu, or its entity has no such item.
pub fn item(
    file: &File,
    menu: &str,
    item: &str,
    options: &Options,
) -> Result<Vec<Value>, DrawError> {
    let part = file
        .part(menu)
        .ok_or_else(|| DrawError::NoPart(menu.to_owned()))?;
    if part.kind() != "food:Menu" {
        return Err(DrawError::NotAMenu(menu.to_owned()));
    }
    let draw = Draw { file, options };
    food::item(&draw, part, item)
}

/// A screen being drawn.
struct Draw<'a> {
    file: &'a File,
    options: &'a Options,
}

impl<'a> Draw<'a> {
    fn locale(&self) -> &'a Locale {
        &self.options.locale
    }

    /// The records of an entity: the runtime's when the options hold them, else the file's.
    fn records(&self, entity: &str) -> &'a [Value] {
        match &self.options.records {
            Some(records) => records
                .get(entity)
                .and_then(Value::as_array)
                .map_or(&[], Vec::as_slice),
            None => self.file.records(entity),
        }
    }

    /// The records of the one entity of a kind, such as every `food:Table`.
    fn records_of_kind(&self, kind: &str) -> &'a [Value] {
        self.file
            .entity_of_kind(kind)
            .map_or(&[], |entity| self.records(entity))
    }

    fn part(&self, surface: &mut Surface, part: Part<'_>) -> Result<(), DrawError> {
        match part.kind() {
            "app:Text" => app::plain_text(surface, part),
            "app:Button" => app::action_button(surface, part),
            "app:List" => app::list(self, surface, part),
            "food:Menu" => food::menu(self, surface, part),
            "food:Cart" => food::cart(self, surface, part),
            "food:Kitchen" => food::kitchen(self, surface, part),
            kind => {
                return Err(DrawError::Kind {
                    part: part.id().to_owned(),
                    kind: kind.to_owned(),
                });
            }
        }
        Ok(())
    }
}

/// The components and data of one surface.
#[derive(Default)]
struct Surface {
    components: Vec<Value>,
    data: Map<String, Value>,
}

impl Surface {
    fn add(&mut self, component: Value) {
        self.components.push(component);
    }

    fn data(&mut self, key: &str, value: Value) {
        self.data.insert(key.to_owned(), value);
    }

    fn messages(mut self, id: &str) -> Vec<Value> {
        // The root first, then the rest in the order they were drawn, so a reader meets a parent before its children.
        if let Some(root) = self
            .components
            .iter()
            .position(|component| component["id"] == "root")
        {
            let root = self.components.remove(root);
            self.components.insert(0, root);
        }
        vec![
            json!({ "version": VERSION, "createSurface": { "surfaceId": id, "catalogId": CATALOG } }),
            json!({ "version": VERSION, "updateComponents": { "surfaceId": id, "components": self.components } }),
            json!({ "version": VERSION, "updateDataModel": { "surfaceId": id, "path": "/", "value": self.data } }),
        ]
    }
}

/// The id of the component that draws a part.
///
/// A2UI 1.0 renderers take only UAX #31 identifiers as component ids, so hyphens become underscores, and the prefix
/// keeps a part apart from `root`. The components inside a part add suffixes that start with a capital letter, which
/// a part id never has, so two components never share an id.
fn component_id(part: &str) -> String {
    format!("p_{}", part.replace('-', "_"))
}

/// A text component.
fn text(id: &str, text: impl Into<Value>) -> Value {
    json!({ "id": id, "component": "Text", "text": text.into() })
}

/// A binding to a path of the data model.
fn path(path: &str) -> Value {
    json!({ "@path": path })
}

/// An action that sends an event to the runtime.
fn event(name: &str, context: Value) -> Value {
    let mut action = json!({ "event": { "name": name } });
    action["event"]["context"] = context;
    action
}

/// A button with a text label.
fn button(surface: &mut Surface, id: &str, label: impl Into<Value>, action: Value, primary: bool) {
    let label_id = format!("{id}Label");
    let mut component = json!({ "id": id, "component": "Button", "child": label_id });
    component["action"] = action;
    if primary {
        component["variant"] = json!("primary");
    }
    surface.add(component);
    surface.add(text(&label_id, label));
}
