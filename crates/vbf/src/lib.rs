//! Read, edit, explain and draw files in the Verifiable Build Format (VBF).
//!
//! A VBF file describes what is built, such as an app, from parts of known kinds. This crate reads a file
//! ([`File`]), changes it with JSON Patch edits ([`File::edit`]), explains it in plain words ([`explain`]) and
//! draws its screens as [A2UI](https://a2ui.org) 1.0 messages ([`a2ui`]), with its styles written as CSS ([`css`]).
//!
//! It does not check a file: the verifier does, with the packs the file uses. Drawing expects a file the verifier
//! has accepted, and says so when it meets a part it cannot draw.

pub mod a2ui;
pub mod css;
mod edit;
mod expr;
mod file;
pub mod html;
mod locale;
pub mod run;
mod words;

pub use edit::EditError;
pub use file::{File, Part, ReadError};
pub use locale::{Language, Locale, UnknownLanguage};
pub use words::explain;
