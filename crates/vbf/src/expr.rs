//! Expressions: the `core:Expression` values of a file, written in CEL and evaluated without a clock or a network.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use cel::common::types::{self, CelDouble, CelInt, CelString, CelUInt};
use cel::common::value::CowVal;
use cel::objects::{Key, Map as CelMap};
use cel::{Context, Env, ExecutionError, Program, RuntimeOptions, extensions};
use serde_json::{Map, Value};

use crate::locale::Locale;

/// The most iterations of comprehensions (`all`, `exists`, `map`, `filter`) one evaluation may perform: a count, not
/// a time, so the same file and the same data always give the same value. The verifier uses the same budget.
const MAX_ITERATIONS: u64 = 1_000_000;

/// A standard CEL extension, added to an environment.
type Library = fn(&mut Env) -> Result<(), cel::DeclarationError>;

/// The environment of a place: the standard functions, the extensions, `sum`, and `money` written as the place
/// writes money. One is made for each place the first time it is needed; `None` is no place.
fn env(place: Option<&Locale>) -> Arc<Env> {
    static ENVS: LazyLock<Mutex<HashMap<Option<Locale>, Arc<Env>>>> = LazyLock::new(Mutex::default);
    let mut envs = ENVS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Arc::clone(
        envs.entry(place.cloned())
            .or_insert_with(|| Arc::new(new_env(place.cloned()))),
    )
}

fn new_env(place: Option<Locale>) -> Env {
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
    env.add_overload_with("sum", "sum_list", vec![types::LIST_TYPE], sum)
        .expect("sum registers");
    env.add_overload_with(
        "money",
        "money_int",
        vec![types::INT_TYPE],
        move |args: Vec<CowVal<'_, '_>>| money(place.as_ref(), &args),
    )
    .expect("money registers");
    env.set_options(RuntimeOptions::default().with_max_iterations(MAX_ITERATIONS));
    env
}

/// `money(cents)`: whole cents written as the place writes money, such as `R$ 1.234,56`; with no place, `1234.56`.
fn money<'b, 'v>(
    place: Option<&Locale>,
    args: &[CowVal<'b, 'v>],
) -> Result<CowVal<'b, 'v>, ExecutionError> {
    let fail = |why: &str| ExecutionError::function_error("money", why);
    let value = args.first().ok_or_else(|| fail("takes whole cents"))?;
    let cents = if let Some(int) = value.downcast_ref::<CelInt>() {
        *int.inner()
    } else if let Some(uint) = value.downcast_ref::<CelUInt>() {
        i64::try_from(*uint.inner()).map_err(|_| fail("the amount is too large"))?
    } else {
        return Err(fail("takes whole cents"));
    };
    let text = if let Some(place) = place {
        place.money(cents)
    } else {
        let sign = if cents < 0 { "-" } else { "" };
        let cents = cents.unsigned_abs();
        format!("{sign}{}.{:02}", cents / 100, cents % 100)
    };
    Ok(CowVal::owned(CelString::from(text)))
}

/// `sum(list)`: the numbers of a list added up, an `int` while every one is whole, else a `double`; `0` for none.
/// Standard CEL has no fold, and a cart's total is a sum.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature CEL calls an overload with"
)]
fn sum<'b, 'v>(args: Vec<CowVal<'b, 'v>>) -> Result<CowVal<'b, 'v>, ExecutionError> {
    let fail = |why: &str| ExecutionError::function_error("sum", why);
    let list = args.first().ok_or_else(|| fail("takes a list"))?;
    let items = list.as_iterable().ok_or_else(|| fail("takes a list"))?;
    let mut whole: i64 = 0;
    let mut fraction: Option<f64> = None;
    let mut iter = items.iter();
    while let Some(item) = iter.next() {
        if let Some(int) = item.downcast_ref::<CelInt>() {
            whole = whole
                .checked_add(*int.inner())
                .ok_or_else(|| fail("the sum is too large"))?;
        } else if let Some(uint) = item.downcast_ref::<CelUInt>() {
            let int = i64::try_from(*uint.inner()).map_err(|_| fail("the sum is too large"))?;
            whole = whole
                .checked_add(int)
                .ok_or_else(|| fail("the sum is too large"))?;
        } else if let Some(double) = item.downcast_ref::<CelDouble>() {
            fraction = Some(fraction.unwrap_or(0.0) + *double.inner());
        } else {
            return Err(fail("adds only numbers"));
        }
    }
    Ok(match fraction {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a sum with a fraction is a double, as in CEL"
        )]
        Some(fraction) => CowVal::owned(CelDouble::from(fraction + whole as f64)),
        None => CowVal::owned(CelInt::from(whole)),
    })
}

/// The names an expression reads: `records` and `user` everywhere, and the names a part gives, such as `state`.
#[derive(Debug, Clone, Default)]
pub(crate) struct Scope {
    names: Vec<(&'static str, Value)>,
    /// Where the file is used, which `money` writes in.
    place: Option<Locale>,
}

impl Scope {
    /// A scope with the records the person may read, by entity, and the person, `null` when nobody signed in.
    pub fn new(records: &Map<String, Value>, user: Option<&Value>) -> Self {
        Self {
            names: vec![
                ("records", Value::Object(records.clone())),
                ("user", user.cloned().unwrap_or(Value::Null)),
            ],
            place: None,
        }
    }

    /// The scope in a place, so that `money` writes as the place writes money.
    #[must_use]
    pub fn place(mut self, place: Locale) -> Self {
        self.place = Some(place);
        self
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
        let mut context = Context::with_env(env(self.place.as_ref()));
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
    let program = Arc::new(
        env(None)
            .compile(source)
            .map_err(|error| error.to_string())?,
    );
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
    use crate::locale::Language;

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
    fn sum_adds_the_numbers_of_a_list() {
        let lines =
            json!({ "Line": [{ "price": 2890, "quantity": 2 }, { "price": 1500, "quantity": 1 }] });
        let scope = Scope::new(lines.as_object().unwrap(), None);
        assert_eq!(
            scope.value(&json!({ "expr": "sum(records.Line.map(l, l.price * l.quantity))" })),
            Ok(json!(7280))
        );
        assert_eq!(scope.value(&json!({ "expr": "sum([])" })), Ok(json!(0)));
        assert_eq!(
            scope.value(&json!({ "expr": "sum([1.5, 2])" })),
            Ok(json!(3.5))
        );
        assert!(scope.value(&json!({ "expr": "sum(['a'])" })).is_err());
        assert!(
            scope
                .value(&json!({ "expr": "sum([9223372036854775807, 1])" }))
                .is_err()
        );
    }

    #[test]
    fn money_writes_cents_as_the_place_writes_money() {
        let brazil = scope().place(Locale::new(Language::Portuguese, "BRL"));
        assert_eq!(
            brazil.value(&json!({ "expr": "money(123456)" })),
            Ok(json!("R$ 1.234,56"))
        );
        assert_eq!(
            brazil.value(&json!({ "expr": "'Total: ' + money(sum([2890, 1500]))" })),
            Ok(json!("Total: R$ 43,90"))
        );
        let states = scope().place(Locale::new(Language::English, "USD"));
        assert_eq!(
            states.value(&json!({ "expr": "money(-5)" })),
            Ok(json!("-$0.05"))
        );
        assert!(brazil.value(&json!({ "expr": "money(1.5)" })).is_err());
        // With no place, the amount is written with two decimals and no symbol.
        assert_eq!(
            scope().value(&json!({ "expr": "money(2890)" })),
            Ok(json!("28.90"))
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
