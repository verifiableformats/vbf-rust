//! One page: its head, which tells browsers, search engines and shared links what it is, and its body.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use super::parts::Writer;
use super::site::{Place, Site, beside};
use super::{Flavor, PublishError, escape};
use crate::file::Part;

/// The icon font named icons are drawn with, linked only by pages that show one.
const ICON_FONT: &str = "https://fonts.googleapis.com/icon?family=Material+Icons";

/// A page: the file it is written to and its HTML. The files beside the VBF file it shows are added to `assets`.
pub(super) fn page(
    site: &Site<'_>,
    screen: Part<'_>,
    assets: &mut BTreeSet<String>,
) -> Result<(String, String), PublishError> {
    let path = screen.text("path").unwrap_or("/");
    let place = Place::new(site, path);
    let mut writer = Writer::new(site, &place);
    let body = writer.screen(screen)?;
    assets.extend(writer.assets.iter().cloned());

    let head = head(site, screen, path, &place, writer.icon_font, assets);
    let html = format!(
        "<!doctype html>\n<html lang=\"{}\">\n<head>\n{head}</head>\n<body>\n{body}</body>\n</html>\n",
        site.place.language().tag()
    );
    Ok((Place::file_name(path), html))
}

/// The head of a page: what it is to browsers, search engines and shared links, and what it loads.
fn head(
    site: &Site<'_>,
    screen: Part<'_>,
    path: &str,
    place: &Place,
    icon_font: bool,
    assets: &mut BTreeSet<String>,
) -> String {
    let title = screen.text("title").unwrap_or_default();
    let name = site.file.name();
    let description = screen.text("description");
    let canonical = site.canonical(path);
    let mut head = String::from("<meta charset=\"utf-8\">\n");
    head.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    let full_title = if path == "/" || title == name || name.is_empty() {
        title.to_owned()
    } else {
        format!("{title} · {name}")
    };
    put(&mut head, "<title>", &full_title, "</title>");
    if let Some(description) = description {
        put(
            &mut head,
            "<meta name=\"description\" content=\"",
            description,
            "\">",
        );
    }
    if site.flavor == Flavor::Preview {
        head.push_str("<meta name=\"robots\" content=\"noindex\">\n");
    }
    if let Some(canonical) = &canonical {
        put(
            &mut head,
            "<link rel=\"canonical\" href=\"",
            canonical,
            "\">",
        );
    }
    head.push_str(&shared(site, screen, canonical.as_deref(), assets));
    let design = site.file.parts().find(|part| part.kind() == "app:Design");
    if let Some(icon) = design.and_then(|design| design.text("icon")) {
        if beside(icon) {
            assets.insert(icon.to_owned());
        }
        put(
            &mut head,
            "<link rel=\"icon\" href=\"",
            &place.file(icon),
            "\">",
        );
    }
    for font in &site.fonts {
        put(&mut head, "<link rel=\"stylesheet\" href=\"", font, "\">");
    }
    if icon_font {
        put(
            &mut head,
            "<link rel=\"stylesheet\" href=\"",
            ICON_FONT,
            "\">",
        );
    }
    put(
        &mut head,
        "<link rel=\"stylesheet\" href=\"",
        &place.file("site.css"),
        "\">",
    );
    head
}

/// What a shared link shows of a page: its site, title, words, address and picture.
fn shared(
    site: &Site<'_>,
    screen: Part<'_>,
    canonical: Option<&str>,
    assets: &mut BTreeSet<String>,
) -> String {
    let name = site.file.name();
    let title = screen.text("title").unwrap_or_default();
    let description = screen.text("description");
    let mut head = String::new();
    head.push_str("<meta property=\"og:type\" content=\"website\">\n");
    if !name.is_empty() {
        put(
            &mut head,
            "<meta property=\"og:site_name\" content=\"",
            name,
            "\">",
        );
    }
    put(
        &mut head,
        "<meta property=\"og:title\" content=\"",
        title,
        "\">",
    );
    if let Some(description) = description {
        put(
            &mut head,
            "<meta property=\"og:description\" content=\"",
            description,
            "\">",
        );
    }
    if let Some(canonical) = canonical {
        put(
            &mut head,
            "<meta property=\"og:url\" content=\"",
            canonical,
            "\">",
        );
    }
    if let Some(image) = screen.text("image") {
        if beside(image) {
            assets.insert(image.to_owned());
        }
        let absolute = if image.starts_with("https://") {
            Some(image.to_owned())
        } else {
            site.address
                .as_ref()
                .map(|address| format!("{address}{}{image}", site.root))
        };
        if let Some(absolute) = absolute {
            put(
                &mut head,
                "<meta property=\"og:image\" content=\"",
                &absolute,
                "\">",
            );
            head.push_str("<meta name=\"twitter:card\" content=\"summary_large_image\">\n");
        }
    }
    head
}

/// One line of the head: a value, escaped, between its markup.
fn put(head: &mut String, before: &str, value: &str, after: &str) {
    let _ = writeln!(head, "{before}{}{after}", escape(value));
}
