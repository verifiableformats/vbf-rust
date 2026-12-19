//! Publishes a site: a file whose screens each have an address, written as plain HTML pages and one stylesheet that
//! any host serves, with no script.
//!
//! Each screen is a page at its `path`: `/` is `index.html`, `/about` is `about/index.html`, and `/404` is `404.html`,
//! the page a host answers for an address the site does not have. Expressions are worked out once, here, with no
//! person and no records, so a page is the same for everyone. Links between pages are relative, so the folder works
//! from any host or from a disk; the page for a missing address names what it uses from the site's root instead,
//! because a host answers it at any address.
//!
//! The publisher reads no disk: [`Options::reader`] gives it the bytes of a picture beside the file, to learn its
//! size, and [`Output`] lists the files to write and the pictures to copy, by their paths beside the file.
//!
//! It expects a file the verifier has accepted with the `site` pack, and says so when it meets one it cannot publish.

mod page;
mod parts;
mod site;
mod size;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::file::{File, Part};
use crate::locale::Locale;

/// How the pages are published.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Flavor {
    /// For the web: plain pages, found by search engines.
    #[default]
    Published,
    /// For an editor: each element names its part in `data-vbf-part`, and search engines are asked to stay away.
    Preview,
}

/// Reads the bytes of a file beside the VBF file, by its path, such as `images/bags.jpg`.
pub type Reader<'a> = &'a dyn Fn(&str) -> Option<Vec<u8>>;

/// Where and how a site is published.
#[derive(Clone)]
pub struct Options<'a> {
    place: Locale,
    address: Option<String>,
    root: String,
    flavor: Flavor,
    read: Option<Reader<'a>>,
}

impl<'a> Options<'a> {
    /// Options for a place, whose language the pages say they are in and whose money `money` writes; published, at
    /// the root of a host, with no address.
    #[must_use]
    pub fn new(place: Locale) -> Self {
        Self {
            place,
            address: None,
            root: "/".to_owned(),
            flavor: Flavor::Published,
            read: None,
        }
    }

    /// The https address the site is served at, such as `https://example.com`, for canonical links, link previews
    /// and the sitemap.
    #[must_use]
    pub fn address(mut self, address: impl Into<String>) -> Self {
        self.address = Some(address.into());
        self
    }

    /// The path the site is served under on its host, `/` by default, such as `/sites/mine/` for a preview.
    #[must_use]
    pub fn root(mut self, root: impl Into<String>) -> Self {
        self.root = root.into();
        self
    }

    /// Published or preview.
    #[must_use]
    pub fn flavor(mut self, flavor: Flavor) -> Self {
        self.flavor = flavor;
        self
    }

    /// How to read a picture beside the file, so each picture says its size and the page does not move as it loads.
    #[must_use]
    pub fn reader(mut self, read: Reader<'a>) -> Self {
        self.read = Some(read);
        self
    }
}

/// What publishing gives: the files to write, by their path in the site's folder, and the files beside the VBF file
/// to copy into the folder at the same path.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Output {
    /// The text of each file, by its path in the folder, such as `about/index.html`.
    pub files: BTreeMap<String, String>,
    /// The files to copy, by their path beside the VBF file, such as `images/bags.jpg`.
    pub assets: Vec<String>,
}

/// Why a file cannot be published.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PublishError {
    /// A screen has no `path`, so it is not a page.
    Address(String),
    /// No screen has this path.
    Page(String),
    /// A part opens an address that is not a web, mail or phone address.
    Link {
        /// The part.
        part: String,
        /// The address it opens.
        address: String,
    },
    /// A part does something a link cannot do, or is of a kind a static page does not show.
    Static(String),
    /// An expression of a part does not work out.
    Expression {
        /// The part.
        part: String,
        /// What went wrong.
        message: String,
    },
    /// An option is not usable: the address is not https, or the root is not a path.
    Option(String),
}

impl fmt::Display for PublishError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Address(screen) => {
                write!(f, "the screen {screen} has no path, so it is not a page")
            }
            Self::Page(path) => write!(f, "no screen is at {path}"),
            Self::Link { part, address } => {
                write!(
                    f,
                    "the part {part} opens {address}, which is not a web, mail or phone address"
                )
            }
            Self::Static(part) => write!(f, "the part {part} cannot be shown on a static page"),
            Self::Expression { part, message } => {
                write!(f, "an expression of the part {part} fails: {message}")
            }
            Self::Option(problem) => write!(f, "{problem}"),
        }
    }
}

impl std::error::Error for PublishError {}

/// Publishes every page of a site, its stylesheet, and the files search engines read.
///
/// # Errors
///
/// When a screen has no path, an expression fails, a link opens an address that is not a web, mail or phone address,
/// a part cannot be shown on a static page, or an option is not usable.
pub fn publish(file: &File, options: &Options<'_>) -> Result<Output, PublishError> {
    let site = site::Site::new(file, options)?;
    let mut output = Output::default();
    let mut assets = BTreeSet::new();
    for screen in &site.pages {
        let (name, text) = page::page(&site, *screen, &mut assets)?;
        output.files.insert(name, text);
    }
    output.files.insert("site.css".to_owned(), site.css.clone());
    output.files.insert("robots.txt".to_owned(), site.robots());
    if let Some(map) = site.sitemap() {
        output.files.insert("sitemap.xml".to_owned(), map);
    }
    output.assets = assets.into_iter().collect();
    Ok(output)
}

/// Publishes one page, by its path, and the stylesheet, so an editor refreshes only the page that changed.
///
/// # Errors
///
/// As [`publish`], and when no screen is at the path.
pub fn publish_page(
    file: &File,
    path: &str,
    options: &Options<'_>,
) -> Result<Output, PublishError> {
    let site = site::Site::new(file, options)?;
    let screen: Part<'_> = *site
        .pages
        .iter()
        .find(|screen| screen.text("path") == Some(path))
        .ok_or_else(|| PublishError::Page(path.to_owned()))?;
    let mut assets = BTreeSet::new();
    let (name, text) = page::page(&site, screen, &mut assets)?;
    let mut output = Output::default();
    output.files.insert(name, text);
    output.files.insert("site.css".to_owned(), site.css.clone());
    output.assets = assets.into_iter().collect();
    Ok(output)
}

/// Text written safely inside HTML, as words or as the value of an attribute.
pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}
