//! Running a file: a [`Session`] draws its screens, runs the actions a person presses and keeps its records.
//!
//! A session stands between a file and an A2UI renderer. It sends the renderer the messages of a screen; the
//! renderer sends back the events people cause, with the data model of the surface, which holds what they typed.
//! The session runs the part's actions with the core action forms (`go`, `back`, `set`, `save`, `remove`, `open`
//! and `do`) and answers with the messages that show the outcome. The host keeps the records the session gives
//! ([`Session::records`]) wherever it keeps data, and opens the addresses an `open` asks for.
//!
//! A session has no clock and no network: `call` actions, which go through blocks the host binds, are not run here.

use std::fmt;

use serde_json::{Map, Value, json};

use crate::a2ui::{self, DrawError, Options};
use crate::expr::Scope;
use crate::file::{File, Part};
use crate::locale::Locale;

/// The A2UI version of every message.
const VERSION: &str = "1.0";

/// The role every person has, signed in or not.
const ANYONE: &str = "anyone";

/// What came of something a person did: the messages the renderer needs, an address to open, sentences to show and
/// whether the records changed, so the host keeps them.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Outcome {
    /// A2UI messages, in the order the renderer must process them.
    pub messages: Vec<Value>,
    /// An address an `open` action asks the host to open.
    pub open: Option<String>,
    /// Sentences for the person, such as the checks that stopped a save.
    pub says: Vec<String>,
    /// Whether the records changed.
    pub saved: bool,
}

/// Why a session could not do something. A person's mistakes, such as a failed check, are not errors: the outcome
/// says them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunError {
    /// The session has not started.
    NotStarted,
    /// The file has no screen that opens first.
    NoStart,
    /// No part sends an event with this name.
    NoPart(String),
    /// A screen could not be drawn.
    Draw(DrawError),
    /// An expression of a part could not be evaluated.
    Expression {
        /// The id of the part.
        part: String,
        /// Why.
        says: String,
    },
    /// The part asks for something a session does not do, such as a `call`.
    Unsupported {
        /// The id of the part.
        part: String,
        /// What it asks for.
        what: String,
    },
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotStarted => write!(f, "the session has not started"),
            Self::NoStart => write!(f, "the file has no screen that opens first"),
            Self::NoPart(name) => write!(f, "no part sends the event {name}"),
            Self::Draw(error) => error.fmt(f),
            Self::Expression { part, says } => {
                write!(f, "an expression of the part {part} fails: {says}")
            }
            Self::Unsupported { part, what } => write!(
                f,
                "the part {part} asks for {what}, which a session does not do"
            ),
        }
    }
}

impl std::error::Error for RunError {}

impl From<DrawError> for RunError {
    fn from(error: DrawError) -> Self {
        Self::Draw(error)
    }
}

/// A screen that is open, or under the one that is, with what a person set on it.
#[derive(Debug, Clone)]
struct Frame {
    screen: String,
    /// The surface that shows it, while one does.
    surface: Option<String>,
    state: Map<String, Value>,
    views: Map<String, Value>,
}

/// A file running for one person.
#[derive(Debug, Clone)]
pub struct Session {
    file: File,
    locale: Locale,
    records: Map<String, Value>,
    user: Option<Value>,
    today: Option<String>,
    stack: Vec<Frame>,
    surfaces: u64,
    ids: u64,
}

impl Session {
    /// A session of a file in a locale, with the records the file starts with and nobody signed in.
    pub fn new(file: File, locale: Locale) -> Self {
        let records = file
            .as_value()
            .get("records")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        Self {
            file,
            locale,
            records,
            user: None,
            today: None,
            stack: Vec::new(),
            surfaces: 0,
            ids: 0,
        }
    }

    /// The session for a person who signed in: an object with their `id` and `role`.
    #[must_use]
    pub fn user(mut self, user: Value) -> Self {
        self.user = Some(user);
        self
    }

    /// The session with the records the host kept, by entity, instead of those the file starts with.
    #[must_use]
    pub fn with_records(mut self, records: Map<String, Value>) -> Self {
        self.records = records;
        self
    }

    /// The session on a day, written `YYYY-MM-DD`: calendars open on its month.
    #[must_use]
    pub fn today(mut self, day: impl Into<String>) -> Self {
        self.today = Some(day.into());
        self
    }

    /// Every entity's records, as they are now.
    pub fn records(&self) -> &Map<String, Value> {
        &self.records
    }

    /// The id of the screen that is open.
    pub fn screen(&self) -> Option<&str> {
        self.stack.last().map(|frame| frame.screen.as_str())
    }

    /// Opens the screen that opens first.
    ///
    /// # Errors
    ///
    /// When the file has no such screen or it cannot be drawn.
    pub fn start(&mut self) -> Result<Outcome, RunError> {
        let start = self
            .file
            .start_screen()
            .ok_or(RunError::NoStart)?
            .id()
            .to_owned();
        self.stack.clear();
        self.stack.push(Frame {
            screen: start,
            surface: None,
            state: Map::new(),
            views: Map::new(),
        });
        let mut outcome = Outcome::default();
        self.show(&mut outcome, None)?;
        Ok(outcome)
    }

    /// Runs what a part does when a person causes an event on it, with the data model of the surface it came from.
    ///
    /// # Errors
    ///
    /// When the session has not started, no part sends the event, an expression fails or a screen cannot be drawn.
    pub fn event(
        &mut self,
        name: &str,
        context: &Value,
        model: &Value,
    ) -> Result<Outcome, RunError> {
        self.take(model)?;
        let shown = self.top()?.surface.clone();
        let (part, what) = if let Some(part) = self.file.part(name) {
            (part.id().to_owned(), None)
        } else {
            let (id, what) = name
                .rsplit_once('.')
                .ok_or_else(|| RunError::NoPart(name.to_owned()))?;
            let part = self
                .file
                .part(id)
                .ok_or_else(|| RunError::NoPart(name.to_owned()))?;
            (part.id().to_owned(), Some(what.to_owned()))
        };
        let mut outcome = Outcome::default();
        self.react(&part, what.as_deref(), context, &mut outcome)?;
        self.show(&mut outcome, shown.as_deref())?;
        Ok(outcome)
    }

    /// Tells the session the data model of the open screen changed, such as when a person types: the answer
    /// updates what its parts show.
    ///
    /// # Errors
    ///
    /// When the session has not started, an expression fails or the screen cannot be drawn.
    pub fn changed(&mut self, model: &Value) -> Result<Outcome, RunError> {
        self.take(model)?;
        let frame = self.top()?;
        let surface = a2ui::surface(&self.file, &frame.screen, &self.options(frame))?;
        let id = frame.surface.clone().unwrap_or_default();
        let parts = surface
            .data_model()
            .get("parts")
            .cloned()
            .unwrap_or_else(|| json!({}));
        Ok(Outcome {
            messages: vec![
                json!({ "version": VERSION, "updateDataModel": { "surfaceId": id, "path": "/parts", "value": parts } }),
            ],
            ..Outcome::default()
        })
    }

    fn top(&self) -> Result<&Frame, RunError> {
        self.stack.last().ok_or(RunError::NotStarted)
    }

    fn top_mut(&mut self) -> Result<&mut Frame, RunError> {
        self.stack.last_mut().ok_or(RunError::NotStarted)
    }

    /// The role of the person, or nothing when nobody signed in.
    fn role(&self) -> Option<&str> {
        self.user.as_ref()?.get("role")?.as_str()
    }

    /// Whether the person may do something an access list of an entity names: read or write.
    fn may(&self, entity: &str, what: &str) -> bool {
        let Some(roles) = self
            .file
            .data()
            .and_then(|data| data.get(entity))
            .and_then(|entity| entity.get("access"))
            .and_then(|access| access.get(what))
            .and_then(Value::as_array)
        else {
            return true;
        };
        roles
            .iter()
            .filter_map(Value::as_str)
            .any(|role| role == ANYONE || Some(role) == self.role())
    }

    /// The records the person may read: all an expression or a screen sees.
    fn readable(&self) -> Map<String, Value> {
        self.records
            .iter()
            .filter(|(entity, _)| self.may(entity, "read"))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }

    fn options(&self, frame: &Frame) -> Options {
        let mut options = Options::new(self.locale.clone())
            .records(self.readable())
            .state(frame.state.clone())
            .views(frame.views.clone());
        if let Some(user) = &self.user {
            options = options.user(user.clone());
        }
        if let Some(today) = &self.today {
            options = options.today(today.clone());
        }
        options
    }

    fn scope(&self) -> Result<Scope, RunError> {
        let frame = self.top()?;
        let state = a2ui::state(self.part(&frame.screen)?, Some(&frame.state));
        Ok(Scope::new(&self.readable(), self.user.as_ref())
            .place(self.locale.clone())
            .with("state", Value::Object(state)))
    }

    fn part(&self, id: &str) -> Result<Part<'_>, RunError> {
        self.file
            .part(id)
            .ok_or_else(|| RunError::NoPart(id.to_owned()))
    }

    /// Takes what a person set from the data model of the open screen: its state, and the views that hold a
    /// value of the state in another form, such as a choice of one.
    fn take(&mut self, model: &Value) -> Result<(), RunError> {
        let screen = self.top()?.screen.clone();
        let mut state = a2ui::state(
            self.part(&screen)?,
            model.get("state").and_then(Value::as_object),
        );
        let views = model
            .get("views")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        for part in parts_on(&self.file, &screen) {
            let Some(name) = part.text("bind").map(|bind| bind.trim_start_matches('/')) else {
                continue;
            };
            let Some(view) = views.get(part.id()).and_then(|view| view.get("value")) else {
                continue;
            };
            match part.kind() {
                "app:Choice" if part.get("multiple") != Some(&Value::Bool(true)) => {
                    let chosen = view.as_array().and_then(|values| values.first()).cloned();
                    state.insert(name.to_owned(), chosen.unwrap_or_else(|| json!("")));
                }
                "app:TextField" if part.text("input") == Some("number") => {
                    let typed = view.as_str().unwrap_or_default().trim().replace(',', ".");
                    if let Ok(whole) = typed.parse::<i64>() {
                        state.insert(name.to_owned(), json!(whole));
                    } else if let Ok(number) = typed.parse::<f64>() {
                        state.insert(name.to_owned(), json!(number));
                    }
                }
                _ => {}
            }
        }
        let frame = self.top_mut()?;
        frame.state = state;
        frame.views = views;
        Ok(())
    }

    /// Shows the screen on top: a new surface, after deleting the one that was shown, when the screen changed;
    /// else the new data model of the same surface.
    fn show(&mut self, outcome: &mut Outcome, shown: Option<&str>) -> Result<(), RunError> {
        let frame = self.top()?.clone();
        let surface = a2ui::surface(&self.file, &frame.screen, &self.options(&frame))?;
        if let Some(id) = &frame.surface {
            let model = Value::Object(surface.data_model().clone());
            outcome.messages.push(json!({ "version": VERSION, "updateDataModel": { "surfaceId": id, "path": "/", "value": model } }));
            return Ok(());
        }
        if let Some(shown) = shown {
            outcome
                .messages
                .push(json!({ "version": VERSION, "deleteSurface": { "surfaceId": shown } }));
        }
        self.surfaces += 1;
        let id = format!("{}#{}", frame.screen, self.surfaces);
        outcome.messages.extend(surface.messages(&id));
        self.top_mut()?.surface = Some(id);
        Ok(())
    }

    /// Runs what a part does for an event.
    fn react(
        &mut self,
        id: &str,
        what: Option<&str>,
        context: &Value,
        outcome: &mut Outcome,
    ) -> Result<(), RunError> {
        let part = self.part(id)?;
        let kind = part.kind().to_owned();
        let unsupported = |what: &str| RunError::Unsupported {
            part: id.to_owned(),
            what: what.to_owned(),
        };
        match (kind.as_str(), what) {
            ("app:Button", None) => {
                let action = part.get("on").cloned().unwrap_or(Value::Null);
                // A button drawn for each record of a list acts on the record of its row.
                let mut item = None;
                if let (Some(source), Some(record)) = (self.drawn_for(id), context.get("record")) {
                    let Some(record) = self.record(&source, record) else {
                        outcome.says.push(self.locale.words().no_record.to_owned());
                        return Ok(());
                    };
                    item = Some(record.clone());
                }
                self.act(id, &action, item.as_ref(), outcome)?;
            }
            // The renderer opens a modal; its button only says so.
            ("app:Modal", None) => {}
            ("app:List" | "workspace:Table" | "workspace:Board" | "workspace:Calendar", None) => {
                let Some(action) = part.get("on_select").cloned() else {
                    return Err(unsupported("a selection"));
                };
                let source = part.text("source").unwrap_or_default().to_owned();
                let record = context.get("record").cloned().unwrap_or(Value::Null);
                let item = self.record(&source, &record).cloned();
                match item {
                    Some(item) => {
                        self.act(id, &action, Some(&item), outcome)?;
                    }
                    None => outcome.says.push(self.locale.words().no_record.to_owned()),
                }
            }
            ("workspace:Board", Some("move")) if part.get("move") == Some(&Value::Bool(true)) => {
                let source = part.text("source").unwrap_or_default().to_owned();
                let group = part.text("group").unwrap_or_default().to_owned();
                let value = context.get("value").cloned().unwrap_or(Value::Null);
                let record = context.get("record").cloned().unwrap_or(Value::Null);
                let values = Map::from_iter([(group, value)]);
                self.write(&source, Some(&record), values, outcome);
            }
            ("workspace:Calendar", Some("month")) => {
                let shift = context
                    .get("shift")
                    .and_then(Value::as_i64)
                    .unwrap_or_default();
                let frame = self.top()?;
                let shown = frame
                    .views
                    .get(id)
                    .and_then(|view| view.get("month"))
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                let month = shift_month(shown.as_deref().or(self.today.as_deref()), shift);
                let frame = self.top_mut()?;
                let view = frame.views.entry(id).or_insert_with(|| json!({}));
                if let Some(view) = view.as_object_mut() {
                    view.insert("month".into(), json!(month));
                }
            }
            (_, Some(what)) => return Err(unsupported(&format!("the event {what}"))),
            _ => return Err(unsupported("an event")),
        }
        Ok(())
    }

    /// The entity of the list whose template holds this part, when a list draws it for each record.
    fn drawn_for(&self, id: &str) -> Option<String> {
        let mut inside = id;
        // A file the verifier accepted holds no loop of parts; the bound keeps a file it did not check from one.
        for _ in 0..self.file.parts().count() {
            let holder = self.file.holder(inside)?;
            if holder.kind() == "app:List" && holder.text("template") == Some(inside) {
                return holder.text("source").map(str::to_owned);
            }
            inside = holder.id();
        }
        None
    }

    /// A record of an entity, by its id.
    fn record(&self, entity: &str, id: &Value) -> Option<&Value> {
        self.records
            .get(entity)?
            .as_array()?
            .iter()
            .find(|record| record.get("id") == Some(id))
    }

    /// Runs an action of a part; `item` is the record a list chose. Gives whether the next action of a `do` runs.
    fn act(
        &mut self,
        part: &str,
        action: &Value,
        item: Option<&Value>,
        outcome: &mut Outcome,
    ) -> Result<bool, RunError> {
        let mut scope = self.scope()?;
        if let Some(item) = item {
            scope = scope.with("item", item.clone());
        }
        let value = |field: &Value| {
            scope.value(field).map_err(|says| RunError::Expression {
                part: part.to_owned(),
                says,
            })
        };
        if let Some(steps) = action.get("do").and_then(Value::as_array) {
            for step in steps {
                if !self.act(part, step, item, outcome)? {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
        if let Some(screen) = action.get("go").and_then(Value::as_str) {
            let mut given = Map::new();
            if let Some(with) = action.get("with").and_then(Value::as_object) {
                for (name, field) in with {
                    given.insert(name.clone(), value(field)?);
                }
            }
            return self.go(screen, &given, outcome);
        }
        if action.get("back").is_some() {
            if self.stack.len() > 1 {
                self.stack.pop();
                if let Some(frame) = self.stack.last_mut() {
                    frame.surface = None;
                }
            }
            return Ok(true);
        }
        if let Some(pointer) = action.get("set").and_then(Value::as_str) {
            let to = value(action.get("to").unwrap_or(&Value::Null))?;
            let frame = self.top_mut()?;
            let mut state = Value::Object(std::mem::take(&mut frame.state));
            if let Some(slot) = state.pointer_mut(pointer) {
                *slot = to;
            }
            frame.state = match state {
                Value::Object(state) => state,
                _ => Map::new(),
            };
            return Ok(true);
        }
        if let Some(entity) = action.get("save").and_then(Value::as_str) {
            let failed = self.failed_checks(part)?;
            if !failed.is_empty() {
                outcome.says.extend(failed);
                return Ok(false);
            }
            let record = action.get("record").map(&value).transpose()?;
            let mut values = Map::new();
            if let Some(fields) = action.get("values").and_then(Value::as_object) {
                for (name, field) in fields {
                    values.insert(name.clone(), value(field)?);
                }
            }
            return Ok(self.write(entity, record.as_ref(), values, outcome));
        }
        if let Some(entity) = action.get("remove").and_then(Value::as_str) {
            if let Some(matches) = action.get("where") {
                let ids = self.matching(part, entity, matches, &scope)?;
                return Ok(self.remove_all(entity, &ids, outcome));
            }
            let record = value(action.get("record").unwrap_or(&Value::Null))?;
            return Ok(self.remove(entity, &record, outcome));
        }
        if let Some(address) = action.get("open") {
            match value(address)? {
                Value::String(address) => outcome.open = Some(address),
                other => {
                    return Err(RunError::Expression {
                        part: part.to_owned(),
                        says: format!("{other} is not an address"),
                    });
                }
            }
            return Ok(true);
        }
        if action.get("call").is_some() {
            return Err(RunError::Unsupported {
                part: part.to_owned(),
                what: "a call".into(),
            });
        }
        Ok(true)
    }

    /// Opens a screen over the one that is open, with the values given for its state, when the person has its role.
    /// Gives whether it opened.
    fn go(
        &mut self,
        screen: &str,
        given: &Map<String, Value>,
        outcome: &mut Outcome,
    ) -> Result<bool, RunError> {
        let target = self.part(screen)?;
        if let Some(role) = target.text("role") {
            if self.role() != Some(role) {
                outcome.says.push(self.locale.words().sign_in.to_owned());
                return Ok(false);
            }
        }
        let state = a2ui::state(target, Some(given));
        if let Some(frame) = self.stack.last_mut() {
            frame.surface = None;
        }
        self.stack.push(Frame {
            screen: screen.to_owned(),
            surface: None,
            state,
            views: Map::new(),
        });
        Ok(true)
    }

    /// Removes a record of an entity. Gives whether it removed it.
    fn remove(&mut self, entity: &str, record: &Value, outcome: &mut Outcome) -> bool {
        if !self.may(entity, "write") {
            outcome
                .says
                .push(self.locale.words().may_not_write.to_owned());
            return false;
        }
        let records = self.records.get_mut(entity).and_then(Value::as_array_mut);
        let before = records.as_ref().map_or(0, |records| records.len());
        if let Some(records) = records {
            records.retain(|kept| kept.get("id") != Some(record));
            if records.len() < before {
                outcome.saved = true;
                return true;
            }
        }
        outcome.says.push(self.locale.words().no_record.to_owned());
        false
    }

    /// The ids of the records of an entity the person may read for which an expression holds, reading each as `item`.
    fn matching(
        &self,
        part: &str,
        entity: &str,
        matches: &Value,
        scope: &Scope,
    ) -> Result<Vec<Value>, RunError> {
        let mut ids = Vec::new();
        let readable = self.readable();
        for record in readable
            .get(entity)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let holds = scope
                .clone()
                .with("item", record.clone())
                .holds(Some(matches))
                .map_err(|says| RunError::Expression {
                    part: part.to_owned(),
                    says,
                })?;
            if holds {
                ids.push(record.get("id").cloned().unwrap_or(Value::Null));
            }
        }
        Ok(ids)
    }

    /// Removes every record of an entity with one of these ids, when the person may write it. Finding none to remove
    /// is not a failure: an empty cart stays empty.
    fn remove_all(&mut self, entity: &str, ids: &[Value], outcome: &mut Outcome) -> bool {
        if !self.may(entity, "write") {
            outcome
                .says
                .push(self.locale.words().may_not_write.to_owned());
            return false;
        }
        if let Some(records) = self.records.get_mut(entity).and_then(Value::as_array_mut) {
            let before = records.len();
            records.retain(|kept| !ids.iter().any(|id| kept.get("id") == Some(id)));
            if records.len() < before {
                outcome.saved = true;
            }
        }
        true
    }

    /// Whether every linked field among the values points to a record the session has.
    fn links_hold(&self, entity: &str, values: &Map<String, Value>) -> bool {
        let links = &self.file.as_value()["data"][entity]["links"];
        values.iter().all(|(name, value)| {
            let Some(target) = links[name].as_str() else {
                return true;
            };
            value.is_null()
                || value.as_str() == Some("")
                || self
                    .records
                    .get(target)
                    .and_then(Value::as_array)
                    .is_some_and(|records| records.iter().any(|kept| kept.get("id") == Some(value)))
        })
    }

    /// The sentences of the checks that do not hold on the open screen, for its fields that are shown.
    fn failed_checks(&self, part: &str) -> Result<Vec<String>, RunError> {
        let scope = self.scope()?;
        let screen = self.top()?.screen.clone();
        let fail = |says: String| RunError::Expression {
            part: part.to_owned(),
            says,
        };
        let mut failed = Vec::new();
        for field in parts_on(&self.file, &screen) {
            if !scope.holds(field.get("visible")).map_err(fail)? {
                continue;
            }
            for check in field
                .get("check")
                .and_then(Value::as_array)
                .map_or(&[][..], Vec::as_slice)
            {
                if !scope.holds(check.get("must")).map_err(fail)? {
                    failed.push(
                        check
                            .get("says")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned(),
                    );
                }
            }
        }
        Ok(failed)
    }

    /// Writes values to a record of an entity, or to a new one without a record. A value that is `null` or an
    /// empty text leaves its field out. Gives whether it wrote.
    fn write(
        &mut self,
        entity: &str,
        record: Option<&Value>,
        values: Map<String, Value>,
        outcome: &mut Outcome,
    ) -> bool {
        if !self.may(entity, "write") {
            outcome
                .says
                .push(self.locale.words().may_not_write.to_owned());
            return false;
        }
        let empty = |value: &Value| value.is_null() || value.as_str() == Some("");
        if !self.links_hold(entity, &values) {
            outcome.says.push(self.locale.words().no_link.to_owned());
            return false;
        }
        if let Some(id) = record {
            let found = self
                .records
                .get_mut(entity)
                .and_then(Value::as_array_mut)
                .and_then(|records| records.iter_mut().find(|kept| kept.get("id") == Some(id)))
                .and_then(Value::as_object_mut);
            let Some(found) = found else {
                outcome.says.push(self.locale.words().no_record.to_owned());
                return false;
            };
            for (name, value) in values {
                if empty(&value) {
                    found.remove(&name);
                } else {
                    found.insert(name, value);
                }
            }
        } else {
            let id = self.new_id(entity);
            let mut new = Map::from_iter([("id".to_owned(), json!(id))]);
            new.extend(values.into_iter().filter(|(_, value)| !empty(value)));
            let records = self.records.entry(entity).or_insert_with(|| json!([]));
            if let Some(records) = records.as_array_mut() {
                records.push(Value::Object(new));
            }
        }
        outcome.saved = true;
        true
    }

    /// An id no record of the entity has yet.
    fn new_id(&mut self, entity: &str) -> String {
        let prefix = entity.to_lowercase();
        loop {
            self.ids += 1;
            let id = json!(format!("{prefix}-{}", self.ids));
            if self.record(entity, &id).is_none() {
                return id.as_str().unwrap_or_default().to_owned();
            }
        }
    }
}

/// Every part on a screen: its children, and what its containers and tabs hold, in order.
fn parts_on<'a>(file: &'a File, screen: &str) -> Vec<Part<'a>> {
    fn walk<'a>(file: &'a File, id: &str, found: &mut Vec<Part<'a>>) {
        let Some(part) = file.part(id) else { return };
        found.push(part);
        for child in part.texts("children") {
            walk(file, child, found);
        }
        for tab in part
            .get("tabs")
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice)
        {
            if let Some(child) = tab.get("child").and_then(Value::as_str) {
                walk(file, child, found);
            }
        }
    }
    let mut found = Vec::new();
    if let Some(part) = file.part(screen) {
        for child in part.texts("children") {
            walk(file, child, &mut found);
        }
    }
    found
}

/// A month, written `YYYY-MM` (or the month of a date), moved by a number of months.
fn shift_month(month: Option<&str>, shift: i64) -> String {
    let (year, number) = month
        .and_then(|text| {
            Some((
                text.get(..4)?.parse::<i64>().ok()?,
                text.get(5..7)?.parse::<i64>().ok()?,
            ))
        })
        .unwrap_or((1970, 1));
    let index = year * 12 + (number - 1) + shift;
    format!(
        "{:04}-{:02}",
        index.div_euclid(12),
        index.rem_euclid(12) + 1
    )
}
