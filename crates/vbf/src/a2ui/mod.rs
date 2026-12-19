//! Drawing screens as [A2UI](https://a2ui.org) 1.0 messages, on the basic catalog.
//!
//! Each screen of a file becomes one surface, sent as three messages: `createSurface`, `updateComponents` and
//! `updateDataModel`. A file never names A2UI components: this module chooses them from the kinds of the parts, and
//! uses only the basic catalog, so every A2UI renderer draws every part.
//!
//! The data model of a surface has three groups:
//!
//! | Path              | What it holds                                                                     |
//! | ----------------- | --------------------------------------------------------------------------------- |
//! | `/state`          | The state of the screen; fields are bound to it.                                  |
//! | `/views/<part>`   | What a person sets that is not state: a table's `query`, a choice of one's `value`. |
//! | `/parts/<part>`   | What a part shows: rows, lanes, computed texts, and whether checks hold.          |
//! | `.../rows/<n>/parts` | What the parts a list draws for each record show, bound from inside the row.  |
//!
//! Pressing something sends an A2UI event whose name is the id of the part, so the runtime finds the action in the
//! file ([`crate::run::Session`] runs them):
//!
//! | Event name     | Sent by                                         | Context                                  |
//! | -------------- | ----------------------------------------------- | ---------------------------------------- |
//! | a button's id  | `app:Button`                                    | nothing, or `record` when a list draws it |
//! | a part's id    | a row, card or entry of a list, table, board or calendar with `on_select` | `record`       |
//! | `<board>.move` | the buttons that move a card of a `workspace:Board` | `record` and the lane's `value`      |
//! | `<cal>.month`  | the buttons beside the title of a `workspace:Calendar` | `shift`: `-1` or `1`              |
//! | a menu's id    | an item of a `food:Menu`                        | `item`: the runtime answers with [`item`] |
//! | `<menu>.add`   | the item surface                                | `item`, and `choices` by option          |
//! | `<menu>.close` | the item surface                                | nothing                                  |
//! | a cart's id    | the pay button of a `food:Cart`                 | `table`, when the screen has one         |
//! | a kitchen's id | an order of a `food:Kitchen`                    | `order` and its next `status`            |
//! | a modal's id   | the button that opens an `app:Modal`            | nothing: the renderer opens it           |
//!
//! How a file looks travels in the extensions A2UI leaves to renderers, so a renderer that does not know them still
//! draws every part: the surface's `metadata.extensions.vbf_design` holds the file's `app:Design`, and a component's
//! `@metadata.extensions.vbf_style` the styles of the part it draws ([`design`]). A style that holds only while a
//! condition is true carries `when`, a binding to whether it does, kept at `/parts/<part>/when/<n>`.

mod app;
pub(crate) mod design;
mod food;
mod workspace;

use std::fmt;

use serde_json::{Map, Value, json};

use crate::expr::Scope;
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
    user: Option<Value>,
    state: Option<Map<String, Value>>,
    views: Map<String, Value>,
    today: Option<String>,
}

impl Options {
    /// Draws in this locale, with the records the file starts with, nobody signed in, no table, the state each
    /// screen starts with and every view as it starts.
    pub fn new(locale: Locale) -> Self {
        Self {
            locale,
            table: None,
            records: None,
            user: None,
            state: None,
            views: Map::new(),
            today: None,
        }
    }

    /// Draws for a person who signed in: an object with their `id` and `role`, read by expressions as `user`.
    #[must_use]
    pub fn user(mut self, user: Value) -> Self {
        self.user = Some(user);
        self
    }

    /// Draws a screen with this state instead of the one it starts with. Names the state does not hold keep their
    /// start.
    #[must_use]
    pub fn state(mut self, state: Map<String, Value>) -> Self {
        self.state = Some(state);
        self
    }

    /// Draws with what a person set on views that are not state, by part: what a table is searched for
    /// (`{"query": ...}`) and the month a calendar shows (`{"month": "2026-12"}`).
    #[must_use]
    pub fn views(mut self, views: Map<String, Value>) -> Self {
        self.views = views;
        self
    }

    /// Draws on this day, written `YYYY-MM-DD`: a calendar opens on its month. Expressions never read it.
    #[must_use]
    pub fn today(mut self, day: impl Into<String>) -> Self {
        self.today = Some(day.into());
        self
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
    /// An expression of the part could not be evaluated.
    Expression {
        /// The id of the part.
        part: String,
        /// Why.
        says: String,
    },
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
            Self::Expression { part, says } => {
                write!(f, "an expression of the part {part} fails: {says}")
            }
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
    Ok(surface(file, id, options)?.messages(id))
}

/// Draws a screen of the file as a surface, without its messages.
pub(crate) fn surface(file: &File, id: &str, options: &Options) -> Result<Surface, DrawError> {
    let part = file
        .part(id)
        .ok_or_else(|| DrawError::NoPart(id.to_owned()))?;
    if part.kind() != "app:Screen" {
        return Err(DrawError::NotAScreen(id.to_owned()));
    }
    let state = state(part, options.state.as_ref());
    let draw = Draw {
        file,
        options,
        scope: Scope::new(&records(file, options), options.user.as_ref())
            .place(options.locale.clone())
            .with("state", Value::Object(state.clone())),
        state,
        lenient: false,
    };
    let mut surface = Surface::for_file(file);
    let mut children = Vec::new();
    if part.get("hide_title") != Some(&Value::Bool(true)) {
        let title = format!("{}Title", component_id(id));
        children.push(Value::String(title.clone()));
        surface.add(json!({
            "id": title,
            "component": "Text",
            "text": format!("# {}", as_written(part.text("title").unwrap_or(id))),
        }));
    }
    for child in part.texts("children") {
        children.push(Value::String(draw.child(&mut surface, child)?));
    }
    surface.add(json!({ "id": "root", "component": "Column", "children": children }));
    let styles = draw.styles(&mut surface, part)?;
    surface.style("root", styles);
    surface
        .data
        .insert("state".into(), Value::Object(draw.state.clone()));
    Ok(surface)
}

/// The state a screen is drawn with: what the options hold, else its `start`, else empty by its type.
pub(crate) fn state(screen: Part<'_>, given: Option<&Map<String, Value>>) -> Map<String, Value> {
    let mut state = Map::new();
    if let Some(names) = screen.get("state").and_then(Value::as_object) {
        for (name, declared) in names {
            let value = given
                .and_then(|given| given.get(name))
                .cloned()
                .or_else(|| declared.get("start").cloned())
                .unwrap_or_else(|| {
                    empty(
                        declared
                            .get("type")
                            .and_then(Value::as_str)
                            .unwrap_or_default(),
                    )
                });
            state.insert(name.clone(), value);
        }
    }
    state
}

/// The value a state name of a type starts with when it has no `start`.
fn empty(kind: &str) -> Value {
    match kind {
        "boolean" => Value::Bool(false),
        "integer" | "number" => json!(0),
        "array" => json!([]),
        "object" => json!({}),
        "null" => Value::Null,
        _ => Value::String(String::new()),
    }
}

/// Every entity's records the screen is drawn with: the runtime's when the options hold them, else the file's.
fn records(file: &File, options: &Options) -> Map<String, Value> {
    if let Some(records) = &options.records {
        return records.clone();
    }
    file.as_value()
        .get("records")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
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
    let draw = Draw {
        file,
        options,
        scope: Scope::new(&records(file, options), options.user.as_ref())
            .place(options.locale.clone()),
        state: Map::new(),
        lenient: false,
    };
    food::item(&draw, part, item)
}

/// A screen being drawn.
struct Draw<'a> {
    file: &'a File,
    options: &'a Options,
    /// What expressions read: the records, the person and the state of the screen.
    scope: Scope,
    state: Map<String, Value>,
    /// Draws a part only for the shape of its components, with no record to read: an expression that fails gives
    /// `null`, and a condition that fails does not hold.
    lenient: bool,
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

    /// The same screen, drawing for one record of a list, which expressions read as `item`; `None` draws for no
    /// record, only for the shape of the components.
    fn for_item(&self, item: Option<&Value>) -> Self {
        Self {
            file: self.file,
            options: self.options,
            scope: self
                .scope
                .clone()
                .with("item", item.cloned().unwrap_or(Value::Null)),
            state: self.state.clone(),
            lenient: item.is_none(),
        }
    }

    /// The value of a field of a part that may be an expression.
    fn value(&self, part: Part<'_>, value: &Value) -> Result<Value, DrawError> {
        match self.scope.value(value) {
            Ok(value) => Ok(value),
            Err(_) if self.lenient => Ok(Value::Null),
            Err(says) => Err(DrawError::Expression {
                part: part.id().to_owned(),
                says,
            }),
        }
    }

    /// Whether a condition of a part holds; a part without it holds.
    fn holds(&self, part: Part<'_>, field: &str) -> Result<bool, DrawError> {
        match self.scope.holds(part.get(field)) {
            Ok(holds) => Ok(holds),
            Err(_) if self.lenient => Ok(false),
            Err(says) => Err(DrawError::Expression {
                part: part.id().to_owned(),
                says,
            }),
        }
    }

    /// What a person set on a view of a part, such as the query of a table.
    fn view(&self, part: &str, name: &str) -> Option<&'a Value> {
        self.options.views.get(part)?.get(name)
    }

    /// Draws a part held by a screen or a container, and gives the id of its component.
    fn child(&self, surface: &mut Surface, id: &str) -> Result<String, DrawError> {
        let part = self
            .file
            .part(id)
            .ok_or_else(|| DrawError::NoPart(id.to_owned()))?;
        let cid = component_id(id);
        if part.get("visible").is_none() {
            self.part(surface, part, &cid)?;
            return Ok(cid);
        }
        // A part that may be hidden sits in a column repeated over a list of none or one, which basic A2UI can do. The
        // column says so, so a renderer that reads it can lay the part out as if the column were not there.
        let shown = format!("{cid}Shown");
        let show = if self.holds(part, "visible")? {
            json!([{}])
        } else {
            json!([])
        };
        surface.part_data(id, "show", show);
        surface.add(json!({
            "id": cid,
            "component": "Column",
            "children": { "path": format!("/parts/{id}/show"), "componentId": shown },
            "@metadata": { "extensions": { "vbf_visible": true } },
        }));
        self.part(surface, part, &shown)?;
        Ok(cid)
    }

    fn part(&self, surface: &mut Surface, part: Part<'_>, cid: &str) -> Result<(), DrawError> {
        match part.kind() {
            "app:Text" => app::text_part(self, surface, part, cid)?,
            "app:Image" => app::image(self, surface, part, cid)?,
            "app:Icon" => app::icon(surface, part, cid),
            "app:Divider" => app::divider(surface, part, cid),
            "app:Slider" => app::slider(self, surface, part, cid)?,
            "app:Video" | "app:Audio" => app::media(self, surface, part, cid)?,
            "app:Modal" => app::modal(self, surface, part, cid)?,
            "app:Button" => app::action_button(self, surface, part, cid)?,
            // A list styles the component that lays out its rows, which is not always `cid`.
            "app:List" => return app::list(self, surface, part, cid),
            "app:Row" | "app:Column" | "app:Card" => app::container(self, surface, part, cid)?,
            "app:Tabs" => app::tabs(self, surface, part, cid)?,
            "app:TextField" | "app:Choice" | "app:DateField" | "app:CheckBox" => {
                app::field(self, surface, part, cid)?;
            }
            "workspace:Metric" => workspace::metric(self, surface, part, cid)?,
            "workspace:Table" => workspace::table(self, surface, part, cid)?,
            "workspace:Board" => workspace::board(self, surface, part, cid)?,
            "workspace:Calendar" => workspace::calendar(self, surface, part, cid),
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
        let styles = self.styles(surface, part)?;
        surface.style(cid, styles);
        Ok(())
    }

    /// The styles a part is drawn with ([`design::styles`]). A style that holds only `when` a condition is true points
    /// at whether it is, at `/parts/<part>/when/<n>`, so the renderer applies it while the value is `true`.
    fn styles(&self, surface: &mut Surface, part: Part<'_>) -> Result<Vec<Value>, DrawError> {
        let mut styles = design::styles(self.file, part);
        let mut holds = Vec::new();
        for style in &mut styles {
            let Some(when) = style.get("when") else {
                continue;
            };
            let at = format!("/parts/{}/when/{}", part.id(), holds.len());
            holds.push(Value::Bool(match self.value(part, when)? {
                Value::Bool(holds) => holds,
                Value::Null if self.lenient => false,
                other => {
                    return Err(DrawError::Expression {
                        part: part.id().to_owned(),
                        says: format!("{other} is not true or false"),
                    });
                }
            }));
            style["when"] = path(&at);
        }
        if !holds.is_empty() {
            surface.part_data(part.id(), "when", Value::Array(holds));
        }
        Ok(styles)
    }
}

/// The components and data of one surface.
///
/// Its data model holds `state`, the state of the screen; `views`, what a person sets that is not state, by part;
/// and `parts`, what the parts show, by part.
#[derive(Default)]
pub(crate) struct Surface {
    components: Vec<Value>,
    data: Map<String, Value>,
    /// The file's design, which the surface carries for the renderer.
    design: Option<Value>,
}

impl Surface {
    /// An empty surface of a file, carrying its design.
    fn for_file(file: &File) -> Self {
        Self {
            design: design::design(file),
            ..Self::default()
        }
    }

    fn add(&mut self, component: Value) {
        self.components.push(component);
    }

    /// Gives a component the styles it is drawn with; an empty list gives it none.
    fn style(&mut self, cid: &str, styles: Vec<Value>) {
        if styles.is_empty() {
            return;
        }
        if let Some(component) = self
            .components
            .iter_mut()
            .find(|component| component["id"] == cid)
        {
            // Other extensions of the component, such as a hidden label, stay.
            component["@metadata"]["extensions"]["vbf_style"] = Value::Array(styles);
        }
    }

    /// Sets data of the surface, at the top of its data model.
    fn data(&mut self, key: &str, value: Value) {
        self.data.insert(key.to_owned(), value);
    }

    /// Sets a value a part shows, at `/parts/<part>/<name>`.
    fn part_data(&mut self, part: &str, name: &str, value: Value) {
        self.group("parts", part).insert(name.to_owned(), value);
    }

    /// Sets a value a person sets on a view of a part, at `/views/<part>/<name>`.
    fn view_data(&mut self, part: &str, name: &str, value: Value) {
        self.group("views", part).insert(name.to_owned(), value);
    }

    fn group(&mut self, group: &str, part: &str) -> &mut Map<String, Value> {
        let group = self
            .data
            .entry(group)
            .or_insert_with(|| Value::Object(Map::new()));
        let part = group
            .as_object_mut()
            .expect("a group is an object")
            .entry(part)
            .or_insert_with(|| Value::Object(Map::new()));
        part.as_object_mut().expect("a part's data is an object")
    }

    /// The data model of the surface.
    pub(crate) fn data_model(&self) -> &Map<String, Value> {
        &self.data
    }

    /// The three messages that create the surface, with this id.
    pub(crate) fn messages(mut self, id: &str) -> Vec<Value> {
        // The root first, then the rest in the order they were drawn, so a reader meets a parent before its children.
        if let Some(root) = self
            .components
            .iter()
            .position(|component| component["id"] == "root")
        {
            let root = self.components.remove(root);
            self.components.insert(0, root);
        }
        let mut create = json!({ "surfaceId": id, "catalogId": CATALOG });
        if let Some(design) = self.design {
            create["metadata"] = json!({ "extensions": { "vbf_design": design } });
        }
        vec![
            json!({ "version": VERSION, "createSurface": create }),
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

/// Words as a file writes them, made safe from the Markdown a `Text` reads: what would start a heading, a list, a
/// quote or a table, and what would mark emphasis, code, a link or HTML, is escaped, so the words show as written.
pub(super) fn as_written(words: &str) -> String {
    let mut out = String::with_capacity(words.len() + 8);
    for (index, line) in words.split('\n').enumerate() {
        if index > 0 {
            out.push('\n');
        }
        let body = line.trim_start();
        out.push_str(&line[..line.len() - body.len()]);
        let digits = body.chars().take_while(char::is_ascii_digit).count();
        for (at, c) in body.char_indices() {
            let starts_block = at == 0 && matches!(c, '#' | '>' | '-' | '+' | '=' | '|');
            let ends_number = digits > 0 && at == digits && matches!(c, '.' | ')');
            if starts_block
                || ends_number
                || matches!(
                    c,
                    '\\' | '*' | '_' | '`' | '[' | ']' | '<' | '>' | '~' | '|' | '&'
                )
            {
                out.push('\\');
            }
            out.push(c);
        }
    }
    out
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
    let label = match label.into() {
        Value::String(words) => Value::String(as_written(&words)),
        bound => bound,
    };
    surface.add(text(&label_id, label));
}
