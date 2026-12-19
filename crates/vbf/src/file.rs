//! Reading a file.

use std::collections::HashMap;
use std::fmt;

use serde_json::{Map, Value};

use crate::edit::{self, EditError};

/// The version of the format this crate reads.
const VERSION: &str = "vbf/0";

/// A VBF file, read.
///
/// The file keeps its JSON as it was given, and offers the parts, data and records it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct File {
    value: Value,
    parts: HashMap<String, usize>,
}

/// Why a text could not be read as a VBF file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadError {
    /// The text is not JSON.
    Json(String),
    /// The file is not of the version this crate reads; holds the `$schema` it has, if any.
    Version(Option<String>),
    /// The file lacks something reading needs.
    Shape {
        /// Where, as a JSON Pointer.
        at: String,
        /// What is wrong, in plain words.
        says: String,
    },
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(message) => write!(f, "this is not JSON: {message}"),
            Self::Version(Some(found)) => {
                write!(
                    f,
                    "this is not a VBF 0 file: $schema is \"{found}\", and \"{VERSION}\" is expected"
                )
            }
            Self::Version(None) => write!(
                f,
                "this is not a VBF 0 file: $schema \"{VERSION}\" is missing"
            ),
            Self::Shape { at, says } => write!(f, "{at}: {says}"),
        }
    }
}

impl std::error::Error for ReadError {}

fn shape(at: impl Into<String>, says: impl Into<String>) -> ReadError {
    ReadError::Shape {
        at: at.into(),
        says: says.into(),
    }
}

impl File {
    /// Reads a file from its text.
    ///
    /// # Errors
    ///
    /// When the text is not JSON, not of version 0, or lacks the parts reading needs.
    pub fn from_json(text: &str) -> Result<Self, ReadError> {
        let value =
            serde_json::from_str(text).map_err(|error| ReadError::Json(error.to_string()))?;
        Self::from_value(value)
    }

    /// Reads a file from its JSON.
    ///
    /// # Errors
    ///
    /// When the file is not of version 0 or lacks the parts reading needs.
    pub fn from_value(value: Value) -> Result<Self, ReadError> {
        match value.get("$schema") {
            Some(Value::String(version)) if version == VERSION => {}
            Some(other) => {
                return Err(ReadError::Version(Some(match other {
                    Value::String(text) => text.clone(),
                    other => other.to_string(),
                })));
            }
            None => return Err(ReadError::Version(None)),
        }
        if !value.get("name").is_some_and(Value::is_string) {
            return Err(shape("/name", "a text name is required"));
        }
        let Some(list) = value.get("parts").and_then(Value::as_array) else {
            return Err(shape("/parts", "a list of parts is required"));
        };
        let mut parts = HashMap::new();
        for (index, part) in list.iter().enumerate() {
            let Some(id) = part.get("id").and_then(Value::as_str) else {
                return Err(shape(
                    format!("/parts/{index}/id"),
                    "every part has a text id",
                ));
            };
            if !part.get("kind").is_some_and(Value::is_string) {
                return Err(shape(
                    format!("/parts/{index}/kind"),
                    "every part has a text kind",
                ));
            }
            if parts.insert(id.to_owned(), index).is_some() {
                return Err(shape(
                    format!("/parts/{index}/id"),
                    format!("the id {id} is already used"),
                ));
            }
        }
        for (field, says) in [
            ("data", "data is an object of entities"),
            ("records", "records is an object of lists"),
        ] {
            if value.get(field).is_some_and(|found| !found.is_object()) {
                return Err(shape(format!("/{field}"), says));
            }
        }
        Ok(Self { value, parts })
    }

    /// The JSON of the file.
    pub fn as_value(&self) -> &Value {
        &self.value
    }

    /// What is built, in the words of whoever asked for it.
    pub fn name(&self) -> &str {
        self.value["name"].as_str().unwrap_or_default()
    }

    /// The packs the file uses, such as `food@0.1.0`.
    pub fn uses(&self) -> Vec<&str> {
        texts(self.value.get("uses"))
    }

    /// The blocks the runtime must provide, such as `payments`.
    pub fn needs(&self) -> Vec<&str> {
        texts(self.value.get("needs"))
    }

    /// The roles of the file, by id.
    pub fn roles(&self) -> Option<&Map<String, Value>> {
        self.value.get("roles").and_then(Value::as_object)
    }

    /// The entities of the file, by name.
    pub fn data(&self) -> Option<&Map<String, Value>> {
        self.value.get("data").and_then(Value::as_object)
    }

    /// The parts, in the order of the file.
    pub fn parts(&self) -> impl Iterator<Item = Part<'_>> {
        self.value["parts"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|value| Part { value })
    }

    /// The part with this id.
    pub fn part(&self, id: &str) -> Option<Part<'_>> {
        self.parts.get(id).map(|&index| Part {
            value: &self.value["parts"][index],
        })
    }

    /// The part that holds this one: the screen or container that shows it, or the list that draws it for each record.
    pub fn holder(&self, id: &str) -> Option<Part<'_>> {
        self.parts().find(|part| {
            part.texts("children").contains(&id)
                || part.text("template") == Some(id)
                || part
                    .get("tabs")
                    .and_then(Value::as_array)
                    .is_some_and(|tabs| {
                        tabs.iter()
                            .any(|tab| tab.get("child").and_then(Value::as_str) == Some(id))
                    })
        })
    }

    /// The screens, in the order of the file.
    pub fn screens(&self) -> Vec<Part<'_>> {
        self.parts()
            .filter(|part| part.kind() == "app:Screen")
            .collect()
    }

    /// The screen that opens first.
    pub fn start_screen(&self) -> Option<Part<'_>> {
        self.parts()
            .find(|part| part.kind() == "app:Screen" && part.value["start"] == Value::Bool(true))
    }

    /// The entity whose records are of this kind, such as `Item` for `food:MenuItem`.
    pub fn entity_of_kind(&self, kind: &str) -> Option<&str> {
        self.data()?
            .iter()
            .find(|(_, entity)| entity["kind"] == kind)
            .map(|(name, _)| name.as_str())
    }

    /// The records an entity starts with; none when the file has none for it.
    pub fn records(&self, entity: &str) -> &[Value] {
        self.value
            .get("records")
            .and_then(|records| records.get(entity))
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice)
    }

    /// Applies a JSON Patch edit to a copy of the file.
    ///
    /// The whole edit applies, or nothing does: the file itself never changes.
    ///
    /// # Errors
    ///
    /// When the patch is not a JSON Patch, an operation fails, or the edited file does not read.
    pub fn edit(&self, patch: &Value) -> Result<Self, EditError> {
        let value = edit::apply(&self.value, patch)?;
        Self::from_value(value).map_err(EditError::Result)
    }
}

fn texts(value: Option<&Value>) -> Vec<&str> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

/// One part of a file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part<'a> {
    value: &'a Value,
}

impl<'a> Part<'a> {
    /// The id of the part.
    pub fn id(&self) -> &'a str {
        self.value["id"].as_str().unwrap_or_default()
    }

    /// The kind of the part, such as `app:Screen`.
    pub fn kind(&self) -> &'a str {
        self.value["kind"].as_str().unwrap_or_default()
    }

    /// A field of the part.
    pub fn get(&self, field: &str) -> Option<&'a Value> {
        self.value.get(field)
    }

    /// A text field of the part.
    pub fn text(&self, field: &str) -> Option<&'a str> {
        self.value.get(field).and_then(Value::as_str)
    }

    /// A field of the part that lists texts, such as the children of a screen.
    pub fn texts(&self, field: &str) -> Vec<&'a str> {
        texts(self.value.get(field))
    }

    /// The JSON of the part.
    pub fn as_value(&self) -> &'a Value {
        self.value
    }
}
