//! Web IDL bindings between the DOM and vjs: the property layout of
//! generated interface objects and prototypes, integer conversions with
//! and without `[EnforceRange]`/`[Clamp]`, overload resolution, and one
//! wrapper per node across a garbage collection with its expandos.

use std::cell::RefCell;
use std::rc::Rc;

use vidrio::bindings::convert::to_idl;
use vidrio::bindings::generated::{Op, ids};
use vidrio::bindings::meta::{Argument, DefaultValue, Operation, Overload, Ty};
use vidrio::bindings::overload::resolve;
use vidrio::bindings::{IdlValue, WindowOptions, create_window_realm};
use vidrio::dom::DocRef;
use vidrio::html::parse_document;
use vjs::gc::Realm;
use vjs::{Agent, Value};

/// An agent with a window realm over `html`.
fn window(html: &str) -> (Agent, Realm) {
    let mut agent = Agent::new();
    let doc: DocRef = Rc::new(RefCell::new(parse_document(html, true)));
    let realm = create_window_realm(&mut agent, doc, WindowOptions::default());
    (agent, realm)
}

/// Runs `source` and returns its completion value as a string (or the
/// thrown value, prefixed with `threw: `).
fn run(agent: &mut Agent, realm: Realm, source: &str) -> String {
    match vjs::evaluate_script_in(agent, realm, source) {
        Ok(v) => to_string(agent, v),
        Err(e) => format!("threw: {}", to_string(agent, e.0)),
    }
}

fn to_string(agent: &mut Agent, v: Value) -> String {
    match vjs::ops::to_string(agent, v) {
        Ok(s) => agent.heap.string_to_rust(s),
        Err(_) => "<unprintable>".to_string(),
    }
}

const PAGE: &str = "<!doctype html><html><head><title> a \n title </title></head><body><p id=x>text</p></body></html>";

#[test]
fn generated_property_descriptors() {
    let (mut agent, realm) = window(PAGE);
    let r = run(
        &mut agent,
        realm,
        r#"(function () {
  var d = Object.getOwnPropertyDescriptor(Node.prototype, "firstChild");
  if (!d || typeof d.get !== "function" || d.set !== undefined || !d.enumerable || !d.configurable) return "firstChild accessor";
  if (d.get.name !== "get firstChild" || d.get.length !== 0) return "getter name";
  if (Object.getOwnPropertyDescriptor(document.body, "firstChild") !== undefined) return "attribute on the instance";
  var v = Object.getOwnPropertyDescriptor(Node.prototype, "nodeValue");
  if (typeof v.set !== "function" || v.set.name !== "set nodeValue" || v.set.length !== 1) return "nodeValue setter";
  var m = Object.getOwnPropertyDescriptor(Node.prototype, "appendChild");
  if (!m.writable || !m.enumerable || !m.configurable || m.value.length !== 1 || m.value.name !== "appendChild") return "appendChild";
  var o = Object.getOwnPropertyDescriptor(Document.prototype, "createElement");
  if (o.value.length !== 1) return "createElement length";
  var c = Object.getOwnPropertyDescriptor(Node, "ELEMENT_NODE");
  if (c.value !== 1 || c.writable || !c.enumerable || c.configurable) return "constant on the interface object";
  if (Node.prototype.DOCUMENT_NODE !== 9) return "constant on the prototype";
  if (Event.length !== 1 || EventTarget.length !== 0 || MutationObserver.length !== 1) return "constructor lengths";
  if (Node.length !== 0 || Text.length !== 0 || DOMException.length !== 0) return "lengths without required arguments";
  var l = Object.getOwnPropertyDescriptor(Event, "length");
  if (l.writable || l.enumerable || !l.configurable) return "length descriptor";
  var n = Object.getOwnPropertyDescriptor(Event, "name");
  if (n.value !== "Event" || n.writable || n.enumerable || !n.configurable) return "name descriptor";
  var p = Object.getOwnPropertyDescriptor(Node, "prototype");
  if (p.writable || p.enumerable || p.configurable) return "prototype descriptor";
  var k = Object.getOwnPropertyDescriptor(Node.prototype, "constructor");
  if (k.value !== Node || !k.writable || k.enumerable || !k.configurable) return "constructor descriptor";
  if (Object.getPrototypeOf(Element) !== Node || Object.getPrototypeOf(Element.prototype) !== Node.prototype) return "inheritance";
  if (Object.getPrototypeOf(EventTarget) !== Function.prototype) return "root interface object";
  if (Object.getPrototypeOf(DOMException.prototype) !== Error.prototype) return "DOMException prototype";
  if (Object.prototype.toString.call(Node.prototype) !== "[object Node]") return "toStringTag";
  if (Element.prototype[Symbol.unscopables].append !== true) return "unscopables";
  var w = Object.getOwnPropertyDescriptor(window, "Node");
  if (!w.writable || w.enumerable || !w.configurable) return "global binding";
  try { Node(); return "call without new"; } catch (e) { if (!(e instanceof TypeError)) return "call error"; }
  try { new Node(); return "illegal constructor"; } catch (e) { if (!(e instanceof TypeError)) return "illegal constructor error"; }
  try { d.get.call({}); return "brand check"; } catch (e) { if (!(e instanceof TypeError)) return "brand check error"; }
  var e = new Event("x");
  var t = Object.getOwnPropertyDescriptor(e, "isTrusted");
  if (!t || t.configurable || typeof t.get !== "function") return "LegacyUnforgeable isTrusted";
  if (Object.getOwnPropertyDescriptor(Event.prototype, "isTrusted") !== undefined) return "isTrusted on the prototype";
  var x = new DOMException("m", "NotFoundError");
  if (x.code !== 8 || x.name !== "NotFoundError" || x.message !== "m" || DOMException.NOT_FOUND_ERR !== 8) return "DOMException";
  if (new DOMException("m", "EncodingError").code !== 0) return "DOMException without legacy code";
  return "ok";
})()"#,
    );
    assert_eq!(r, "ok");
}

#[test]
fn integer_conversions() {
    let (mut agent, _realm) = window(PAGE);
    let mut conv = |v: f64, ty: Ty| to_idl(&mut agent, Value::Number(v), ty).ok();
    // Without annotations: modulo 2^bits.
    assert_eq!(conv(300.0, Ty::Octet), Some(IdlValue::Int(44)));
    assert_eq!(conv(-1.0, Ty::Octet), Some(IdlValue::Int(255)));
    assert_eq!(conv(128.0, Ty::Byte), Some(IdlValue::Int(-128)));
    assert_eq!(
        conv(2147483648.0, Ty::Long),
        Some(IdlValue::Int(-2147483648))
    );
    assert_eq!(
        conv(-1.0, Ty::UnsignedLong),
        Some(IdlValue::Int(4294967295))
    );
    assert_eq!(conv(4294967298.5, Ty::UnsignedLong), Some(IdlValue::Int(2)));
    assert_eq!(conv(-3.7, Ty::Short), Some(IdlValue::Int(-3)));
    assert_eq!(conv(f64::NAN, Ty::Long), Some(IdlValue::Int(0)));
    assert_eq!(conv(f64::INFINITY, Ty::Long), Some(IdlValue::Int(0)));
    assert_eq!(
        conv(-1.0, Ty::UnsignedLongLong),
        Some(IdlValue::UInt(u64::MAX))
    );
    // [Clamp]: to the range, ties to even.
    assert_eq!(conv(300.0, Ty::Clamp(&Ty::Octet)), Some(IdlValue::Int(255)));
    assert_eq!(conv(-5.0, Ty::Clamp(&Ty::Octet)), Some(IdlValue::Int(0)));
    assert_eq!(conv(2.5, Ty::Clamp(&Ty::Octet)), Some(IdlValue::Int(2)));
    assert_eq!(conv(3.5, Ty::Clamp(&Ty::Octet)), Some(IdlValue::Int(4)));
    assert_eq!(conv(f64::NAN, Ty::Clamp(&Ty::Long)), Some(IdlValue::Int(0)));
    // [EnforceRange]: truncate, then throw outside the range or for
    // non-finite values.
    assert_eq!(
        conv(254.9, Ty::EnforceRange(&Ty::Octet)),
        Some(IdlValue::Int(254))
    );
    assert_eq!(
        conv(-0.9, Ty::EnforceRange(&Ty::Octet)),
        Some(IdlValue::Int(0))
    );
    assert_eq!(conv(256.0, Ty::EnforceRange(&Ty::Octet)), None);
    assert_eq!(conv(-1.0, Ty::EnforceRange(&Ty::UnsignedLong)), None);
    assert_eq!(conv(f64::NAN, Ty::EnforceRange(&Ty::Long)), None);
    assert_eq!(conv(f64::INFINITY, Ty::EnforceRange(&Ty::Long)), None);
    assert_eq!(
        conv(9007199254740992.0, Ty::EnforceRange(&Ty::LongLong)),
        None
    );
    assert_eq!(
        conv(9007199254740991.0, Ty::EnforceRange(&Ty::UnsignedLongLong)),
        Some(IdlValue::UInt(9007199254740991))
    );
}

#[test]
fn integer_conversions_through_members() {
    let (mut agent, realm) = window(PAGE);
    // `substringData(unsigned long offset, unsigned long count)`: 2^32 + 2
    // wraps to 2.
    let r = run(
        &mut agent,
        realm,
        r#"new Text("abcdef").substringData(4294967298, 2)"#,
    );
    assert_eq!(r, "cd");
    // `AbortSignal.timeout([EnforceRange] unsigned long long)`.
    let r = run(
        &mut agent,
        realm,
        r#"(function () {
  var errors = 0;
  for (var v of [-1, NaN, Infinity, 2 ** 53]) {
    try { AbortSignal.timeout(v); } catch (e) { if (e instanceof TypeError) errors++; }
  }
  return errors + " " + (AbortSignal.timeout(5.9) instanceof AbortSignal);
})()"#,
    );
    assert_eq!(r, "4 true");
}

/// `f(long a)`, `f(DOMString a, optional long b = 7)` and
/// `f(Node n, long b)`.
static OVERLOADED: Operation = Operation {
    name: "f",
    overloads: &[
        Overload {
            op: Op::Node_appendChild,
            index: 0,
            args: &[Argument {
                name: "a",
                ty: Ty::Long,
                optional: false,
                variadic: false,
                default: None,
            }],
            ret: Ty::Undefined,
        },
        Overload {
            op: Op::Node_insertBefore,
            index: 1,
            args: &[
                Argument {
                    name: "a",
                    ty: Ty::DomString,
                    optional: false,
                    variadic: false,
                    default: None,
                },
                Argument {
                    name: "b",
                    ty: Ty::Long,
                    optional: true,
                    variadic: false,
                    default: Some(DefaultValue::Number(7.0)),
                },
            ],
            ret: Ty::Undefined,
        },
        Overload {
            op: Op::Node_replaceChild,
            index: 2,
            args: &[
                Argument {
                    name: "n",
                    ty: Ty::Interface(ids::Node),
                    optional: false,
                    variadic: false,
                    default: None,
                },
                Argument {
                    name: "b",
                    ty: Ty::Long,
                    optional: false,
                    variadic: false,
                    default: None,
                },
            ],
            ret: Ty::Undefined,
        },
    ],
    length: 1,
    is_static: false,
    unforgeable: false,
    unscopable: false,
    secure_context: false,
    new_object: false,
};

#[test]
fn overload_resolution() {
    let (mut agent, realm) = window(PAGE);
    let node = vjs::evaluate_script_in(&mut agent, realm, "document.body").expect("body");
    // Allocated after the script: running it is a safe point, where an
    // unrooted string would be collected.
    let s = Value::String(agent.heap.alloc_str("x"));

    let r = resolve(&mut agent, &OVERLOADED, &[Value::Number(3.0)]).expect("long");
    assert_eq!(r.overload.index, 0);
    assert_eq!(r.args, vec![IdlValue::Int(3)]);

    let r = resolve(&mut agent, &OVERLOADED, &[s]).expect("string");
    assert_eq!(r.overload.index, 1);
    assert_eq!(
        r.args,
        vec![IdlValue::String("x".to_string()), IdlValue::Int(7)]
    );

    // A boolean is neither a number nor a string: the string fallback
    // comes first.
    let r = resolve(&mut agent, &OVERLOADED, &[Value::Boolean(true)]).expect("boolean");
    assert_eq!(r.overload.index, 1);

    let r = resolve(&mut agent, &OVERLOADED, &[s, Value::Number(1.0)]).expect("two");
    assert_eq!(r.overload.index, 1);
    assert_eq!(r.args[1], IdlValue::Int(1));

    let r = resolve(&mut agent, &OVERLOADED, &[node, Value::Number(2.0)]).expect("node");
    assert_eq!(r.overload.index, 2);
    assert_eq!(r.overload.op, Op::Node_replaceChild);

    // Extra arguments are ignored; too few is a TypeError.
    let r = resolve(
        &mut agent,
        &OVERLOADED,
        &[s, Value::Number(1.0), Value::Null],
    )
    .expect("extra");
    assert_eq!(r.args.len(), 2);
    assert!(resolve(&mut agent, &OVERLOADED, &[]).is_err());
}

#[test]
fn wrappers_survive_collection_with_expandos() {
    let (mut agent, realm) = window(PAGE);
    let r = run(
        &mut agent,
        realm,
        r#"(function () {
  var p = document.getElementById("x");
  p.expando = 42;
  var s = document.createElement("span");
  s.marker = "m";
  document.body.appendChild(s);
  for (var i = 0; i < 1000; i++) ({ garbage: [i] });
  return (p === document.body.firstChild) + " " + (document.body === document.body);
})()"#,
    );
    assert_eq!(r, "true true");
    // No script holds the wrappers now: only the document's node→wrapper
    // table (a root while the document is active) keeps them.
    let report = agent.collect_garbage(&[]);
    assert!(report.is_some(), "the collector ran");
    let r = run(
        &mut agent,
        realm,
        r#"(function () {
  var p = document.getElementById("x");
  var s = document.body.lastChild;
  return [p.expando, s.marker, p === document.body.firstChild, s.localName,
          document.querySelector("span") === s].join(" ");
})()"#,
    );
    assert_eq!(r, "42 m true span true");
}

#[test]
fn dom_members_reach_the_native_implementation() {
    let (mut agent, realm) = window(PAGE);
    let r = run(
        &mut agent,
        realm,
        r#"(function () {
  var out = [];
  out.push(document.title);
  out.push(document.body.childNodes.length, document.body.childNodes[0].id);
  var d = document.createElement("div");
  d.className = "a b";
  out.push(d.classList.length, d.classList.contains("b"), String(d.classList));
  d.classList = "c";
  out.push(d.getAttribute("class"));
  var calls = 0;
  d.addEventListener("ping", function (e) { calls++; out.push(e.target === d, this === d); });
  d.dispatchEvent(new Event("ping"));
  out.push(calls);
  try { document.createElement("1"); } catch (e) { out.push(e.name, e.code, e instanceof DOMException); }
  var other = document.implementation.createHTMLDocument("t");
  var x = document.getElementById("x");
  x.expando = 1;
  var moved = other.body.appendChild(x);
  out.push(moved === x, x.expando, x.ownerDocument === other, document.getElementById("x"));
  var keys = [];
  for (var n of document.body.childNodes) keys.push(n.nodeName);
  out.push(keys.length);
  return out.join(",");
})()"#,
    );
    assert_eq!(
        r,
        "a title,1,x,2,true,a b,c,true,true,1,InvalidCharacterError,5,true,true,1,true,,0"
    );
}

#[test]
fn inline_style_reflects_the_style_attribute() {
    let (mut agent, realm) = window(PAGE);
    let r = run(
        &mut agent,
        realm,
        r#"(function () {
  var out = [];
  var d = document.createElement("div");
  var s = d.style;
  out.push(s === d.style, s instanceof CSSStyleProperties, s.length, s.cssText === "");
  s.setProperty("display", "none");
  out.push(d.getAttribute("style"), s.getPropertyValue("DISPLAY"));
  d.setAttribute("style", "color: red !important; bogus");
  out.push(s.length, s.item(0), s[0], s.getPropertyPriority("color"));
  d.style = "float: left";
  out.push(s.cssFloat, s.cssText);
  out.push(s.removeProperty("float"), d.getAttribute("style") === "", s.parentRule);
  return out.join(",");
})()"#,
    );
    assert_eq!(
        r,
        "true,true,0,true,display: none;,none,1,color,color,important,left,float: left;,left,true,"
    );
}

#[test]
fn dataset_maps_data_attributes() {
    let (mut agent, realm) = window(PAGE);
    let r = run(
        &mut agent,
        realm,
        r#"(function () {
  var out = [];
  var d = document.createElement("div");
  d.setAttribute("data-run-type", "url");
  out.push(d.dataset === d.dataset, d.dataset.runType, Object.keys(d.dataset).join("|"));
  d.dataset.fooBar = "x";
  out.push(d.getAttribute("data-foo-bar"));
  try { d.dataset["a-b"] = "y"; } catch (e) { out.push(e.name); }
  delete d.dataset.runType;
  out.push(d.hasAttribute("data-run-type"), "runType" in d.dataset);
  return out.join(",");
})()"#,
    );
    assert_eq!(r, "true,url,runType,x,SyntaxError,false,false");
}

#[test]
fn indexed_collections_are_iterable() {
    let (mut agent, realm) = window(PAGE);
    let r = run(
        &mut agent,
        realm,
        r#"(function () {
  var p = document.getElementById("x");
  p.setAttribute("class", "c");
  var out = [];
  out.push(HTMLCollection.prototype[Symbol.iterator] === Array.prototype.values);
  out.push(NamedNodeMap.prototype[Symbol.iterator] === Array.prototype.values);
  out.push(Object.getOwnPropertyDescriptor(HTMLCollection.prototype, Symbol.iterator).enumerable);
  for (var e of document.getElementsByTagName("p")) out.push(e.id);
  out.push([...p.attributes].map(a => a.name).join("|"));
  out.push(Symbol.iterator in Node.prototype);
  return out.join(",");
})()"#,
    );
    assert_eq!(r, "true,true,false,x,id|class,false");
}

#[test]
fn window_named_properties_expose_elements_by_id() {
    let (mut agent, realm) = window(
        "<!doctype html><body><div id=solo></div><img name=pair><p id=pair></p><span name=nope></span><div id=alert></div></body>",
    );
    let r = run(
        &mut agent,
        realm,
        r#"(function () {
  var named = Object.getPrototypeOf(Window.prototype);
  if (Object.prototype.toString.call(named) !== "[object WindowProperties]") return "toStringTag";
  if (Object.getPrototypeOf(named) !== EventTarget.prototype) return "chain";
  if (typeof solo === "undefined" || solo !== document.getElementById("solo")) return "id as global";
  if (window.solo !== solo) return "window.solo";
  if (!(pair instanceof HTMLCollection) || pair.length !== 2) return "two named objects";
  if (typeof nope !== "undefined") return "span name is not a named object";
  if (typeof alert !== "function") return "own property shadows the element";
  var d = Object.getOwnPropertyDescriptor(named, "solo");
  if (!d || d.enumerable || !d.writable || !d.configurable) return "descriptor";
  if (Object.keys(window).indexOf("solo") !== -1) return "enumerable";
  document.getElementById("solo").remove();
  if (typeof solo !== "undefined") return "live lookup";
  var el = document.createElement("i");
  el.id = "late";
  document.body.appendChild(el);
  if (window.late !== el) return "inserted element";
  window.late = 5;
  if (window.late !== 5 || !Object.prototype.hasOwnProperty.call(window, "late")) return "assignment creates an own property";
  return "ok";
})()"#,
    );
    assert_eq!(r, "ok");
}

#[test]
fn template_content_is_the_parsed_fragment() {
    let (mut agent, realm) =
        window("<!doctype html><body><template id=t><p class=target>v</p></template></body>");
    let r = run(
        &mut agent,
        realm,
        r#"(function () {
  var t = document.getElementById("t");
  var c = t.content;
  if (!(c instanceof DocumentFragment)) return "not a fragment";
  if (c !== t.content) return "not the same object";
  if (t.childNodes.length !== 0) return "children outside the contents";
  var copy = c.cloneNode(true);
  document.body.appendChild(copy);
  var p = document.querySelector("body > .target");
  if (!p || p.textContent !== "v") return "clone not inserted";
  return [c.childNodes.length, t.shadowRootMode === "", t.shadowRootSlotAssignment].join();
})()"#,
    );
    assert_eq!(r, "1,true,named");
}

#[test]
fn style_element_disabled_toggles_its_sheet() {
    let (mut agent, realm) = window(
        "<!doctype html><style id=s>span { display: block }</style><body><span id=x>a</span></body>",
    );
    let r = run(
        &mut agent,
        realm,
        r#"(function () {
  var s = document.getElementById("s");
  var x = document.getElementById("x");
  var out = [s.disabled, getComputedStyle(x).display];
  s.disabled = true;
  out.push(s.disabled, s.sheet.disabled, getComputedStyle(x).display);
  var detached = document.createElement("style");
  detached.disabled = true;
  out.push(detached.disabled);
  return out.join();
})()"#,
    );
    assert_eq!(r, "false,block,true,true,inline,false");
}

#[test]
fn range_boundaries_move_to_another_document() {
    let (mut agent, realm) = window(PAGE);
    let r = run(
        &mut agent,
        realm,
        r#"(function () {
  var other = document.implementation.createHTMLDocument("x");
  var p = other.createElement("p");
  p.textContent = "abc";
  other.body.appendChild(p);
  var range = document.createRange();
  range.selectNodeContents(document.body);
  range.setEnd(p.firstChild, 2);
  if (range.startContainer !== p.firstChild || range.startOffset !== 2) return "setEnd start";
  if (range.endContainer !== p.firstChild || range.endOffset !== 2) return "setEnd end";
  range.setStart(document.body, 1);
  if (range.startContainer !== document.body || range.endContainer !== document.body) return "back";
  try { range.setStart(p.firstChild, 9); return "no IndexSizeError"; }
  catch (e) { if (e.name !== "IndexSizeError") return "setStart threw " + e.name; }
  if (range.startContainer !== document.body) return "moved on error";
  try { range.setStartBefore(other.createElement("i")); return "no InvalidNodeTypeError"; }
  catch (e) { if (e.name !== "InvalidNodeTypeError") return "setStartBefore threw " + e.name; }
  range.selectNode(p);
  if (range.startContainer !== other.body || range.startOffset !== 0 || range.endOffset !== 1) return "selectNode";
  if (range.commonAncestorContainer !== other.body) return "common ancestor";
  var mine = document.createRange();
  try { range.compareBoundaryPoints(4, mine); return "no NotSupportedError"; }
  catch (e) { if (e.name !== "NotSupportedError") return "how threw " + e.name; }
  try { range.compareBoundaryPoints(0, mine); return "no WrongDocumentError"; }
  catch (e) { if (e.name !== "WrongDocumentError") return "documents threw " + e.name; }
  return "ok";
})()"#,
    );
    assert_eq!(r, "ok");
}

#[test]
fn selection_holds_a_live_range() {
    let (mut agent, realm) = window(PAGE);
    let r = run(
        &mut agent,
        realm,
        r#"(function () {
  var s = getSelection();
  if (s !== document.getSelection() || !(s instanceof Selection)) return "same object";
  if (document.implementation.createHTMLDocument("x").getSelection() !== null) return "no context";
  if (s.rangeCount !== 0 || s.type !== "None" || s.anchorNode !== null) return "empty";
  var t = document.createTextNode("hello");
  document.body.appendChild(t);
  var range = document.createRange();
  range.setStart(t, 1);
  range.setEnd(t, 4);
  s.addRange(range);
  if (s.rangeCount !== 1 || s.getRangeAt(0) !== range || s.type !== "Range") return "added";
  if (String(s) !== "ell" || s.direction !== "none") return "text " + s;
  s.addRange(document.createRange());
  if (s.getRangeAt(0) !== range) return "second range";
  t.deleteData(0, 2);
  if (s.anchorOffset !== 0 || s.focusOffset !== 2) return "mutation " + s.anchorOffset + s.focusOffset;
  s.setBaseAndExtent(t, 3, t, 1);
  if (s.anchorOffset !== 3 || s.focusOffset !== 1 || s.direction !== "backward") return "backward";
  if (s.getRangeAt(0).startOffset !== 1) return "range order";
  s.collapseToStart();
  if (!s.isCollapsed || s.type !== "Caret" || s.anchorOffset !== 1) return "collapse";
  try { s.getRangeAt(1); return "no IndexSizeError"; }
  catch (e) { if (e.name !== "IndexSizeError") return "getRangeAt threw " + e.name; }
  try { s.removeRange(range); return "no NotFoundError"; }
  catch (e) { if (e.name !== "NotFoundError") return "removeRange threw " + e.name; }
  s.selectAllChildren(document.body);
  if (!s.containsNode(t) || s.focusNode !== document.body) return "all children";
  s.removeAllRanges();
  if (s.rangeCount !== 0) return "removed";
  try { s.collapseToEnd(); return "no InvalidStateError"; }
  catch (e) { if (e.name !== "InvalidStateError") return "collapseToEnd threw " + e.name; }
  return "ok";
})()"#,
    );
    assert_eq!(r, "ok");
}

#[test]
fn reflected_attributes_without_their_own_implementation() {
    let (mut agent, realm) = window(PAGE);
    let r = run(
        &mut agent,
        realm,
        "var t = document.createElement('template'); var a = document.createElement('a');
         var out = [t.htmlFor, t.inert, t.tabIndex, a.tabIndex, t.hidden];
         t.htmlFor = 'x'; t.inert = true; t.autofocus = true; t.tabIndex = 3; t.hidden = 'UNTIL-FOUND';
         out.push(t.getAttribute('for'), t.getAttribute('inert'), t.autofocus, t.getAttribute('tabindex'), t.hidden);
         t.setAttribute('tabindex', ' 7x'); t.inert = false; t.hidden = 0;
         out.push(t.tabIndex, t.hasAttribute('inert'), t.hasAttribute('hidden'));
         out.join('|')",
    );
    assert_eq!(r, "|false|-1|0|false|x||true|3|until-found|7|false|false");
}

#[test]
fn range_insertion_adopts_foreign_nodes_only_when_it_inserts() {
    let (mut agent, realm) = window(PAGE);
    let r = run(
        &mut agent,
        realm,
        "var other = document.implementation.createHTMLDocument('');
         var p = other.createElement('p'); other.body.append(p);
         var c = document.createComment('c'); document.body.append(c);
         var range = document.createRange(); range.setStart(c, 0);
         var out = [];
         try { range.insertNode(p); } catch (e) { out.push(e.name); }
         out.push(p.ownerDocument === other, p.parentNode === other.body);
         try { range.surroundContents(other); } catch (e) { out.push(e.name); }
         range.selectNodeContents(document.getElementById('x'));
         range.surroundContents(p);
         out.push(p.ownerDocument === document, p.parentNode.id, p.textContent);
         out.join()",
    );
    assert_eq!(
        r,
        "HierarchyRequestError,true,true,InvalidNodeTypeError,true,x,text"
    );
}

#[test]
fn selection_text_is_transformed() {
    let (mut agent, realm) = window(
        "<!doctype html><span id=m style='text-transform: math-auto'>x</span>\
         <span id=k style='text-transform: full-size-kana'>ぁ</span>\
         <span id=u style='text-transform: uppercase'>ab</span>",
    );
    let r = run(
        &mut agent,
        realm,
        "var s = getSelection(); var out = [];
         for (var id of ['m', 'k', 'u']) {
           var t = document.getElementById(id).firstChild;
           s.setBaseAndExtent(t, 0, t, t.length);
           out.push(s.toString());
         }
         var r = document.createRange(); r.selectNodeContents(document.getElementById('u'));
         out.push(r.toString());
         out.join()",
    );
    assert_eq!(r, "\u{1D465},あ,AB,ab");
}

#[test]
fn svg_elements_and_windowless_bodies_have_their_event_handlers() {
    let (mut agent, realm) = window(PAGE);
    let r = run(
        &mut agent,
        realm,
        "var g = document.createElementNS('http://www.w3.org/2000/svg', 'g');
         var out = [g instanceof SVGElement, g.onclick, SVGElement.prototype.hasOwnProperty('onclick')];
         var f = function () {};
         window.onfocus = f;
         var b = new DOMParser().parseFromString('', 'text/html').createElement('body');
         out.push(b.onfocus);
         b.onfocus = function () {};
         out.push(window.onfocus === f, b.onfocus, document.body.onfocus === f);
         out.join()",
    );
    assert_eq!(r, "true,,true,,true,,true");
}

#[test]
fn ui_events_keep_their_init_dictionaries() {
    let (mut agent, realm) = window(PAGE);
    let r = run(
        &mut agent,
        realm,
        "var m = new MouseEvent('click', {detail: 7, clientX: 3, ctrlKey: true, button: 2});
         var k = new KeyboardEvent('keydown', {key: 'a', repeat: true});
         var u = document.createEvent('UIEvent');
         u.initUIEvent('x', true, false, null, 4);
         var w = new WheelEvent('wheel', {deltaY: 1.5});
         [m instanceof UIEvent, m.detail, m.clientX, m.x, m.ctrlKey, m.shiftKey,
          m.getModifierState('Control'), m.button, m.relatedTarget, k.key, k.repeat,
          k.code === '', u.type, u.bubbles, u.detail, w.deltaY, w instanceof MouseEvent,
          new UIEvent('a', {view: window}).view === window].join()",
    );
    assert_eq!(
        r,
        "true,7,3,3,true,false,true,2,,a,true,true,x,true,4,1.5,true,true"
    );
}

#[test]
fn inner_text_setters_insert_line_breaks() {
    let (mut agent, realm) = window(PAGE);
    let r = run(
        &mut agent,
        realm,
        "var d = document.createElement('div'); document.body.append(d);
         d.innerText = 'a\\nb\\r\\nc';
         var s = document.createElement('span'); d.append(s);
         s.outerText = 'x';
         [d.innerHTML, d.innerText].join('|')",
    );
    assert_eq!(r, "a<br>b<br>cx|abcx");
}

#[test]
fn canvas_dimensions_reflect_with_defaults() {
    let (mut agent, realm) = window(PAGE);
    let r = run(
        &mut agent,
        realm,
        "var c = document.createElement('canvas');
         var out = [c.width, c.height];
         c.width = 20; c.setAttribute('height', 'x');
         out.push(c.width, c.getAttribute('width'), c.height);
         c.height = 4294967295;
         out.push(c.getAttribute('height'));
         out.join()",
    );
    assert_eq!(r, "300,150,20,20,150,150");
}
