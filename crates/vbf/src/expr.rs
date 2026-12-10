//! Expressions: the `core:Expression` values of a file, written in CEL and evaluated without a clock or a network.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use cel::objects::{Key, Map as CelMap};
use cel::{Context, Env, Program, RuntimeOptions, extensions};
use serde_json::{Map, Value};

/// The most iterations of comprehensions (`all`, `exists`, `map`, `filter`) one evaluation may perform: a count, not
/// a time, so the same file and the same data always give the same value. The verifier uses the same budget.
const MAX_ITERATIONS: u64 = 1_000_000;

/// A standard CEL extension, added to an environment.
type Library = fn(&mut Env) -> Result<(), cel::DeclarationError>;

static ENV: LazyLock<Arc<Env>> = LazyLock::new(|| {
    let mut env = Env::stdlib();
    let libraries: [Library; 5] = [
        extensions::strings,
        extensions::lists,
        extensions::sets,
        extensions::bindings,
        extensions::two_var_comprehensions,
    ];
    for add in libraries {
        add(&mut env).expect("a standard CEL extension registers");
    }
    env.set_options(RuntimeOptions::default().with_max_iterations(MAX_ITERATIONS));
    Arc::new(env)
});

/// The names an expression reads: `records` and `user` everywhere, and the names a part gives, such as `state`.
#[derive(Debug, Clone, Default)]
pub(crate) struct Scope {
    names: Vec<(&'static str, Value)>,
}

impl Scope {
    /// A scope with the records the person may read, by entity, and the person, `null` when nobody signed in.
    pub fn new(records: &Map<String, Value>, user: Option<&Value>) -> Self {
        Self {
            names: vec![
                ("records", Value::Object(records.clone())),
                ("user", user.cloned().unwrap_or(Value::Null)),
            ],
        }
    }

    /// The scope with one more name, such as `state` or `item`.
    #[must_use]
    pub fn with(mut self, name: &'static str, value: Value) -> Self {
        self.names.retain(|(known, _)| *known != name);
        self.names.push((name, value));
        self
    }

    /// The value of a field that is a `core:Expression` or a plain JSON value, which stands for itself.
    pub fn value(&self, value: &Value) -> Result<Value, String> {
        match expression(value) {
            Some(source) => self.eval(source),
            None => Ok(value.clone()),
        }
    }

    /// Whether a field that is an expression or a plain boolean holds; a field that is missing holds.
    pub fn holds(&self, value: Option<&Value>) -> Result<bool, String> {
        let Some(value) = value else { return Ok(true) };
        match self.value(value)? {
            Value::Bool(flag) => Ok(flag),
            other => Err(format!("{other} is not true or false")),
        }
    }

    /// Evaluates CEL source in this scope.
    fn eval(&self, source: &str) -> Result<Value, String> {
        let program = compiled(source)?;
        let mut context = Context::with_env(Arc::clone(&ENV));
        for (name, value) in &self.names {
            context.add_variable_from_value(*name, to_cel(value));
        }
        let value = program
            .execute(&context)
            .map_err(|error| error.to_string())?;
        value.json().map_err(|error| error.to_string())
    }
}

/// The programs compiled so far, by source: a screen evaluates the same expressions each time it changes.
static PROGRAMS: LazyLock<Mutex<HashMap<String, Arc<Program>>>> = LazyLock::new(Mutex::default);

/// The program of some CEL source, compiled once.
fn compiled(source: &str) -> Result<Arc<Program>, String> {
    let mut programs = PROGRAMS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(program) = programs.get(source) {
        return Ok(Arc::clone(program));
    }
    let program = Arc::new(ENV.compile(source).map_err(|error| error.to_string())?);
    programs.insert(source.to_owned(), Arc::clone(&program));
    Ok(program)
}

/// The CEL source of a `core:Expression`, or nothing when the value is plain JSON.
fn expression(value: &Value) -> Option<&str> {
    let fields = value.as_object()?;
    if fields.len() == 1 {
        fields.get("expr")?.as_str()
    } else {
        None
    }
}

/// Converts a JSON value to a CEL value. A whole number is an `int`, unless it only fits a `uint`; any other number
/// is a `double`.
fn to_cel(value: &Value) -> cel::Value {
    match value {
        Value::Null => cel::Value::Null,
        Value::Bool(flag) => cel::Value::Bool(*flag),
        Value::Number(number) => {
            if let Some(whole) = number.as_i64() {
                cel::Value::Int(whole)
            } else if let Some(whole) = number.as_u64() {
                cel::Value::UInt(whole)
            } else {
                cel::Value::Float(number.as_f64().unwrap_or(f64::NAN))
            }
        }
        Value::String(text) => cel::Value::String(Arc::new(text.clone())),
        Value::Array(items) => cel::Value::List(Arc::new(items.iter().map(to_cel).collect())),
        Value::Object(fields) => {
            let map: HashMap<Key, cel::Value> = fields
                .iter()
                .map(|(name, item)| (Key::String(Arc::new(name.clone())), to_cel(item)))
                .collect();
            cel::Value::Map(CelMap { map: Arc::new(map) })
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn scope() -> Scope {
        let records = json!({ "Post": [{ "id": "p1", "status": "idea" }, { "id": "p2", "status": "published" }] });
        Scope::new(records.as_object().unwrap(), None)
    }

    #[test]
    fn an_expression_reads_the_records_and_the_names_given() {
        let scope = scope().with("state", json!({ "title": "Hi" }));
        assert_eq!(
            scope.value(&json!({ "expr": "size(records.Post.filter(p, p.status == 'idea'))" })),
            Ok(json!(1))
        );
        assert_eq!(
            scope.value(&json!({ "expr": "state.title + '!'" })),
            Ok(json!("Hi!"))
        );
        assert_eq!(
            scope.value(&json!({ "expr": "user == null" })),
            Ok(json!(true))
        );
    }

    #[test]
    fn plain_json_stands_for_itself() {
        assert_eq!(scope().value(&json!("idea")), Ok(json!("idea")));
        assert_eq!(
            scope().value(&json!({ "expr": "1", "other": 2 })),
            Ok(json!({ "expr": "1", "other": 2 }))
        );
    }

    #[test]
    fn a_condition_must_be_true_or_false() {
        assert_eq!(scope().holds(None), Ok(true));
        assert_eq!(scope().holds(Some(&json!({ "expr": "1 > 2" }))), Ok(false));
        assert!(scope().holds(Some(&json!({ "expr": "'yes'" }))).is_err());
    }

    #[test]
    fn there_is_no_clock_and_no_endless_work() {
        assert!(scope().value(&json!({ "expr": "now()" })).is_err());
        let ten = "[0, 1, 2, 3, 4, 5, 6, 7, 8, 9]";
        let source = format!(
            "{ten}.all(a, {ten}.all(b, {ten}.all(c, {ten}.all(d, {ten}.all(e, {ten}.all(f, {ten}.all(g, true)))))))"
        );
        assert!(scope().value(&json!({ "expr": source })).is_err());
    }
}
