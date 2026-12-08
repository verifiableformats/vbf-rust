//! Helpers shared by the tests.

use std::fs;
use std::path::{Path, PathBuf};

/// The root of the repository.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The text of a file in `examples/`.
pub fn example_text(name: &str) -> String {
    fs::read_to_string(root().join("examples").join(name)).expect("the example exists")
}

/// A file in `examples/`, read.
pub fn example(name: &str) -> vbf::File {
    vbf::File::from_json(&example_text(name)).expect("the example reads")
}

/// The names of every file in `examples/`.
#[allow(dead_code)]
pub fn every_example() -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(root().join("examples"))
        .expect("examples/")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| name.ends_with(".vbf.json"))
        .collect();
    names.sort();
    names
}
