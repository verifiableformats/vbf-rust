//! A [`Runtime`] runs a file in the Verifiable Build Format in a web page: the page gives it the events of an A2UI
//! renderer and shows the messages it answers with.
//!
//! Every value crosses as JSON text, so the page needs no bindings but `JSON.parse` and `JSON.stringify`. An outcome
//! is an object with `messages` (A2UI messages), `open` (an address to open, or `null`), `says` (sentences for the
//! person) and `saved` (whether the records changed, so the page keeps them).

use serde_json::{Map, Value, json};
use vbf::run::{Outcome, Session};
use vbf::{File, Language, Locale};
use wasm_bindgen::prelude::*;

/// A file running in a page for one person.
#[wasm_bindgen]
pub struct Runtime {
    session: Session,
}

#[wasm_bindgen]
impl Runtime {
    /// Reads a file and prepares it to run. `options` is JSON with `language` (a BCP 47 tag such as `pt-BR`),
    /// `currency` (an ISO 4217 code), and, when the page has them, `user` (`{"id", "role"}`), `records` (the records
    /// it kept, by entity) and `today` (`YYYY-MM-DD`).
    ///
    /// # Errors
    ///
    /// When the file or the options do not read.
    #[wasm_bindgen(constructor)]
    pub fn new(file: &str, options: &str) -> Result<Runtime, JsError> {
        let file = File::from_json(file).map_err(|error| JsError::new(&error.to_string()))?;
        let options: Value = serde_json::from_str(options)?;
        let text = |name: &str| options.get(name).and_then(Value::as_str);
        let language: Language = text("language")
            .unwrap_or("en")
            .parse()
            .map_err(|error: vbf::UnknownLanguage| JsError::new(&error.to_string()))?;
        let mut session = Session::new(
            file,
            Locale::new(language, text("currency").unwrap_or("USD")),
        );
        if let Some(user) = options.get("user").filter(|user| !user.is_null()) {
            session = session.user(user.clone());
        }
        if let Some(records) = options.get("records").and_then(Value::as_object) {
            session = session.with_records(records.clone());
        }
        if let Some(today) = text("today") {
            session = session.today(today);
        }
        Ok(Self { session })
    }

    /// Opens the screen that opens first, and gives the outcome as JSON.
    ///
    /// # Errors
    ///
    /// When the file has no such screen or it cannot be drawn.
    pub fn start(&mut self) -> Result<String, JsError> {
        let outcome = self
            .session
            .start()
            .map_err(|error| JsError::new(&error.to_string()))?;
        Ok(outcome_json(&outcome))
    }

    /// Runs an A2UI event, given its name, its context and the data model of its surface, all as JSON, and gives the
    /// outcome as JSON.
    ///
    /// # Errors
    ///
    /// When the JSON does not read, or the session cannot run the event.
    pub fn event(&mut self, name: &str, context: &str, model: &str) -> Result<String, JsError> {
        let context: Value = serde_json::from_str(context)?;
        let model: Value = serde_json::from_str(model)?;
        let outcome = self
            .session
            .event(name, &context, &model)
            .map_err(|error| JsError::new(&error.to_string()))?;
        Ok(outcome_json(&outcome))
    }

    /// Tells the runtime the data model of the open surface changed, as JSON, and gives the outcome as JSON.
    ///
    /// # Errors
    ///
    /// When the JSON does not read, or the screen cannot be drawn.
    pub fn changed(&mut self, model: &str) -> Result<String, JsError> {
        let model: Value = serde_json::from_str(model)?;
        let outcome = self
            .session
            .changed(&model)
            .map_err(|error| JsError::new(&error.to_string()))?;
        Ok(outcome_json(&outcome))
    }

    /// Every entity's records as they are now, as JSON, for the page to keep.
    pub fn records(&self) -> String {
        Value::Object(self.session.records().clone()).to_string()
    }

    /// The id of the screen that is open, if any.
    pub fn screen(&self) -> Option<String> {
        self.session.screen().map(str::to_owned)
    }
}

fn outcome_json(outcome: &Outcome) -> String {
    let mut value = Map::new();
    value.insert("messages".into(), Value::Array(outcome.messages.clone()));
    value.insert("open".into(), json!(outcome.open));
    value.insert("says".into(), json!(outcome.says));
    value.insert("saved".into(), json!(outcome.saved));
    Value::Object(value).to_string()
}
