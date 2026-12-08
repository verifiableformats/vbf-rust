//! Explaining a file in plain words.

use std::fmt::Write as _;

use serde_json::Value;

use crate::file::{File, Part};
use crate::locale::Language;

/// Explains a file in plain words: what it uses, who uses it, its data and its screens.
///
/// The text is for the person a file is built for, who approves it without reading JSON. Names written in the file,
/// such as titles and texts, are kept as they are.
pub fn explain(file: &File, language: Language) -> String {
    let say = Say::of(language);
    let mut out = String::new();
    out.push_str(file.name());
    out.push_str("\n\n");
    out.push_str(&say.uses(&file.uses(), &file.needs()));
    out.push('\n');

    let _ = write!(out, "\n{}\n", say.people);
    let roles = file.roles().filter(|roles| !roles.is_empty());
    let anyone = if roles.is_some() {
        say.anyone_without_role
    } else {
        say.anyone_every
    };
    let _ = writeln!(out, "- {anyone}");
    for (id, role) in roles.into_iter().flatten() {
        let login = role["login"] == Value::Bool(true);
        let mut line = format!(
            "- {id}, {}",
            if login { say.signs_in } else { say.no_login }
        );
        if let Some(says) = role.get("says").and_then(Value::as_str) {
            line.push_str(": ");
            line.push_str(says);
        }
        out.push_str(&line);
        out.push_str(".\n");
    }

    if let Some(data) = file.data().filter(|data| !data.is_empty()) {
        let _ = write!(out, "\n{}\n", say.data);
        for (name, entity) in data {
            let kind = entity["kind"].as_str().unwrap_or_default();
            let mut line = format!("- {name}: {}.", say.kind_noun(kind));
            line.push(' ');
            line.push_str(&say.access(entity.get("access")));
            line.push(' ');
            line.push_str(&say.start_with(file.records(name).len()));
            out.push_str(&line);
            out.push('\n');
        }
    }

    let screens = file.screens();
    if !screens.is_empty() {
        let _ = write!(out, "\n{}\n", say.screens);
        for (index, screen) in screens.iter().enumerate() {
            let title = screen.text("title").unwrap_or_else(|| screen.id());
            let first = if screen.get("start") == Some(&Value::Bool(true)) {
                say.first_screen
            } else {
                ""
            };
            let who = screen.text("role").unwrap_or(say.anyone_lower);
            let _ = writeln!(out, "{}. {title}{first}, {} {who}:", index + 1, say.for_);
            for child in screen.texts("children") {
                let line = file
                    .part(child)
                    .map_or_else(|| child.to_owned(), |part| say.part(file, part));
                let _ = writeln!(out, "   - {line}");
            }
        }
    }
    out
}

/// The sentences of one language.
struct Say {
    language: Language,
    people: &'static str,
    data: &'static str,
    screens: &'static str,
    anyone_every: &'static str,
    anyone_without_role: &'static str,
    anyone_lower: &'static str,
    signs_in: &'static str,
    no_login: &'static str,
    first_screen: &'static str,
    for_: &'static str,
    and: &'static str,
}

impl Say {
    fn of(language: Language) -> Self {
        match language {
            Language::English => Self {
                language,
                people: "People",
                data: "Data",
                screens: "Screens",
                anyone_every: "Anyone: every screen.",
                anyone_without_role: "Anyone: every screen without a role.",
                anyone_lower: "anyone",
                signs_in: "who signs in",
                no_login: "without signing in",
                first_screen: ", the first screen",
                for_: "for",
                and: "and",
            },
            Language::Portuguese => Self {
                language,
                people: "Pessoas",
                data: "Dados",
                screens: "Telas",
                anyone_every: "Qualquer pessoa: toda tela.",
                anyone_without_role: "Qualquer pessoa: toda tela sem papel.",
                anyone_lower: "qualquer pessoa",
                signs_in: "que entra com login",
                no_login: "sem login",
                first_screen: ", a primeira tela",
                for_: "para",
                and: "e",
            },
        }
    }

    fn english(&self) -> bool {
        self.language == Language::English
    }

    /// Joins words as a sentence does: `a, b and c`.
    fn list(&self, words: &[String]) -> String {
        match words {
            [] => String::new(),
            [one] => one.clone(),
            [rest @ .., last] => format!("{} {} {last}", rest.join(", "), self.and),
        }
    }

    fn uses(&self, uses: &[&str], needs: &[&str]) -> String {
        let packs: Vec<String> = uses.iter().map(|pack| pack.replacen('@', " ", 1)).collect();
        let needs: Vec<String> = needs.iter().map(|&need| need.to_owned()).collect();
        let packs_part = match (self.english(), packs.len()) {
            (true, 0) => "It uses only the core pack".to_owned(),
            (true, 1) => format!("It uses the pack {}", packs[0]),
            (true, _) => format!("It uses the packs {}", self.list(&packs)),
            (false, 0) => "Usa só o pacote core".to_owned(),
            (false, 1) => format!("Usa o pacote {}", packs[0]),
            (false, _) => format!("Usa os pacotes {}", self.list(&packs)),
        };
        if needs.is_empty() {
            return format!("{packs_part}.");
        }
        let needs_part = match (self.english(), needs.len()) {
            (true, 1) => format!("needs the {} block", needs[0]),
            (true, _) => format!("needs the {} blocks", self.list(&needs)),
            (false, 1) => format!("precisa do bloco {}", needs[0]),
            (false, _) => format!("precisa dos blocos {}", self.list(&needs)),
        };
        format!("{packs_part}, {} {needs_part}.", self.and)
    }

    fn kind_noun(&self, kind: &str) -> String {
        let known = match (kind, self.english()) {
            ("food:MenuItem", true) => "menu items",
            ("food:MenuItem", false) => "itens do cardápio",
            ("food:Table", true) => "tables",
            ("food:Table", false) => "mesas",
            ("food:Order", true) => "orders",
            ("food:Order", false) => "pedidos",
            _ => "",
        };
        if !known.is_empty() {
            return known.to_owned();
        }
        if self.english() {
            format!("records of {kind}")
        } else {
            format!("registros de {kind}")
        }
    }

    fn who(&self, roles: &[String]) -> String {
        let names: Vec<String> = roles
            .iter()
            .map(|role| {
                if role == "anyone" {
                    self.anyone_lower.to_owned()
                } else {
                    role.clone()
                }
            })
            .collect();
        self.list(&names)
    }

    fn access(&self, access: Option<&Value>) -> String {
        let roles = |verb: &str| -> Vec<String> {
            access
                .and_then(|access| access.get(verb))
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        };
        let (read, write) = (roles("read"), roles("write"));
        if read.is_empty() && write.is_empty() {
            return if self.english() {
                "Only the runtime reads and writes them.".to_owned()
            } else {
                "Só o runtime lê e escreve.".to_owned()
            };
        }
        let mut sentences = Vec::new();
        for (who, verb) in [(read, "read"), (write, "write")] {
            if who.is_empty() {
                continue;
            }
            let many = who.len() > 1;
            let verb = match (self.english(), verb, many) {
                (true, "read", false) => "reads them",
                (true, "read", true) => "read them",
                (true, _, false) => "writes them",
                (true, _, true) => "write them",
                (false, "read", false) => "lê",
                (false, "read", true) => "leem",
                (false, _, false) => "escreve",
                (false, _, true) => "escrevem",
            };
            sentences.push(format!("{} {verb}", self.who(&who)));
        }
        let mut text = sentences.join("; ");
        capitalize(&mut text);
        text.push('.');
        text
    }

    fn start_with(&self, count: usize) -> String {
        match (self.english(), count) {
            (true, 0) => "None to start with.".to_owned(),
            (true, n) => format!("{n} to start with."),
            (false, 0) => "Começa sem nenhum.".to_owned(),
            (false, n) => format!("Começa com {n}."),
        }
    }

    fn title_of<'a>(file: &'a File, id: &'a str) -> &'a str {
        file.part(id)
            .and_then(|part| part.text("title"))
            .unwrap_or(id)
    }

    fn action(&self, file: &File, action: Option<&Value>) -> String {
        let Some(action) = action else {
            return String::new();
        };
        let english = self.english();
        if let Some(target) = action.get("go").and_then(Value::as_str) {
            let title = Self::title_of(file, target);
            return if english {
                format!("opens {title}")
            } else {
                format!("abre {title}")
            };
        }
        if action.get("back").is_some() {
            return if english {
                "goes back".to_owned()
            } else {
                "volta".to_owned()
            };
        }
        if let Some(call) = action.get("call").and_then(Value::as_str) {
            return if english {
                format!("calls {call}")
            } else {
                format!("chama {call}")
            };
        }
        String::new()
    }

    fn part(&self, file: &File, part: Part<'_>) -> String {
        let english = self.english();
        let text = |field: &str| part.text(field).unwrap_or_default();
        match part.kind() {
            "app:Text" => {
                if english {
                    format!("the text \"{}\"", text("text"))
                } else {
                    format!("o texto \"{}\"", text("text"))
                }
            }
            "app:Button" => {
                let does = self.action(file, part.get("on"));
                if english {
                    format!("a button \"{}\" that {does}", text("label"))
                } else {
                    format!("um botão \"{}\" que {does}", text("label"))
                }
            }
            "app:List" => {
                let fields: Vec<String> = part
                    .texts("show")
                    .iter()
                    .map(|&field| field.to_owned())
                    .collect();
                if english {
                    format!(
                        "a list of {} showing {}",
                        text("source"),
                        self.list(&fields)
                    )
                } else {
                    format!(
                        "uma lista de {} mostrando {}",
                        text("source"),
                        self.list(&fields)
                    )
                }
            }
            "food:Menu" => {
                let entity = text("items");
                let sections = sections(file.records(entity));
                let count = sections.len();
                if english {
                    let noun = if count == 1 { "section" } else { "sections" };
                    format!(
                        "the menu of {entity}, in {count} {noun}: {}",
                        sections.join(", ")
                    )
                } else {
                    let noun = if count == 1 { "seção" } else { "seções" };
                    format!(
                        "o cardápio de {entity}, em {count} {noun}: {}",
                        sections.join(", ")
                    )
                }
            }
            "food:Cart" => {
                let call = part
                    .get("pay")
                    .and_then(|pay| pay.get("call"))
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if english {
                    format!(
                        "the cart of {} for each {}, paid by calling {call}",
                        text("orders"),
                        text("tables")
                    )
                } else {
                    format!(
                        "o carrinho de {} para cada {}, pago chamando {call}",
                        text("orders"),
                        text("tables")
                    )
                }
            }
            "food:Kitchen" => {
                if english {
                    format!("the kitchen queue of {}", text("orders"))
                } else {
                    format!("a fila da cozinha de {}", text("orders"))
                }
            }
            kind => {
                if english {
                    format!("{} of kind {kind}", part.id())
                } else {
                    format!("{} do tipo {kind}", part.id())
                }
            }
        }
    }
}

/// The sections of a menu, in the order their first item appears.
pub(crate) fn sections(items: &[Value]) -> Vec<String> {
    let mut sections: Vec<String> = Vec::new();
    for item in items {
        if let Some(section) = item.get("section").and_then(Value::as_str) {
            if !sections.iter().any(|known| known == section) {
                sections.push(section.to_owned());
            }
        }
    }
    sections
}

fn capitalize(text: &mut String) {
    if let Some(first) = text.chars().next() {
        let upper: String = first.to_uppercase().collect();
        text.replace_range(..first.len_utf8(), &upper);
    }
}
