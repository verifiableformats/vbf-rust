//! Editing a file with JSON Patch (RFC 6902).

use std::fmt;

use serde_json::Value;

use crate::file::ReadError;

/// Why an edit was not applied. The file is never changed by an edit that fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditError {
    /// The edit is not a JSON Patch.
    Patch(String),
    /// An operation could not apply.
    Operation {
        /// The index of the operation in the edit, from 0.
        index: usize,
        /// Why, in plain words.
        says: String,
    },
    /// The edited file would not read.
    Result(ReadError),
}

impl EditError {
    /// The index of the operation that failed, when one did.
    pub fn operation(&self) -> Option<usize> {
        match self {
            Self::Operation { index, .. } => Some(*index),
            Self::Patch(_) | Self::Result(_) => None,
        }
    }
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Patch(message) => write!(f, "this is not a JSON Patch: {message}"),
            Self::Operation { index, says } => write!(f, "operation {index}: {says}"),
            Self::Result(error) => write!(f, "the edited file would not read: {error}"),
        }
    }
}

impl std::error::Error for EditError {}

/// Applies every operation of a patch to a copy of `value`.
pub(crate) fn apply(value: &Value, patch: &Value) -> Result<Value, EditError> {
    let patch: json_patch::Patch = serde_json::from_value(patch.clone())
        .map_err(|error| EditError::Patch(error.to_string()))?;
    let mut copy = value.clone();
    json_patch::patch(&mut copy, &patch).map_err(|error| EditError::Operation {
        index: error.operation,
        says: error.kind.to_string(),
    })?;
    Ok(copy)
}
