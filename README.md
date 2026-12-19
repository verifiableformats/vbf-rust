# vbf for Rust

Read, edit, explain and draw files in the [Verifiable Build Format](https://verifiableformats.org/vbf) (VBF).

A VBF file describes what is built, such as the menu of a restaurant with table orders, from parts of known kinds.
This SDK reads a file, changes it with [JSON Patch](https://www.rfc-editor.org/rfc/rfc6902) edits, explains it in
words the person it is built for can approve, and draws its screens as [A2UI](https://a2ui.org) 1.0 messages that
any A2UI renderer shows, on the web, in native apps and inside assistants.

It does not check a file: the [verifier](https://github.com/verifiableformats/verifier) does, with the packs the file
uses. Drawing expects a file the verifier has accepted.

| Crate                         | What it is                                      |
| ----------------------------- | ----------------------------------------------- |
| [`vbf`](crates/vbf)           | The library: read, edit, explain, draw and run. |
| [`vbf-cli`](crates/vbf-cli)   | The `vbf` command.                              |
| [`vbf-wasm`](crates/vbf-wasm) | The runtime for web pages, through WebAssembly. |

## The library

```rust
use vbf::a2ui::{self, Options};
use vbf::{File, Language, Locale};

let file = File::from_json(&std::fs::read_to_string("restaurant-menu.vbf.json")?)?;
print!("{}", vbf::explain(&file, Language::English));

let options = Options::new(Locale::new(Language::Portuguese, "BRL")).table("t1");
let messages = a2ui::screen(&file, "menu", &options)?;

let cheaper = file.edit(&serde_json::json!([
    { "op": "replace", "path": "/records/Item/1/price", "value": 2190 }
]))?;
```

An edit applies whole or not at all, and never changes the file it is made on.

Each screen is one A2UI surface on the basic catalog. Pressing something sends an A2UI event named after the part, so
the runtime finds the action in the file; the events are listed in the documentation of the `a2ui` module. How the file
looks, in CSS, travels in A2UI extensions: the surface's `vbf_design` holds the design and each component's `vbf_style`
the styles of its part, so a renderer that does not know them still draws every part.

The `css` module writes those styles as CSS: the sheet of a design and the classes of each part's styles. Every rule
that moves something plays only for people who have not asked for less motion, and an effect that follows scrolling
plays only where the browser can.

## Running a file

A session runs a file for one person: it draws the screen that opens first, runs the actions of the parts people
press, and keeps the records. The renderer sends each event with the data model of its surface, which holds what the
person typed; the session answers with the messages to show.

```rust
use vbf::run::Session;

let mut session = Session::new(file, Locale::new(Language::English, "USD"))
    .user(serde_json::json!({ "id": "ana", "role": "team" }))
    .today("2026-12-10");
let outcome = session.start()?;                       // the first screen
let outcome = session.event("add", &context, &model)?; // a button: go, set, save, remove, open
let outcome = session.changed(&model)?;              // a person typed: what the parts show again
let records = session.records();                     // what the host keeps
```

Expressions are [CEL](https://cel.dev), evaluated with the same extensions and budget as the verifier, with no clock
and no network. A session refuses to save while a check of the screen fails, and writes only the entities the
person's role may write. `call` actions go through blocks the host binds, so a session leaves them to the host.

`vbf-wasm` gives the same session to a web page, with JSON in and out:

```sh
cargo build -p vbf-wasm --target wasm32-unknown-unknown --release
wasm-bindgen --target web --out-dir pkg target/wasm32-unknown-unknown/release/vbf_wasm.wasm
```

## Publishing a site

A file whose screens have addresses is also a site. `html::publish` writes each screen as a page of plain HTML at its
address, with one style sheet and no script, so the site is read the same by people, search engines and machines that
fetch it. Expressions are worked out when the site is published, links between screens become links between pages,
and a screen at `/404` becomes the page a host shows for an address it does not have.

```rust
use vbf::html::{self, Flavor, Options};

let read = |name: &str| std::fs::read(name).ok();
let options = Options::new(Locale::new(Language::English, "USD"))
    .address("https://example.org") // canonical links, a sitemap and og:image
    .reader(&read);                 // the width and height of each image
let output = html::publish(&file, &options)?;
for (name, text) in &output.files { /* index.html, about/index.html, site.css, robots.txt, ... */ }
for name in &output.assets { /* images the pages show, to copy beside them */ }
```

The pages are in the language the design says its words are written in, with its currency; the locale of the options
is used where the design says nothing.

`Flavor::Preview` marks each element with the part it comes from and asks search engines not to index the pages, for
an editor that shows the site while it is made; `html::publish_page` writes one page of it.

## The command

```sh
cargo install --path crates/vbf-cli
vbf explain restaurant-menu.vbf.json --lang pt-BR
vbf screen restaurant-menu.vbf.json menu --currency BRL --lang pt-BR --table t1
vbf item restaurant-menu.vbf.json dishes burger --currency BRL
vbf edit restaurant-menu.vbf.json price.patch.json > edited.vbf.json
vbf publish site-roastery.vbf.json public/ --currency BRL --lang pt-BR --address https://example.org
```

`vbf publish` writes the site into a folder that is new or empty, with the pictures the pages show copied from beside
the file, and writes nothing when a page or a picture fails.

## Development

```sh
scripts/fetch-a2ui.sh        # once: the A2UI 1.0 schemas the tests check every surface against
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --all --check
```

The A2UI schemas come from the npm package `@a2ui/web_core` and are kept in `target/`, never in the repository.
`examples/` is copied from the [vbf](https://github.com/verifiableformats/vbf) repository and the repository of each
pack, such as [vbf-pack-food](https://github.com/verifiableformats/vbf-pack-food); `examples/SOURCE.md` names the
commits. Run `scripts/sync-examples.sh path/to/vbf path/to/packs`, with each pack cloned into `packs/<id>`, to copy them
again.

Commits follow [Conventional Commits](https://www.conventionalcommits.org) and are signed off under the
[Developer Certificate of Origin](https://developercertificate.org) (`git commit -s`).

## License

[Apache License 2.0](LICENSE).
