//! What a site is published as: a folder of plain HTML pages, one stylesheet, and the files search engines read.

mod common;

use common::example;
use serde_json::json;
use vbf::html::{Flavor, Options, Output, PublishError, publish, publish_page};
use vbf::{File, Language, Locale};

const ADDRESS: &str = "https://graofino.example";

fn place() -> Locale {
    Locale::new(Language::Portuguese, "BRL")
}

fn roastery() -> File {
    example("site-roastery.vbf.json")
}

fn published(file: &File) -> Output {
    publish(file, &Options::new(place()).address(ADDRESS)).expect("the site publishes")
}

fn page<'a>(output: &'a Output, path: &str) -> &'a str {
    output
        .files
        .get(path)
        .unwrap_or_else(|| panic!("{path} is published, among {:?}", output.files.keys()))
}

fn edited(patch: &serde_json::Value) -> File {
    roastery().edit(patch).expect("the edit applies")
}

/// The index of a part in the roastery's parts.
fn at(id: &str) -> usize {
    roastery()
        .parts()
        .position(|part| part.id() == id)
        .expect("the part exists")
}

#[test]
fn each_page_is_a_folder_with_its_own_index_and_the_pictures_are_listed_to_copy() {
    let output = published(&roastery());
    let paths: Vec<&str> = output.files.keys().map(String::as_str).collect();
    assert_eq!(
        paths,
        [
            "404.html",
            "about/index.html",
            "index.html",
            "robots.txt",
            "site.css",
            "sitemap.xml"
        ]
    );
    assert_eq!(output.assets, ["images/bags.jpg", "images/icon.png"]);
}

#[test]
fn a_published_page_runs_no_script_and_carries_no_mark_of_the_editor() {
    let output = published(&roastery());
    for (path, text) in &output.files {
        assert!(!text.contains("<script"), "{path}: {text}");
        assert!(!text.contains("data-vbf-part"), "{path}: {text}");
        assert!(!text.contains("noindex"), "{path}: {text}");
    }
}

#[test]
fn a_preview_marks_each_element_with_its_part_and_is_kept_from_search() {
    let options = Options::new(place())
        .address(ADDRESS)
        .flavor(Flavor::Preview);
    let output = publish(&roastery(), &options).expect("the site publishes");
    let home = page(&output, "index.html");
    assert!(home.contains(r#"data-vbf-part="hero""#), "{home}");
    assert!(
        home.contains(r#"<main class="vbf-page" data-vbf-part="home">"#),
        "{home}"
    );
    assert!(
        home.contains(r#"<meta name="robots" content="noindex">"#),
        "{home}"
    );
    assert!(!home.contains("<script"), "{home}");
    assert!(page(&output, "robots.txt").contains("Disallow: /"));
}

#[test]
fn the_head_tells_search_engines_and_shared_links_what_the_page_is() {
    let output = published(&roastery());
    let home = page(&output, "index.html");
    for expected in [
        "<!doctype html>",
        r#"<html lang="pt-BR">"#,
        r#"<meta charset="utf-8">"#,
        r#"<meta name="viewport" content="width=device-width, initial-scale=1">"#,
        "<title>Grão Fino</title>",
        r#"<meta name="description" content="Small-batch coffee from Minas Gerais, roasted every Tuesday.">"#,
        r#"<link rel="canonical" href="https://graofino.example/">"#,
        r#"<meta property="og:title" content="Grão Fino">"#,
        r#"<meta property="og:url" content="https://graofino.example/">"#,
        r#"<meta property="og:image" content="https://graofino.example/images/bags.jpg">"#,
        r#"<link rel="icon" href="images/icon.png">"#,
        r#"<link rel="stylesheet" href="site.css">"#,
        r#"<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Fraunces:wght@400;700&amp;display=swap">"#,
    ] {
        assert!(home.contains(expected), "{expected} in {home}");
    }
    let about = page(&output, "about/index.html");
    assert!(
        about.contains("<title>Our roastery · Grão Fino</title>"),
        "{about}"
    );
    assert!(
        about.contains(r#"<link rel="stylesheet" href="../site.css">"#),
        "{about}"
    );
    assert!(
        about.contains(r#"<link rel="canonical" href="https://graofino.example/about/">"#),
        "{about}"
    );
    assert!(
        about.contains(r#"<link rel="icon" href="../images/icon.png">"#),
        "{about}"
    );
}

#[test]
fn a_page_names_itself_once_in_a_heading_even_when_its_title_is_hidden() {
    let output = published(&roastery());
    let home = page(&output, "index.html");
    assert!(
        home.contains(r#"<h1 class="vbf-hidden">Grão Fino</h1>"#),
        "{home}"
    );
    let about = page(&output, "about/index.html");
    assert!(
        about.contains(r#"<h1 class="vbf-title">Our roastery</h1>"#),
        "{about}"
    );
}

#[test]
fn parts_become_the_html_that_means_what_they_are() {
    let output = published(&roastery());
    let home = page(&output, "index.html");
    assert!(
        home.contains(r#"<div class="vbf-column vbf-s-hero">"#),
        "{home}"
    );
    assert!(
        home.contains(r#"<p class="vbf-text vbf-s-headline">Coffee roasted every Tuesday</p>"#),
        "{home}"
    );
    assert!(
        home.contains(r#"<a class="vbf-button vbf-plain" href="about/">Our roastery</a>"#),
        "{home}"
    );
    let about = page(&output, "about/index.html");
    assert!(
        about.contains(
            r#"<p class="vbf-text">Two people and one roaster.<br>We roast what we drink.</p>"#
        ),
        "{about}"
    );
    assert!(about.contains(r#"href="../">Back home</a>"#), "{about}");
    assert!(
        about.contains(r#"<a class="vbf-button vbf-secondary vbf-s-link" href="https://www.openstreetmap.org/" rel="noopener">"#),
        "{about}"
    );
}

#[test]
fn the_first_picture_loads_first_and_the_rest_wait_their_turn() {
    let output = published(&roastery());
    let home = page(&output, "index.html");
    assert!(
        home.contains(r#"<img class="vbf-image" src="images/bags.jpg" alt="Three bags of coffee on a wooden table" decoding="async" fetchpriority="high">"#),
        "{home}"
    );
    let file = edited(&json!([
        { "op": "add", "path": format!("/parts/{}/children/-", at("hero")), "value": "bags-2" },
        { "op": "add", "path": "/parts/-", "value": {
            "id": "bags-2", "kind": "app:Image", "src": { "expr": "'images/bags.jpg'" }, "alt": "More bags"
        } },
    ]));
    let home = page(&published(&file), "index.html").to_owned();
    assert!(
        home.contains(r#"alt="More bags" decoding="async" loading="lazy">"#),
        "{home}"
    );
}

#[test]
fn a_picture_says_its_size_when_the_publisher_can_read_it() {
    // A PNG of 640 by 480: its signature and the start of its header.
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend_from_slice(&640u32.to_be_bytes());
    png.extend_from_slice(&480u32.to_be_bytes());
    let read = |path: &str| (path == "images/bags.jpg").then(|| png.clone());
    let options = Options::new(place()).address(ADDRESS).reader(&read);
    let output = publish(&roastery(), &options).expect("the site publishes");
    let home = page(&output, "index.html");
    assert!(home.contains(r#"width="640" height="480""#), "{home}");
}

#[test]
fn expressions_are_worked_out_once_when_the_site_is_published() {
    let output = published(&roastery());
    let home = page(&output, "index.html");
    assert!(home.contains(">R$ 49,90</p>"), "{home}");
    assert!(
        !home.contains("A new roast is coming"),
        "a part hidden by its expression is left out: {home}"
    );
}

#[test]
fn words_and_attributes_are_escaped() {
    let file = edited(&json!([
        { "op": "replace", "path": format!("/parts/{}/text", at("story")), "value": "<script>alert(\"x\")</script> & co" },
        { "op": "replace", "path": format!("/parts/{}/description", at("about")), "value": "\"><script>" },
    ]));
    let about = page(&published(&file), "about/index.html").to_owned();
    assert!(!about.contains("<script"), "{about}");
    assert!(
        about.contains("&lt;script&gt;alert(&quot;x&quot;)&lt;/script&gt; &amp; co"),
        "{about}"
    );
    assert!(
        about.contains(r#"content="&quot;&gt;&lt;script&gt;""#),
        "{about}"
    );
}

#[test]
fn a_link_out_opens_only_a_web_mail_or_phone_address() {
    let file = edited(&json!([
        { "op": "replace", "path": format!("/parts/{}/on/open/expr", at("map")), "value": "'javascript:alert(1)'" },
    ]));
    let error = publish(&file, &Options::new(place())).expect_err("the link is refused");
    assert_eq!(
        error,
        PublishError::Link {
            part: "map".to_owned(),
            address: "javascript:alert(1)".to_owned()
        }
    );
}

#[test]
fn icons_are_the_shared_font_by_name_or_drawn_inline_as_a_path() {
    let output = published(&roastery());
    let about = page(&output, "about/index.html");
    assert!(
        about.contains(r#"<span class="vbf-icon" aria-hidden="true">location_on</span>"#),
        "{about}"
    );
    assert!(about.contains(r#"<link rel="stylesheet" href="https://fonts.googleapis.com/icon?family=Material+Icons">"#), "{about}");
    assert!(
        about.contains(r#"<svg class="vbf-icon" viewBox="0 0 24 24" role="img" aria-label="A coffee leaf"><path d="M12 2C7 7 5 11 5 14a7 7 0 0 0 14 0c0-3-2-7-7-12z"></path></svg>"#),
        "{about}"
    );
    let home = page(&output, "index.html");
    assert!(
        !home.contains("Material+Icons"),
        "a page without a named icon loads no icon font: {home}"
    );
}

#[test]
fn the_stylesheet_holds_the_default_look_the_design_and_every_part_once() {
    let output = published(&roastery());
    let css = page(&output, "site.css");
    for expected in [
        ":where(:root){",
        ":root{--ink:#2b1d14;--paper:#fbf7f2;--accent:#a4502a;--vbf-surface:#fffdfa;--vbf-accent:var(--accent);--vbf-font:Fraunces, Georgia, serif}",
        "@media (prefers-color-scheme: dark){:root{--ink:#f3e9df;--paper:#16100c;--accent:#e9a27a;--vbf-surface:#231912}}",
        ":root .vbf-s-headline{font-size:48px;font-weight:700;line-height:1.05}",
        "@media (prefers-reduced-motion: no-preference){@supports (animation-timeline: view()){:root .vbf-s-rise{animation:rise linear;animation-timeline:view();animation-range:entry 0% entry 100%;animation-fill-mode:backwards}}}",
        ":root .vbf-s-link:hover,:root .vbf-s-link:focus-visible,:root .vbf-s-link:has(:focus-visible){color:var(--ink)}",
        "@keyframes rise{",
        "@media (prefers-reduced-motion: no-preference){@view-transition{navigation:auto}}",
    ] {
        assert!(css.contains(expected), "{expected} in {css}");
    }
    let motion = css
        .find("@media (prefers-reduced-motion: no-preference)")
        .expect("motion is guarded");
    assert!(
        !css[..motion].contains("animation"),
        "no animation outside the guards: {css}"
    );
}

#[test]
fn the_sitemap_lists_each_page_but_the_missing_one_at_the_sites_address() {
    let output = published(&roastery());
    let map = page(&output, "sitemap.xml");
    assert!(
        map.contains("<loc>https://graofino.example/</loc>"),
        "{map}"
    );
    assert!(
        map.contains("<loc>https://graofino.example/about/</loc>"),
        "{map}"
    );
    assert!(!map.contains("404"), "{map}");
    assert!(page(&output, "robots.txt").contains("Sitemap: https://graofino.example/sitemap.xml"));
}

#[test]
fn a_site_without_an_address_has_no_sitemap_and_its_missing_page_names_what_it_uses_from_the_root()
{
    let options = Options::new(place()).root("/sites/grao/");
    let output = publish(&roastery(), &options).expect("the site publishes");
    assert!(!output.files.contains_key("sitemap.xml"));
    assert!(!page(&output, "robots.txt").contains("Sitemap"));
    assert!(!page(&output, "index.html").contains("canonical"));
    let missing = page(&output, "404.html");
    assert!(
        missing.contains(r#"href="/sites/grao/site.css""#),
        "{missing}"
    );
    assert!(
        missing.contains(r#"href="/sites/grao/">Go to the home page</a>"#),
        "{missing}"
    );
    assert!(!missing.contains("canonical"), "{missing}");
}

#[test]
fn one_page_is_published_alone_with_the_same_stylesheet() {
    let options = Options::new(place()).address(ADDRESS);
    let whole = publish(&roastery(), &options).expect("the site publishes");
    let one = publish_page(&roastery(), "/about", &options).expect("the page publishes");
    let paths: Vec<&str> = one.files.keys().map(String::as_str).collect();
    assert_eq!(paths, ["about/index.html", "site.css"]);
    assert_eq!(one.files["site.css"], whole.files["site.css"]);
    assert_eq!(
        one.files["about/index.html"],
        whole.files["about/index.html"]
    );
    assert_eq!(
        publish_page(&roastery(), "/nowhere", &options),
        Err(PublishError::Page("/nowhere".to_owned()))
    );
}

#[test]
fn publishing_twice_gives_the_same_files() {
    assert_eq!(published(&roastery()), published(&roastery()));
}

#[test]
fn a_screen_without_an_address_is_not_a_page() {
    let file = edited(&json!([{ "op": "remove", "path": format!("/parts/{}/path", at("about")) }]));
    let error = publish(&file, &Options::new(place())).expect_err("the file is not a site");
    assert_eq!(error, PublishError::Address("about".to_owned()));
}

#[test]
fn the_smallest_site_is_one_page() {
    let output = publish(&example("site-smallest.vbf.json"), &Options::new(place()))
        .expect("the site publishes");
    let paths: Vec<&str> = output.files.keys().map(String::as_str).collect();
    assert_eq!(paths, ["index.html", "robots.txt", "site.css"]);
    assert_eq!(output.assets, Vec::<String>::new());
    assert!(page(&output, "index.html").contains("Hello, world."));
}

#[test]
fn the_language_and_currency_the_design_says_win_over_the_options() {
    let design = at("design");
    let file = edited(&json!([
        { "op": "add", "path": format!("/parts/{design}/language"), "value": "pt-BR" },
        { "op": "add", "path": format!("/parts/{design}/currency"), "value": "BRL" }
    ]));
    let output = publish(&file, &Options::new(Locale::new(Language::English, "USD")))
        .expect("the site publishes");
    let home = page(&output, "index.html");
    assert!(home.contains("<html lang=\"pt-BR\">"), "{home}");
    assert!(home.contains("R$ 49,90"), "{home}");
}

#[test]
fn a_language_the_words_do_not_know_still_names_the_pages() {
    let design = at("design");
    let file = edited(&json!([
        { "op": "add", "path": format!("/parts/{design}/language"), "value": "es" }
    ]));
    let output = publish(&file, &Options::new(place())).expect("the site publishes");
    let home = page(&output, "index.html");
    assert!(home.contains("<html lang=\"es\">"), "{home}");
    assert!(home.contains("R$ 49,90"), "{home}");
}
