# vbf for Rust

Read, edit, explain and draw files in the [Verifiable Build Format](https://verifiableformats.org/vbf) (VBF).

A VBF file describes what is built, such as the menu of a restaurant with table orders, from parts of known kinds.
This SDK reads a file, changes it with [JSON Patch](https://www.rfc-editor.org/rfc/rfc6902) edits, explains it in
words the person it is built for can approve, and draws its screens as [A2UI](https://a2ui.org) 1.0 messages that
any A2UI renderer shows, on the web, in native apps and inside assistants.

It does not check a file: the [verifier](https://github.com/verifiableformats/verifier) does, with the packs the file
uses. Drawing expects a file the verifier has accepted.

| Crate                       | What it is                                       |
| --------------------------- | ------------------------------------------------ |
| [`vbf`](crates/vbf)         | The library: read, edit, explain and draw.       |
| [`vbf-cli`](crates/vbf-cli) | The `vbf` command.                               |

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
the runtime finds the action in the file; the events are listed in the documentation of the `a2ui` module.

## The command

```sh
cargo install --path crates/vbf-cli
vbf explain restaurant-menu.vbf.json --lang pt-BR
vbf screen restaurant-menu.vbf.json menu --currency BRL --lang pt-BR --table t1
vbf item restaurant-menu.vbf.json dishes burger --currency BRL
vbf edit restaurant-menu.vbf.json price.patch.json > edited.vbf.json
```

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
