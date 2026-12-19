//! The site as a whole: its pages and their addresses, the classes and stylesheet every page shares, links between
//! pages and to pictures, and the files search engines read.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;

use serde_json::{Map, Value, json};

use super::{Flavor, Options, PublishError, Reader, escape};
use crate::a2ui::design;
use crate::css::{design_sheet, style_classes};
use crate::expr::Scope;
use crate::file::{File, Part};
use crate::locale::{Language, Locale};

/// The default look: what a site that says nothing of its own looks like.
const BASE: &str = include_str!("base.css");
/// Where every rule of the site sits: the whole page.
const SCOPE: &str = ":root";
/// Pages cross-fade into one another, for people who have not asked for less motion.
const PAGE_TRANSITION: &str =
    "@media (prefers-reduced-motion: no-preference){@view-transition{navigation:auto}}";

/// The place a site's words are written for and the tag of their language: what the design says, else the options'.
/// A language the words of the format do not know still names the pages; money and dates then follow the options.
fn written_in(file: &File, options: &Locale) -> (Locale, String) {
    let design = file.parts().find(|part| part.kind() == "app:Design");
    let tag = design.and_then(|design| design.text("language"));
    let language = tag
        .and_then(|tag| tag.parse::<Language>().ok())
        .unwrap_or(options.language());
    let currency = design
        .and_then(|design| design.text("currency"))
        .unwrap_or(options.currency());
    let lang = tag.unwrap_or(language.tag()).to_owned();
    (Locale::new(language, currency), lang)
}

/// A site being published.
pub(super) struct Site<'f> {
    pub file: &'f File,
    pub place: Locale,
    /// The BCP 47 tag of the language the pages are written in.
    pub lang: String,
    /// The https address, without a closing `/`.
    pub address: Option<String>,
    /// The path the site is served under, starting and ending with `/`.
    pub root: String,
    pub flavor: Flavor,
    pub read: Option<Reader<'f>>,
    /// Every screen, in the order of the file.
    pub pages: Vec<Part<'f>>,
    /// The path of each screen, by its id.
    paths: HashMap<&'f str, &'f str>,
    /// The classes of each part, by its id.
    classes: HashMap<&'f str, Vec<String>>,
    pub css: String,
    /// The font stylesheets every page links.
    pub fonts: Vec<String>,
    pub scope: Scope,
}

impl<'f> Site<'f> {
    pub fn new(file: &'f File, options: &Options<'f>) -> Result<Self, PublishError> {
        let address = match &options.address {
            Some(address) => Some(checked_address(address)?),
            None => None,
        };
        let root = checked_root(&options.root)?;
        let pages = file.screens();
        let mut paths = HashMap::new();
        for screen in &pages {
            let path = screen
                .text("path")
                .ok_or_else(|| PublishError::Address(screen.id().to_owned()))?;
            paths.insert(screen.id(), path);
        }
        let (place, lang) = written_in(file, &options.place);
        let scope = Scope::new(&Map::new(), None).place(place.clone());
        let design_value = design::design(file);
        let sheet = design_sheet(design_value.as_ref(), SCOPE);
        let mut css = String::from(BASE);
        css.push_str(&sheet.css);
        let mut classes = HashMap::new();
        let mut written = BTreeSet::new();
        for part in file.parts() {
            if part.kind() == "app:Design" {
                continue;
            }
            let styles = settled(&scope, part, design::styles(file, part))?;
            let drawn = style_classes(&styles, SCOPE, design_value.as_ref());
            let mut names = drawn.classes;
            names.extend(drawn.conditions.into_iter().map(|condition| condition.name));
            // The rules of a part's own declarations are written once, however many parts share them.
            if !drawn.css.is_empty() && written.insert(drawn.css.clone()) {
                css.push_str(&drawn.css);
            }
            classes.insert(part.id(), names);
        }
        css.push_str(PAGE_TRANSITION);
        css.push('\n');
        Ok(Self {
            file,
            place,
            lang,
            address,
            root,
            flavor: options.flavor,
            read: options.read,
            pages,
            paths,
            classes,
            css,
            fonts: sheet.links,
            scope,
        })
    }

    /// The classes of a part's styles.
    pub fn classes(&self, id: &str) -> &[String] {
        self.classes.get(id).map_or(&[], Vec::as_slice)
    }

    /// The path of a screen, by its id.
    pub fn path_of(&self, screen: &str) -> Option<&'f str> {
        self.paths.get(screen).copied()
    }

    /// The robots file: every page may be read, with the sitemap when there is one; a preview is read by none.
    pub fn robots(&self) -> String {
        if self.flavor == Flavor::Preview {
            return "User-agent: *\nDisallow: /\n".to_owned();
        }
        let mut text = "User-agent: *\nAllow: /\n".to_owned();
        if let Some(address) = &self.address {
            let _ = writeln!(text, "Sitemap: {address}{}sitemap.xml", self.root);
        }
        text
    }

    /// The sitemap, listing every page but the one for a missing address, when the site has an address.
    pub fn sitemap(&self) -> Option<String> {
        let address = self.address.as_ref()?;
        if self.flavor == Flavor::Preview {
            return None;
        }
        let mut map = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
        );
        for screen in &self.pages {
            let path = self.paths[screen.id()];
            if path == "/404" {
                continue;
            }
            let _ = writeln!(
                map,
                "  <url><loc>{}</loc></url>",
                escape(&format!("{address}{}", self.under_root(path)))
            );
        }
        map.push_str("</urlset>\n");
        Some(map)
    }

    /// The canonical address of a page, when the site has an address and the page is not the one for a missing
    /// address.
    pub fn canonical(&self, path: &str) -> Option<String> {
        let address = self.address.as_ref()?;
        (path != "/404").then(|| format!("{address}{}", self.under_root(path)))
    }

    /// The address of a page from the host's root: the site's root and the page's folder.
    fn under_root(&self, path: &str) -> String {
        format!("{}{}", self.root, folder(path))
    }
}

/// Where a page is written and how links reach it from another page.
pub(super) struct Place {
    /// How many folders down the page is, for relative links.
    depth: usize,
    /// Whether links name what they reach from the site's root, as the page for a missing address does.
    absolute: bool,
    root: String,
}

impl Place {
    pub fn new(site: &Site<'_>, path: &str) -> Self {
        let absolute = path == "/404";
        let depth = if absolute {
            0
        } else {
            path.split('/')
                .filter(|segment| !segment.is_empty())
                .count()
        };
        Self {
            depth,
            absolute,
            root: site.root.clone(),
        }
    }

    /// The file a page is written to.
    pub fn file_name(path: &str) -> String {
        match path {
            "/" => "index.html".to_owned(),
            "/404" => "404.html".to_owned(),
            other => format!("{}/index.html", &other[1..]),
        }
    }

    /// A link to a page, by its path.
    pub fn page(&self, path: &str) -> String {
        let target = folder(path);
        if self.absolute {
            return format!("{}{target}", self.root);
        }
        let link = format!("{}{target}", "../".repeat(self.depth));
        if link.is_empty() {
            "./".to_owned()
        } else {
            link
        }
    }

    /// A link to a file of the site, such as its stylesheet or a picture beside the VBF file; an https address
    /// stays as it is.
    pub fn file(&self, path: &str) -> String {
        if path.starts_with("https://") {
            return path.to_owned();
        }
        if self.absolute {
            format!("{}{path}", self.root)
        } else {
            format!("{}{path}", "../".repeat(self.depth))
        }
    }
}

/// The folder of a page from the site's root: empty for `/`, else the path without its first `/` and with a last one.
fn folder(path: &str) -> String {
    if path == "/" {
        String::new()
    } else {
        format!("{}/", &path[1..])
    }
}

/// Whether a path names a file beside the VBF file, which is copied with the site.
pub(super) fn beside(path: &str) -> bool {
    !path.is_empty()
        && !path.contains("://")
        && !path.starts_with('/')
        && path
            .split('/')
            .all(|segment| !segment.is_empty() && !segment.starts_with('.'))
}

/// A part's styles with each one that holds only while an expression is true settled now: kept, as a style of its
/// own that wins over the part's others, while it is true, and left out while it is not.
fn settled(scope: &Scope, part: Part<'_>, styles: Vec<Value>) -> Result<Vec<Value>, PublishError> {
    let mut kept = Vec::with_capacity(styles.len());
    for style in styles {
        if let Some(when) = style.get("when") {
            let holds = scope
                .holds(Some(when))
                .map_err(|message| PublishError::Expression {
                    part: part.id().to_owned(),
                    message,
                })?;
            if holds {
                kept.push(json!({ "when": { "@path": "" }, "style": style.get("style").cloned().unwrap_or(Value::Null) }));
            }
        } else {
            kept.push(style);
        }
    }
    Ok(kept)
}

fn checked_address(address: &str) -> Result<String, PublishError> {
    let trimmed = address.trim_end_matches('/');
    let ok = trimmed.strip_prefix("https://").is_some_and(|rest| {
        !rest.is_empty()
            && !rest
                .chars()
                .any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | '?' | '#'))
    });
    if ok {
        Ok(trimmed.to_owned())
    } else {
        Err(PublishError::Option(format!(
            "the address {address} is not an https address"
        )))
    }
}

fn checked_root(root: &str) -> Result<String, PublishError> {
    let mut root = root.to_owned();
    if !root.starts_with('/') {
        root.insert(0, '/');
    }
    if !root.ends_with('/') {
        root.push('/');
    }
    let ok = root.split('/').all(|segment| {
        segment != ".."
            && segment
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    });
    if ok {
        Ok(root)
    } else {
        Err(PublishError::Option(format!(
            "the root {root} is not a path"
        )))
    }
}
