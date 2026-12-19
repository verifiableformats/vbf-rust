//! Styles as CSS: values, the classes of a part's styles, the sheet of a design, and the guards every motion gets.

use serde_json::{Value, json};
use vbf::css::{design_sheet, style_classes, style_name, value};

const SCOPE: &str = "#vbf";

fn styles(given: &Value) -> Vec<Value> {
    given.as_array().expect("a list of styles").clone()
}

#[test]
fn a_value_is_written_as_css_writes_it_a_number_in_pixels_where_the_property_takes_a_length() {
    assert_eq!(value("padding", &json!(16)).as_deref(), Some("16px"));
    assert_eq!(
        value("padding", &json!("12px 20px")).as_deref(),
        Some("12px 20px")
    );
    assert_eq!(value("opacity", &json!(0.5)).as_deref(), Some("0.5"));
    assert_eq!(value("fontWeight", &json!(700)).as_deref(), Some("700"));
    assert_eq!(value("lineHeight", &json!(1.05)).as_deref(), Some("1.05"));
    assert_eq!(value("--gap", &json!(8)).as_deref(), Some("8"));
    assert_eq!(value("margin", &json!(0)).as_deref(), Some("0"));
    assert_eq!(value("margin", &json!(-0.0)).as_deref(), Some("0"));
}

#[test]
fn a_value_never_loads_an_address_nor_leaves_its_declaration() {
    for unsafe_value in [
        "url(https://example.com/a.png)",
        "URL(x)",
        "url (x)",
        "image-set(a 1x)",
        "expression(alert(1))",
        "red; } body { color: blue",
        "red</style>",
        "@import 'x'",
        "a\\62 c",
        "",
    ] {
        assert_eq!(
            value("background", &json!(unsafe_value)),
            None,
            "{unsafe_value}"
        );
    }
    assert_eq!(value("color", &json!(true)), None);
}

#[test]
fn the_styles_of_a_part_are_classes_one_per_named_style_and_one_per_block_of_declarations() {
    let drawn = style_classes(
        &styles(&json!(["title", "app:Button", { "gap": 16 }])),
        SCOPE,
        None,
    );
    assert_eq!(drawn.classes[..2], ["vbf-s-title", "vbf-s-app-Button"]);
    let inline = &drawn.classes[2];
    assert!(inline.starts_with("vbf-i-"), "{inline}");
    assert_eq!(drawn.css, format!("{SCOPE} .{inline}{{gap:16px}}"));
}

#[test]
fn a_style_named_by_a_kind_has_its_colon_written_as_a_dash() {
    assert_eq!(style_name("app:Button"), "vbf-s-app-Button");
    assert_eq!(style_name("card"), "vbf-s-card");
}

#[test]
fn a_style_that_holds_while_a_condition_is_true_gets_a_class_of_its_own_stronger_than_the_rest() {
    let design = json!({ "styles": { "chosen": { "opacity": 0.5 } } });
    let drawn = style_classes(
        &styles(&json!([
            { "padding": 16 },
            { "when": { "@path": "parts/dish/when/0" }, "style": { "outline": "2px solid red" } },
            { "when": { "@path": "/parts/dish/when/1" }, "style": "chosen" },
        ])),
        SCOPE,
        Some(&design),
    );
    assert_eq!(drawn.classes.len(), 1);
    let paths: Vec<&str> = drawn.conditions.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(paths, ["parts/dish/when/0", "/parts/dish/when/1"]);
    let outline = &drawn.conditions[0].name;
    let chosen = &drawn.conditions[1].name;
    assert!(outline.starts_with("vbf-w-"), "{outline}");
    assert!(drawn.css.contains(&format!(
        "{SCOPE} .{outline}.{outline}{{outline:2px solid red}}"
    )));
    assert!(
        drawn
            .css
            .contains(&format!("{SCOPE} .{chosen}.{chosen}{{opacity:0.5}}"))
    );
}

#[test]
fn the_same_block_gets_the_same_class_every_time() {
    let block = json!([{ "color": "red", "padding": 4 }]);
    let first = style_classes(&styles(&block), SCOPE, None);
    let second = style_classes(&styles(&block), SCOPE, None);
    assert_eq!(first.classes, second.classes);
    let other = style_classes(
        &styles(&json!([{ "color": "blue", "padding": 4 }])),
        SCOPE,
        None,
    );
    assert_ne!(first.classes, other.classes);
}

#[test]
fn a_class_name_is_the_same_as_the_web_runtime_gives() {
    // FNV-1a of the block's JSON, in base 36, as packages/web/src/design.ts writes it.
    let drawn = style_classes(&styles(&json!([{ "gap": 16 }])), SCOPE, None);
    assert_eq!(drawn.classes, ["vbf-i-dk5lra"]);
}

#[test]
fn a_style_holds_states_and_media_conditions_and_hover_also_answers_the_keyboard() {
    let drawn = style_classes(
        &styles(&json!([{
            "color": "black",
            ":hover": { "color": "green" },
            ":disabled": { "opacity": 0.4 },
            "@media (prefers-color-scheme: dark)": { "color": "white", ":hover": { "color": "lime" } },
        }])),
        SCOPE,
        None,
    );
    let name = format!("{SCOPE} .{}", drawn.classes[0]);
    let keyboard = format!("{name}:focus-visible,{name}:has(:focus-visible)");
    let css = &drawn.css;
    assert!(css.contains(&format!("{name}{{color:black}}")), "{css}");
    assert!(
        css.contains(&format!("{name}:hover,{keyboard}{{color:green}}")),
        "{css}"
    );
    assert!(
        css.contains(&format!(
            "{name}:is(:disabled,[aria-disabled=\"true\"]),{name}:has(:disabled){{opacity:0.4}}"
        )),
        "{css}"
    );
    assert!(
        css.contains(&format!(
            "@media (prefers-color-scheme: dark){{{name}{{color:white}}{name}:hover,{keyboard}{{color:lime}}}}"
        )),
        "{css}"
    );
}

#[test]
fn hover_leaves_the_keyboard_to_a_focus_style_the_file_writes() {
    let drawn = style_classes(
        &styles(
            &json!([{ ":hover": { "color": "green" }, ":focus-visible": { "outline": "2px solid" } }]),
        ),
        SCOPE,
        None,
    );
    let name = format!("{SCOPE} .{}", drawn.classes[0]);
    assert!(
        drawn.css.contains(&format!("{name}:hover{{color:green}}")),
        "{}",
        drawn.css
    );
    assert!(drawn.css.contains(&format!(
        "{name}:focus-visible,{name}:has(:focus-visible){{outline:2px solid}}"
    )));
}

#[test]
fn an_unsafe_declaration_is_left_out_and_the_rest_kept() {
    let drawn = style_classes(
        &styles(&json!([{ "color": "red", "background": "url(x)", "a}b": "red" }])),
        SCOPE,
        None,
    );
    assert!(drawn.css.contains("{color:red}"), "{}", drawn.css);
    assert!(!drawn.css.contains("url"));
    assert!(!drawn.css.contains("a}b"));
}

#[test]
fn an_unknown_media_condition_or_state_is_left_out() {
    let drawn = style_classes(
        &styles(&json!([{
            "color": "red",
            "@media screen{body": { "color": "blue" },
            ":nth-child(2)": { "color": "green" },
        }])),
        SCOPE,
        None,
    );
    assert!(!drawn.css.contains("blue"), "{}", drawn.css);
    assert!(!drawn.css.contains("green"), "{}", drawn.css);
}

#[test]
fn motion_plays_only_for_people_who_have_not_asked_for_less() {
    let drawn = style_classes(
        &styles(&json!([{
            "color": "red",
            "transition": "transform 200ms ease",
            "animation": "rise 400ms ease-out",
            ":hover": { "transform": "translateY(-2px)" },
        }])),
        SCOPE,
        None,
    );
    let name = format!("{SCOPE} .{}", drawn.classes[0]);
    let css = &drawn.css;
    assert!(css.contains(&format!("{name}{{color:red}}")), "{css}");
    assert!(
        css.contains(&format!(
            "@media (prefers-reduced-motion: no-preference){{{name}{{transition:transform 200ms ease;animation:rise 400ms ease-out}}}}"
        )),
        "{css}"
    );
    assert!(
        !css.contains(&format!("{name}{{color:red;transition")),
        "{css}"
    );
}

#[test]
fn a_scroll_effect_plays_only_where_the_browser_can_and_never_starts_the_part_hidden() {
    let drawn = style_classes(
        &styles(&json!([{
            "animation": "rise linear",
            "animationTimeline": "view()",
            "animationRange": "entry 0% cover 30%",
        }])),
        SCOPE,
        None,
    );
    let name = format!("{SCOPE} .{}", drawn.classes[0]);
    assert_eq!(
        drawn.css,
        format!(
            "@media (prefers-reduced-motion: no-preference){{@supports (animation-timeline: view()){{{name}{{animation:rise linear;animation-timeline:view();animation-range:entry 0% cover 30%;animation-fill-mode:backwards}}}}}}"
        )
    );
}

#[test]
fn a_scroll_effect_keeps_a_fill_mode_the_file_writes() {
    let drawn = style_classes(
        &styles(
            &json!([{ "animation": "rise linear", "animationTimeline": "view()", "animationFillMode": "both" }]),
        ),
        SCOPE,
        None,
    );
    assert!(
        drawn.css.contains("animation-fill-mode:both"),
        "{}",
        drawn.css
    );
    assert!(!drawn.css.contains("backwards"), "{}", drawn.css);
}

#[test]
fn a_part_that_morphs_between_pages_does_so_only_with_motion_allowed() {
    let drawn = style_classes(
        &styles(&json!([{ "viewTransitionName": "hero" }])),
        SCOPE,
        None,
    );
    let name = format!("{SCOPE} .{}", drawn.classes[0]);
    assert_eq!(
        drawn.css,
        format!(
            "@media (prefers-reduced-motion: no-preference){{{name}{{view-transition-name:hero}}}}"
        )
    );
}

fn design() -> Value {
    json!({
        "variables": {
            "--leaf": "#0b5d3b",
            "@media (prefers-color-scheme: dark)": { "--leaf": "#5fd39a" },
        },
        "app": { "backgroundColor": "var(--ground)", "padding": 24 },
        "styles": {
            "title": { "fontSize": 40 },
            "app:Button": { "borderRadius": 999, ":active": { "scale": 0.97 } },
        },
        "keyframes": {
            "rise": { "from": { "opacity": 0 }, "50%": { "opacity": 0.5 }, "to": { "opacity": 1 } },
            "Bad name": { "to": { "opacity": 1 } },
        },
        "fonts": [
            { "family": "Fraunces", "src": "https://fonts.googleapis.com/css2?family=Fraunces:wght@400;700&display=swap" },
            { "family": "Mine", "src": "https://example.com/mine.woff2", "weight": "100 900", "style": "italic" },
            { "family": "Bad", "src": "http://example.com/bad.woff2" },
        ],
    })
}

#[test]
fn a_design_is_one_sheet_variables_the_app_named_styles_and_keyframes_inside_its_scope() {
    let sheet = design_sheet(Some(&design()), SCOPE);
    let css = &sheet.css;
    for expected in [
        format!("{SCOPE}{{--leaf:#0b5d3b}}"),
        format!("@media (prefers-color-scheme: dark){{{SCOPE}{{--leaf:#5fd39a}}}}"),
        format!("{SCOPE}{{background-color:var(--ground);padding:24px}}"),
        format!("{SCOPE} .vbf-s-title{{font-size:40px}}"),
        format!("{SCOPE} .vbf-s-app-Button{{border-radius:999px}}"),
        format!("{SCOPE} .vbf-s-app-Button:active{{scale:0.97}}"),
        "@keyframes rise{from{opacity:0}50%{opacity:0.5}to{opacity:1}}".to_owned(),
    ] {
        assert!(css.contains(&expected), "{expected} in {css}");
    }
    assert!(!css.contains("Bad name"), "{css}");
}

#[test]
fn a_design_loads_its_fonts_from_https_only_a_stylesheet_link_or_a_font_face() {
    let sheet = design_sheet(Some(&design()), SCOPE);
    assert_eq!(
        sheet.links,
        ["https://fonts.googleapis.com/css2?family=Fraunces:wght@400;700&display=swap"]
    );
    assert!(sheet.css.contains(
        "@font-face{font-family:\"Mine\";src:url(\"https://example.com/mine.woff2\") format(\"woff2\");font-weight:100 900;font-style:italic;font-display:swap}"
    ));
    assert!(!sheet.css.contains("bad.woff2"));
}

#[test]
fn no_design_is_an_empty_sheet() {
    assert_eq!(design_sheet(None, SCOPE), vbf::css::Sheet::default());
}
