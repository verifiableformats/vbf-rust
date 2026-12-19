//! Each part as the HTML that means what it is: words as paragraphs, pictures as images, buttons as links, and
//! containers as boxes laid out by the default look and the part's styles.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use serde_json::Value;

use super::site::{Place, Site, beside};
use super::size::size;
use super::{Flavor, PublishError, escape};
use crate::file::Part;

/// Writes the parts of one page.
pub(super) struct Writer<'s, 'f> {
    site: &'s Site<'f>,
    place: &'s Place,
    /// Whether a picture was written yet: the first loads at once, the rest as they come into view.
    first_image: bool,
    /// Whether the page shows an icon of the shared font.
    pub icon_font: bool,
    /// The files beside the VBF file the page shows.
    pub assets: BTreeSet<String>,
}

impl<'s, 'f> Writer<'s, 'f> {
    pub fn new(site: &'s Site<'f>, place: &'s Place) -> Self {
        Self {
            site,
            place,
            first_image: true,
            icon_font: false,
            assets: BTreeSet::new(),
        }
    }

    /// The body of a page: a `main` element with the screen's title as its heading, hidden when the screen shows a
    /// heading of its own, and its parts in order.
    pub fn screen(&mut self, screen: Part<'_>) -> Result<String, PublishError> {
        let mut html = format!("<main{}>\n", self.attributes(screen, "vbf-page"));
        let title = escape(screen.text("title").unwrap_or_default());
        let class = if screen.get("hide_title") == Some(&Value::Bool(true)) {
            "vbf-hidden"
        } else {
            "vbf-title"
        };
        let _ = writeln!(html, "<h1 class=\"{class}\">{title}</h1>");
        for child in screen.texts("children") {
            html.push_str(&self.part(child)?);
        }
        html.push_str("</main>\n");
        Ok(html)
    }

    /// A part by its id, or nothing when its `visible` expression does not hold.
    fn part(&mut self, id: &str) -> Result<String, PublishError> {
        let Some(part) = self.site.file.part(id) else {
            return Err(PublishError::Static(id.to_owned()));
        };
        if !self
            .site
            .scope
            .holds(part.get("visible"))
            .map_err(|message| failed(part, message))?
        {
            return Ok(String::new());
        }
        let html = match part.kind() {
            "app:Text" => {
                let words = self.words(part, "value", "text")?;
                format!(
                    "<p{}>{}</p>\n",
                    self.attributes(part, "vbf-text"),
                    lines(&words)
                )
            }
            "app:Image" => self.image(part)?,
            "app:Row" | "app:Column" | "app:Card" => {
                let class = match part.kind() {
                    "app:Row" => "vbf-row",
                    "app:Column" => "vbf-column",
                    _ => "vbf-card",
                };
                let mut html = format!("<div{}>\n", self.attributes(part, class));
                for child in part.texts("children") {
                    html.push_str(&self.part(child)?);
                }
                html.push_str("</div>\n");
                html
            }
            "app:Button" => self.button(part)?,
            "app:Divider" => {
                let class = if part.text("axis") == Some("vertical") {
                    "vbf-divider vbf-vertical"
                } else {
                    "vbf-divider"
                };
                format!("<hr{}>\n", self.attributes(part, class))
            }
            "app:Icon" => {
                let label = part.text("label");
                let glyph = part.get("name").cloned().unwrap_or(Value::Null);
                format!("{}\n", self.icon(Some(part), &glyph, label))
            }
            "app:Video" | "app:Audio" => self.media(part)?,
            _ => return Err(PublishError::Static(id.to_owned())),
        };
        Ok(html)
    }

    /// The attributes every element of a part has: its classes, the base class of its kind first, and in a preview
    /// the id of its part.
    fn attributes(&self, part: Part<'_>, base: &str) -> String {
        let mut classes = vec![base.to_owned()];
        classes.extend(self.site.classes(part.id()).iter().cloned());
        let mut attributes = format!(" class=\"{}\"", escape(&classes.join(" ")));
        if self.site.flavor == Flavor::Preview {
            let _ = write!(attributes, " data-vbf-part=\"{}\"", escape(part.id()));
        }
        attributes
    }

    /// The words of a part: computed by the expression of `computed`, or written in `written`.
    fn words(&self, part: Part<'_>, computed: &str, written: &str) -> Result<String, PublishError> {
        match part.get(computed) {
            Some(value) => {
                let value = self
                    .site
                    .scope
                    .value(value)
                    .map_err(|message| failed(part, message))?;
                Ok(self.as_words(&value))
            }
            None => Ok(part.text(written).unwrap_or_default().to_owned()),
        }
    }

    /// A value as words: a date as the place writes it, a list joined by commas.
    fn as_words(&self, value: &Value) -> String {
        match value {
            Value::Null => String::new(),
            Value::String(text) => self.site.place.date(text).unwrap_or_else(|| text.clone()),
            Value::Array(items) => items
                .iter()
                .map(|item| self.as_words(item))
                .collect::<Vec<_>>()
                .join(", "),
            other => other.to_string(),
        }
    }

    /// The address an expression of a part computes, as text.
    fn address(&self, part: Part<'_>, field: &str) -> Result<Option<String>, PublishError> {
        let Some(value) = part.get(field) else {
            return Ok(None);
        };
        match self
            .site
            .scope
            .value(value)
            .map_err(|message| failed(part, message))?
        {
            Value::String(address) if !address.is_empty() => Ok(Some(address)),
            Value::Null => Ok(None),
            other => Err(failed(part, format!("{other} is not an address"))),
        }
    }

    /// A file a part shows: an https address as it is, or a file beside the VBF file, which is copied with the site.
    fn source(&mut self, part: Part<'_>, address: &str) -> Result<String, PublishError> {
        if address.starts_with("https://") {
            return Ok(address.to_owned());
        }
        if !beside(address) {
            return Err(failed(
                part,
                format!("{address} is neither an https address nor a file beside the file"),
            ));
        }
        self.assets.insert(address.to_owned());
        Ok(self.place.file(address))
    }

    /// A picture: its size when it can be read, so the page does not move as it loads; the first of the page loads at
    /// once, the rest as they come into view.
    fn image(&mut self, part: Part<'_>) -> Result<String, PublishError> {
        let address = self.address(part, "src")?.unwrap_or_default();
        let src = self.source(part, &address)?;
        let mut html = format!(
            "<img{} src=\"{}\" alt=\"{}\"",
            self.attributes(part, "vbf-image"),
            escape(&src),
            escape(part.text("alt").unwrap_or_default())
        );
        if let Some((width, height)) = self
            .site
            .read
            .and_then(|read| read(&address))
            .and_then(|bytes| size(&bytes))
        {
            let _ = write!(html, " width=\"{width}\" height=\"{height}\"");
        }
        html.push_str(" decoding=\"async\"");
        if self.first_image {
            html.push_str(" fetchpriority=\"high\"");
            self.first_image = false;
        } else {
            html.push_str(" loading=\"lazy\"");
        }
        html.push_str(">\n");
        Ok(html)
    }

    /// A video or a sound with the browser's own controls.
    fn media(&mut self, part: Part<'_>) -> Result<String, PublishError> {
        let address = self.address(part, "src")?.unwrap_or_default();
        let src = self.source(part, &address)?;
        if part.kind() == "app:Audio" {
            let label = escape(part.text("description").unwrap_or_default());
            return Ok(format!(
                "<audio{} src=\"{}\" controls preload=\"metadata\" aria-label=\"{label}\"></audio>\n",
                self.attributes(part, "vbf-audio"),
                escape(&src)
            ));
        }
        let mut html = format!(
            "<video{} src=\"{}\" controls preload=\"metadata\"",
            self.attributes(part, "vbf-video"),
            escape(&src)
        );
        if let Some(poster) = self.address(part, "poster")? {
            let poster = self.source(part, &poster)?;
            let _ = write!(html, " poster=\"{}\"", escape(&poster));
        }
        html.push_str("></video>\n");
        Ok(html)
    }

    /// A button, as a link: to another page (`go`) or to an address (`open`). Its face is its words, with its icon
    /// before them, or the icon alone with the words kept for assistive technology.
    fn button(&mut self, part: Part<'_>) -> Result<String, PublishError> {
        let action = part.get("on").cloned().unwrap_or(Value::Null);
        let (href, out) = if let Some(screen) = action.get("go").and_then(Value::as_str) {
            let path = self
                .site
                .path_of(screen)
                .ok_or_else(|| PublishError::Static(part.id().to_owned()))?;
            (self.place.page(path), false)
        } else if let Some(open) = action.get("open") {
            let address = match self
                .site
                .scope
                .value(open)
                .map_err(|message| failed(part, message))?
            {
                Value::String(address) => address,
                other => other.to_string(),
            };
            if !linkable(&address) {
                return Err(PublishError::Link {
                    part: part.id().to_owned(),
                    address,
                });
            }
            (address, true)
        } else {
            return Err(PublishError::Static(part.id().to_owned()));
        };
        let variant = match part.text("variant") {
            Some("primary") => "vbf-primary",
            Some("plain") => "vbf-plain",
            _ => "vbf-secondary",
        };
        let label = escape(&self.words(part, "value", "label")?);
        let hidden = part.get("label_hidden") == Some(&Value::Bool(true));
        let mut face = String::new();
        if let Some(glyph) = part.get("icon") {
            face.push_str(&self.icon(None, glyph, None));
        }
        if hidden {
            let _ = write!(face, "<span class=\"vbf-hidden\">{label}</span>");
        } else {
            face.push_str(&label);
        }
        let rel = if out { " rel=\"noopener\"" } else { "" };
        Ok(format!(
            "<a{} href=\"{}\"{rel}>{face}</a>\n",
            self.attributes(part, &format!("vbf-button {variant}")),
            escape(&href)
        ))
    }

    /// An icon: a name of the shared set, drawn with its font, or a path drawn inline. With a label it is a picture
    /// that assistive technology reads; without, it is hidden from it.
    fn icon(&mut self, part: Option<Part<'_>>, glyph: &Value, label: Option<&str>) -> String {
        let attributes = part.map_or_else(
            || " class=\"vbf-icon\"".to_owned(),
            |part| self.attributes(part, "vbf-icon"),
        );
        let named = match label {
            Some(label) => format!(" role=\"img\" aria-label=\"{}\"", escape(label)),
            None => " aria-hidden=\"true\"".to_owned(),
        };
        if let Some(path) = glyph.get("path").and_then(Value::as_str) {
            return format!(
                "<svg{attributes} viewBox=\"0 0 24 24\"{named}><path d=\"{}\"></path></svg>",
                escape(path)
            );
        }
        self.icon_font = true;
        let name = glyph.as_str().unwrap_or_default();
        format!(
            "<span{attributes}{named}>{}</span>",
            escape(&ligature(name))
        )
    }
}

/// Words with each line break kept.
fn lines(words: &str) -> String {
    words
        .split('\n')
        .map(escape)
        .collect::<Vec<_>>()
        .join("<br>")
}

/// The ligature of an icon of the shared font: its name in the set, such as `locationOn`, written `location_on`.
fn ligature(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            out.push('_');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// Whether a link may open an address: a web, mail or phone address.
fn linkable(address: &str) -> bool {
    let lower = address.to_ascii_lowercase();
    ["https://", "http://", "mailto:", "tel:"]
        .iter()
        .any(|scheme| lower.starts_with(scheme) && lower.len() > scheme.len())
}

fn failed(part: Part<'_>, message: String) -> PublishError {
    PublishError::Expression {
        part: part.id().to_owned(),
        message,
    }
}
