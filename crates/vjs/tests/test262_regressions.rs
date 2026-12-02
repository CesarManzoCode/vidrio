//! Reduced regressions of test262 scenarios that failed after K3:
//! `Temporal.PlainYearMonth` arithmetic, which only moves years and
//! months from the first day of the month, and lone surrogates in the
//! source text of `eval`, which reach string and RegExp values intact.

use vjs::agent::Agent;
use vjs::ops;
use vjs::value::{PropertyKey, Value};
use vjs::{Throw, evaluate_script};

const PRELUDE: &str = r#"
function fail(msg) { throw new Error(msg); }
function same(actual, expected, what) {
  if (!Object.is(actual, expected)) fail(what + ": expected " + expected + ", got " + actual);
}
function throws(C, f, what) {
  try { f(); } catch (e) {
    if (!(e instanceof C)) fail(what + ": wrong error " + e);
    return;
  }
  fail(what + ": did not throw");
}
"#;

fn show(agent: &mut Agent, v: Value) -> String {
    match ops::to_string(agent, v) {
        Ok(s) => agent.heap.string_to_rust(s),
        Err(_) => "<unprintable>".to_string(),
    }
}

fn show_throw(agent: &mut Agent, Throw(v): Throw) -> String {
    if let Value::Object(o) = v {
        let name: PropertyKey = agent.heap.key_from_str("name");
        let message: PropertyKey = agent.heap.key_from_str("message");
        if let (Ok(n), Ok(m)) = (ops::get(agent, o, name), ops::get(agent, o, message)) {
            return format!("throw {}: {}", show(agent, n), show(agent, m));
        }
    }
    format!("throw {}", show(agent, v))
}

/// Runs `src` (which must evaluate to "ok") in a fresh realm.
fn ok(src: &str) {
    let mut agent = Agent::new();
    agent.initialize_host_defined_realm();
    let source = format!("{PRELUDE}\n{src}");
    let result = match evaluate_script(&mut agent, &source) {
        Ok(v) => show(&mut agent, v),
        Err(e) => show_throw(&mut agent, e),
    };
    assert_eq!(result, "ok", "script:\n{src}");
}

#[test]
fn plain_year_month_rejects_units_below_months() {
    ok(r#"
        const ym = new Temporal.PlainYearMonth(1999, 12);
        for (const d of [{ weeks: 1 }, { days: 31 }, { hours: 720 }, { nanoseconds: 1 }]) {
            throws(RangeError, () => ym.add(d), "add " + JSON.stringify(d));
            throws(RangeError, () => ym.subtract(d, { overflow: "reject" }), "subtract " + JSON.stringify(d));
        }
        // The options are read before the check.
        let reads = 0;
        const options = { get overflow() { reads++; return "constrain"; } };
        throws(RangeError, () => ym.add({ days: 1 }, options), "days with options");
        same(reads, 1, "overflow read");
        "ok"
    "#);
}

#[test]
fn plain_year_month_moves_from_the_first_day() {
    ok(r#"
        // From the last day of March, one month back would be February 31.
        const march = new Temporal.PlainYearMonth(2023, 3);
        same(march.subtract({ months: 1 }, { overflow: "reject" }).toString(), "2023-02", "reject");
        same(march.add({ months: -1 }, { overflow: "reject" }).toString(), "2023-02", "negative add");
        const last = new Temporal.PlainYearMonth(275760, 9);
        same(last.add({ months: -1 }).toString(), "+275760-08", "before the last month");
        same(last.subtract({ years: 1 }).toString(), "+275759-09", "a year before the last month");
        // The first day of the first month is outside the limits.
        throws(RangeError, () => new Temporal.PlainYearMonth(-271821, 4).add({ months: 1 }),
               "first month");
        "ok"
    "#);
}

#[test]
fn eval_keeps_lone_surrogates() {
    ok(r#"
        for (const cu of [0xd800, 0xdbff, 0xdc00, 0xdfff]) {
            const c = String.fromCharCode(cu);
            same(eval("/" + c + "/").source, c, "literal " + cu.toString(16));
            same(eval("/\\" + c + "/").source, "\\" + c, "escape " + cu.toString(16));
            same(eval("/a\\" + c + "/").exec("a" + c)[0], "a" + c, "match " + cu.toString(16));
            same(eval("'" + c + "'"), c, "string " + cu.toString(16));
            same(eval("`" + c + "`"), c, "template " + cu.toString(16));
            same((0, eval)("'x" + c + "'").length, 2, "indirect " + cu.toString(16));
        }
        // A surrogate pair stays one code point.
        same(eval("'😀'"), "😀", "pair");
        // Without a lone surrogate a stand-in code point stays itself.
        same(eval("'􏠀'").length, 2, "stand-in code point");
        "ok"
    "#);
}
