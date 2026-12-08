//! `vbf`: draw, explain and edit files in the Verifiable Build Format.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use serde_json::Value;
use vbf::a2ui::{self, Options};
use vbf::{File, Language, Locale};

/// Draw, explain and edit files in the Verifiable Build Format (VBF).
#[derive(Parser)]
#[command(name = "vbf", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print a screen as A2UI 1.0 messages.
    Screen {
        /// The VBF file.
        file: PathBuf,
        /// The id of the screen.
        screen: String,
        #[command(flatten)]
        place: Place,
        /// The table the screen is drawn for, so a cart shows its order.
        #[arg(long)]
        table: Option<String>,
    },
    /// Print the surface of one item of a menu, where a person makes its choices, as A2UI 1.0 messages.
    Item {
        /// The VBF file.
        file: PathBuf,
        /// The id of the menu part.
        menu: String,
        /// The id of the item.
        item: String,
        #[command(flatten)]
        place: Place,
    },
    /// Explain a file in plain words.
    Explain {
        /// The VBF file.
        file: PathBuf,
        /// The language: en or pt-BR.
        #[arg(long, default_value = "en")]
        lang: Language,
    },
    /// Apply a JSON Patch edit and print the edited file. The file itself is not changed.
    Edit {
        /// The VBF file.
        file: PathBuf,
        /// The JSON Patch file (RFC 6902).
        patch: PathBuf,
    },
}

/// Where the screens are used.
#[derive(Args)]
struct Place {
    /// The language: en or pt-BR.
    #[arg(long, default_value = "en")]
    lang: Language,
    /// The ISO 4217 code of the currency prices are in, such as BRL.
    #[arg(long)]
    currency: String,
}

impl Place {
    fn options(&self) -> Options {
        Options::new(Locale::new(self.lang, &self.currency))
    }
}

/// Tells a failure about a file and ends with 1.
fn fail(file: &Path, error: impl std::fmt::Display) -> ExitCode {
    eprintln!("{}: {error}", file.display());
    ExitCode::from(1)
}

fn read(file: &Path) -> Result<File, ExitCode> {
    let text = fs::read_to_string(file).map_err(|error| fail(file, error))?;
    File::from_json(&text).map_err(|error| fail(file, error))
}

fn print(value: &impl serde::Serialize) {
    println!(
        "{}",
        serde_json::to_string_pretty(value).expect("JSON values always serialize")
    );
}

fn run(command: Command) -> Result<(), ExitCode> {
    match command {
        Command::Screen {
            file,
            screen,
            place,
            table,
        } => {
            let read = read(&file)?;
            let mut options = place.options();
            if let Some(table) = table {
                options = options.table(table);
            }
            let messages =
                a2ui::screen(&read, &screen, &options).map_err(|error| fail(&file, error))?;
            print(&messages);
        }
        Command::Item {
            file,
            menu,
            item,
            place,
        } => {
            let read = read(&file)?;
            let messages = a2ui::item(&read, &menu, &item, &place.options())
                .map_err(|error| fail(&file, error))?;
            print(&messages);
        }
        Command::Explain { file, lang } => {
            print!("{}", vbf::explain(&read(&file)?, lang));
        }
        Command::Edit { file, patch } => {
            let read = read(&file)?;
            let text = fs::read_to_string(&patch).map_err(|error| fail(&patch, error))?;
            let edit: Value = serde_json::from_str(&text).map_err(|error| fail(&patch, error))?;
            let edited = read.edit(&edit).map_err(|error| fail(&file, error))?;
            print(edited.as_value());
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(code) => code,
    }
}
