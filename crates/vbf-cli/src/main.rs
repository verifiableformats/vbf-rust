//! `vbf`: draw, explain, edit and publish files in the Verifiable Build Format.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use serde_json::Value;
use vbf::a2ui::{self, Options};
use vbf::html::{self, Flavor};
use vbf::{File, Language, Locale};

/// Draw, explain, edit and publish files in the Verifiable Build Format (VBF).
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
    /// Publish the screens that have a path as a static site: one HTML page each, a style sheet, and the pictures.
    Publish {
        /// The VBF file. Pictures it names are read beside it.
        file: PathBuf,
        /// The folder to write the site in. It must be new or empty.
        out: PathBuf,
        /// The language, en or pt-BR, when the design does not say the language of the words.
        #[arg(long, default_value = "en")]
        lang: Language,
        /// The ISO 4217 code of the currency prices are in, when the design does not say it.
        #[arg(long)]
        currency: Option<String>,
        /// The https address the site is served at, for canonical links, the sitemap and previews in other apps.
        #[arg(long)]
        address: Option<String>,
        /// The path the site is served under, such as /docs/.
        #[arg(long)]
        root: Option<String>,
        /// Mark each element with its part and keep search engines out, for a preview while the site is made.
        #[arg(long)]
        preview: bool,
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

/// The options of a publish, from the command's flags.
struct Publish {
    lang: Language,
    currency: Option<String>,
    address: Option<String>,
    root: Option<String>,
    preview: bool,
}

/// Publishes a file into a folder that is new or empty. Nothing is written when any page or picture fails.
fn publish(file: &Path, out: &Path, flags: Publish) -> Result<(), ExitCode> {
    let read_file = read(file)?;
    if fs::read_dir(out).is_ok_and(|mut entries| entries.next().is_some()) {
        return Err(fail(out, "the folder is not empty"));
    }
    let beside = file.parent().unwrap_or_else(|| Path::new("."));
    let reader = |name: &str| fs::read(beside.join(name)).ok();
    let said = read_file
        .parts()
        .find(|part| part.kind() == "app:Design")
        .and_then(|design| design.text("currency"));
    let Some(currency) = flags.currency.as_deref().or(said) else {
        return Err(fail(
            file,
            "say the currency of its prices with --currency, or in the design's currency",
        ));
    };
    let mut options = html::Options::new(Locale::new(flags.lang, currency))
        .reader(&reader)
        .flavor(if flags.preview {
            Flavor::Preview
        } else {
            Flavor::Published
        });
    if let Some(address) = flags.address {
        options = options.address(address);
    }
    if let Some(root) = flags.root {
        options = options.root(root);
    }
    let output = html::publish(&read_file, &options).map_err(|error| fail(file, error))?;
    let mut pictures = Vec::with_capacity(output.assets.len());
    for name in &output.assets {
        let bytes =
            fs::read(beside.join(name)).map_err(|error| fail(file, format!("{name}: {error}")))?;
        pictures.push((name, bytes));
    }
    let texts = output
        .files
        .iter()
        .map(|(name, text)| (name, text.as_bytes()));
    let pictures = pictures
        .iter()
        .map(|(name, bytes)| (*name, bytes.as_slice()));
    for (name, bytes) in texts.chain(pictures) {
        let path = out.join(name);
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(|error| fail(folder, error))?;
        }
        fs::write(&path, bytes).map_err(|error| fail(&path, error))?;
        println!("{name}");
    }
    Ok(())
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
        Command::Publish {
            file,
            out,
            lang,
            currency,
            address,
            root,
            preview,
        } => publish(
            &file,
            &out,
            Publish {
                lang,
                currency,
                address,
                root,
                preview,
            },
        )?,
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(code) => code,
    }
}
