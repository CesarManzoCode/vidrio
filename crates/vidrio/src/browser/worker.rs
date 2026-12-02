//! Dedicated and shared workers (HTML §10.2): `Worker`, `SharedWorker`,
//! `WorkerGlobalScope`, `DedicatedWorkerGlobalScope`,
//! `SharedWorkerGlobalScope`, `importScripts`, `WorkerLocation`.
//!
//! A worker runs in its own realm of the one agent and on the one event
//! loop of the user agent (vault/CONTRACT.md §3.2 keeps a single heap):
//! its tasks interleave with the window's instead of running in parallel,
//! so a worker that never yields blocks its parent (LIMITATIONS.md). The
//! realm's global is a `DedicatedWorkerGlobalScope`; an internal document
//! that no browsing context shows carries the worker's URL and origin and
//! the DOM state of its event targets. The `Worker` object and the global
//! talk through two entangled ports of [`super::messaging`], the outside
//! port (whose object is the `Worker`) and the inside port (whose object
//! is the global). A shared worker is found again by its URL and name;
//! each `new SharedWorker()` entangles its `port` with a new port that
//! the worker's global receives in a `connect` event.

use std::cell::RefCell;
use std::rc::Rc;

use vjs::gc::Realm;
use vjs::{Agent, JsResult, Object, Throw, Value};

use super::event_loop::{TaskSource, queue_task};
use super::messaging::{self, PortId};
use crate::bindings::exception::dom;
use crate::bindings::generated::interface_by_name;
use crate::bindings::install::proto_from_new_target;
use crate::bindings::platform::{self, Native};
use crate::bindings::{IdlValue, Invocation, RealmState};
use crate::dom::events::{Event, EventInit, EventInterface, Target, dispatch};
use crate::dom::{DocRef, Document, DomException};
use crate::fetch::net::{FetchRequest, Mode, fetch_sync};
use crate::url::Url;

type R = JsResult<IdlValue>;

/// A worker of the user agent.
pub struct WorkerRecord {
    /// A shared worker.
    pub shared: bool,
    /// The ports of the shared worker's connections that wait for its
    /// script to run.
    pub pending: Vec<PortId>,
    /// The realm of the `Worker` object.
    pub owner: Realm,
    /// The `Worker` object's event target id in the owner realm.
    pub target: u64,
    pub outside: PortId,
    pub inside: PortId,
    pub url: Url,
    pub name: String,
    /// The worker's realm, once its script was fetched.
    pub realm: Option<Realm>,
    /// The realm's internal document.
    pub document: Option<DocRef>,
    /// The closing flag: no more tasks run in the worker.
    pub closing: bool,
}

/// Every worker that has not been discarded.
#[derive(Default)]
pub struct Workers {
    pub list: RefCell<Vec<WorkerRecord>>,
}

impl Workers {
    /// Whether `doc` is the internal document of a worker that runs: its
    /// tasks are runnable.
    pub fn runs(&self, doc: &DocRef) -> bool {
        self.list
            .borrow()
            .iter()
            .any(|w| !w.closing && w.document.as_ref().is_some_and(|d| Rc::ptr_eq(d, doc)))
    }
}

fn index_of(ua: &super::UserAgent, f: impl Fn(&WorkerRecord) -> bool) -> Option<usize> {
    ua.workers.list.borrow().iter().position(f)
}

/// Fires an event at the event target `target` of the realm of `state`
/// (`Target::Window`: its global); false if it was canceled.
pub fn fire_at(
    agent: &mut Agent,
    state: &Rc<RealmState>,
    target: Target,
    type_: &str,
    interface: EventInterface,
    init: EventInit,
    slots: &[(&'static str, Value)],
) -> bool {
    let Some(doc) = state.document() else {
        return true;
    };
    let now = super::window::window_now(state);
    let mut e = Event::new_trusted(type_, init, now);
    e.interface = interface;
    let ev = e.into_ref();
    let o = crate::bindings::host::event_wrapper(agent, state, &ev);
    if let Some(p) = platform::platform_ref(agent, Value::Object(o)) {
        for (k, v) in slots {
            p.get().set_slot(*k, *v);
        }
    }
    let mut host = crate::bindings::host::JsHost::with_state(agent, doc.clone(), state.clone());
    let r = dispatch(&doc, &mut host, &ev, target, false);
    drop(host);
    super::event_loop::clean_up_after_running_script(agent);
    r
}

// ----- the Worker object ----------------------------------------------------------------

/// The members of `Worker`.
pub fn worker(
    agent: &mut Agent,
    state: &Rc<RealmState>,
    inv: &Invocation,
    member: &str,
) -> Option<R> {
    Some(match member {
        "constructor" => construct(agent, state, inv),
        "postMessage" => (|| {
            let this = inv.this_object().map_or(Value::Undefined, Value::Object);
            let Value::Object(o) = this else {
                return Ok(IdlValue::Undefined);
            };
            let message = crate::bindings::convert::to_js_any(agent, inv.arg(0))?;
            let transfer = super::members::transfer_of(inv.arg(1));
            messaging::port_post_message(agent, o, message, &transfer)?;
            Ok(IdlValue::Undefined)
        })(),
        "terminate" => {
            if let Some(o) = inv.this_object() {
                if let Some(ua) = super::ua() {
                    let port = messaging::port_of_object(agent, o);
                    if let Some(i) = port.and_then(|p| index_of(&ua, |w| w.outside == p)) {
                        terminate(&ua, i);
                    }
                }
            }
            Ok(IdlValue::Undefined)
        }
        _ => return None,
    })
}

/// `new Worker(scriptURL, options)`.
fn construct(agent: &mut Agent, state: &Rc<RealmState>, inv: &Invocation) -> R {
    let Some(ua) = super::ua() else {
        return agent.type_error("no user agent");
    };
    let Some(doc) = state.document() else {
        return agent.type_error("no document");
    };
    let base = super::document::base_url(&doc);
    let Ok(url) = Url::parse(&inv.str(0), Some(&base)) else {
        return dom(agent, DomException::SyntaxError);
    };
    let options = inv.arg(1).as_dict();
    let name = options
        .and_then(|d| d.str("name"))
        .unwrap_or_default()
        .to_string();
    let module = options.and_then(|d| d.str("type")) == Some("module");
    let proto = proto_from_new_target(agent, inv.new_target, inv.iface)?;
    let target = state.next_target.get();
    state.next_target.set(target + 1);
    let o = platform::create(agent, state, inv.iface, Native::EventTarget(target), proto);
    state.targets.borrow_mut().insert(target, o);
    let (outside, inside) = messaging::entangled_pair(state.realm, o, target, true);
    ua.workers.list.borrow_mut().push(WorkerRecord {
        shared: false,
        pending: Vec::new(),
        owner: state.realm,
        target,
        outside,
        inside,
        url: url.clone(),
        name,
        realm: None,
        document: None,
        closing: false,
    });
    let origin = doc.borrow().origin.clone();
    let client = doc.borrow().url.clone();
    let owner = state.realm;
    queue_task(TaskSource::Networking, Some(doc), move |agent| {
        run_worker(agent, owner, outside, url, origin, client, module)
    });
    Ok(IdlValue::Object(o))
}

/// Fetches `url` for a worker: the response body, or `None` for a network
/// error, a status that is not ok or (over HTTP) a type that is not
/// JavaScript.
fn fetch_script(url: &Url, origin: crate::url::Origin, client: Url, mode: Mode) -> Option<Vec<u8>> {
    let ua = super::ua()?;
    let mut req = FetchRequest::new(url.clone(), origin, Some(client));
    req.mode = mode;
    let (head, body) = fetch_sync(&ua, req).ok()?;
    if !(200..=299).contains(&head.status) && head.kind != crate::fetch::net::ResponseType::Opaque {
        return None;
    }
    let http = matches!(url.scheme.as_str(), "http" | "https");
    if http {
        let ty = crate::fetch::headers::get(&head.headers, "content-type")
            .and_then(|t| crate::mime::MimeType::parse(&t));
        if !ty.is_some_and(|t| t.is_javascript()) {
            return None;
        }
    }
    Some(body)
}

/// "Run a worker" (HTML §10.2.4): fetches the script, creates the realm,
/// runs the script and enables the inside port.
fn run_worker(
    agent: &mut Agent,
    owner: Realm,
    outside: PortId,
    url: Url,
    origin: crate::url::Origin,
    client: Url,
    module: bool,
) {
    let Some(ua) = super::ua() else {
        return;
    };
    let Some(i) = index_of(&ua, |w| w.outside == outside) else {
        return;
    };
    if ua.workers.list.borrow()[i].closing {
        return;
    }
    let mode = if url.scheme == "data" {
        Mode::Cors
    } else {
        Mode::SameOrigin
    };
    let body = if module {
        None
    } else {
        fetch_script(&url, origin.clone(), client, mode)
    };
    let Some(body) = body else {
        fire_on_worker(
            agent,
            owner,
            outside,
            "error",
            EventInterface::Event,
            false,
            &[],
        );
        return;
    };
    let mut d = Document::new_html();
    d.url = url.clone();
    d.origin = if url.scheme == "data" {
        crate::url::Origin::new_opaque()
    } else {
        url.origin()
    };
    let doc: DocRef = Rc::new(RefCell::new(d));
    let secure = crate::bindings::state_of(agent, owner).is_some_and(|s| s.options.secure_context);
    let shared = ua.workers.list.borrow()[i].shared;
    let Some(realm) = crate::bindings::create_worker_realm(agent, doc.clone(), secure, shared)
    else {
        return;
    };
    let Some(state) = crate::bindings::state_of(agent, realm) else {
        return;
    };
    state.html.time_origin.set(ua.event_loop.clock.now());
    let (inside, global) = {
        let mut list = ua.workers.list.borrow_mut();
        list[i].realm = Some(realm);
        list[i].document = Some(doc);
        (list[i].inside, state.global.get())
    };
    if shared {
        let source = crate::encoding::decode(&body, crate::encoding::Encoding::Utf8).0;
        super::script::run_classic_source(agent, &state, &source, Some(&url.href()));
        let pending = std::mem::take(&mut ua.workers.list.borrow_mut()[i].pending);
        for port in pending {
            connect(agent, realm, port);
        }
        return;
    }
    if let Some(g) = global {
        messaging::bind_port(inside, realm, g, 0);
    }
    let source = crate::encoding::decode(&body, crate::encoding::Encoding::Utf8).0;
    super::script::run_classic_source(agent, &state, &source, Some(&url.href()));
    messaging::enable(&ua, inside);
}

// ----- the SharedWorker object ----------------------------------------------------------

/// The members of `SharedWorker`.
pub fn shared_worker(
    agent: &mut Agent,
    state: &Rc<RealmState>,
    inv: &Invocation,
    member: &str,
) -> Option<R> {
    Some(match member {
        "constructor" => construct_shared(agent, state, inv),
        "get_port" => {
            Ok(inv
                .this
                .as_ref()
                .and_then(|p| p.get().slot("port"))
                .map_or(IdlValue::Null, |v| match v {
                    Value::Object(o) => IdlValue::Object(o),
                    _ => IdlValue::Null,
                }))
        }
        _ => return None,
    })
}

/// `new SharedWorker(scriptURL, options)` (HTML §10.2.6.4): the worker of
/// the same URL, name and origin if it runs, a new one otherwise.
fn construct_shared(agent: &mut Agent, state: &Rc<RealmState>, inv: &Invocation) -> R {
    let Some(ua) = super::ua() else {
        return agent.type_error("no user agent");
    };
    let Some(doc) = state.document() else {
        return agent.type_error("no document");
    };
    let base = super::document::base_url(&doc);
    let Ok(url) = Url::parse(&inv.str(0), Some(&base)) else {
        return dom(agent, DomException::SyntaxError);
    };
    let (name, module) = match inv.arg(1) {
        IdlValue::Dictionary(d) => (
            d.str("name").unwrap_or_default().to_string(),
            d.str("type") == Some("module"),
        ),
        IdlValue::String(s) => (s.clone(), false),
        _ => (String::new(), false),
    };
    let proto = proto_from_new_target(agent, inv.new_target, inv.iface)?;
    let target = state.next_target.get();
    state.next_target.set(target + 1);
    let o = platform::create(agent, state, inv.iface, Native::EventTarget(target), proto);
    state.targets.borrow_mut().insert(target, o);
    let (port, port_target) = messaging::new_port_object(agent, state);
    let (_, remote) = messaging::entangled_pair(state.realm, port, port_target, false);
    if let Some(p) = platform::platform_ref(agent, Value::Object(o)) {
        p.get().set_slot("port", Value::Object(port));
    }
    let origin = doc.borrow().origin.clone();
    let existing = {
        let mut list = ua.workers.list.borrow_mut();
        let found = list.iter_mut().find(|w| {
            w.shared
                && !w.closing
                && w.url == url
                && w.name == name
                && w.document
                    .as_ref()
                    .is_none_or(|d| d.borrow().origin.same_origin(&origin))
        });
        match found {
            Some(w) => {
                if w.realm.is_none() {
                    w.pending.push(remote);
                }
                Some(w.realm)
            }
            None => None,
        }
    };
    match existing {
        Some(Some(realm)) => {
            let worker_doc = crate::bindings::state_of(agent, realm).and_then(|s| s.document());
            queue_task(TaskSource::DomManipulation, worker_doc, move |agent| {
                connect(agent, realm, remote)
            });
        }
        Some(None) => {}
        None => {
            // The identity of the worker: a port pair that carries no
            // messages (they go through the connections' ports).
            let (outside, inside) = messaging::entangled_pair(state.realm, o, target, false);
            ua.workers.list.borrow_mut().push(WorkerRecord {
                shared: true,
                pending: vec![remote],
                owner: state.realm,
                target,
                outside,
                inside,
                url: url.clone(),
                name,
                realm: None,
                document: None,
                closing: false,
            });
            let client = doc.borrow().url.clone();
            let owner = state.realm;
            queue_task(TaskSource::Networking, Some(doc), move |agent| {
                run_worker(agent, owner, outside, url, origin, client, module)
            });
        }
    }
    Ok(IdlValue::Object(o))
}

/// Gives the port `remote` of a new connection to the shared worker of
/// `realm`: a `connect` event at its global with the port as source.
fn connect(agent: &mut Agent, realm: Realm, remote: PortId) {
    let Some(state) = crate::bindings::state_of(agent, realm) else {
        return;
    };
    let port = messaging::port_object(agent, &state, remote);
    let ports = messaging::frozen_array(agent, realm, &[port]);
    let empty = Value::String(agent.heap.alloc_str(""));
    let keep = Rc::new(super::window::Roots(vec![
        Value::Object(port),
        ports,
        empty,
    ]));
    let root = agent
        .heap
        .add_root_set(keep.clone() as Rc<dyn vjs::gc::Trace>);
    fire_at(
        agent,
        &state,
        Target::Window,
        "connect",
        EventInterface::Other("MessageEvent"),
        EventInit::default(),
        &[
            ("data", empty),
            ("origin", empty),
            ("lastEventId", empty),
            ("source", Value::Object(port)),
            ("ports", ports),
        ],
    );
    agent.heap.remove_root_set(root);
}

/// Fires an event at the `Worker` object of the worker whose outside port
/// is `outside`, in its owner realm; false if it was canceled.
fn fire_on_worker(
    agent: &mut Agent,
    owner: Realm,
    outside: PortId,
    type_: &str,
    interface: EventInterface,
    cancelable: bool,
    slots: &[(&'static str, Value)],
) -> bool {
    let Some(ua) = super::ua() else {
        return true;
    };
    let Some(target) = ua
        .workers
        .list
        .borrow()
        .iter()
        .find(|w| w.outside == outside)
        .map(|w| w.target)
    else {
        return true;
    };
    let Some(state) = crate::bindings::state_of(agent, owner) else {
        return true;
    };
    let init = EventInit {
        cancelable,
        ..EventInit::default()
    };
    fire_at(
        agent,
        &state,
        Target::Other(target),
        type_,
        interface,
        init,
        slots,
    )
}

/// Reports an exception of a worker's script that its global did not
/// handle to the `Worker` object (HTML §10.2.5, "runtime script errors").
pub fn report_to_owner(
    agent: &mut Agent,
    realm: Realm,
    message: String,
    filename: String,
    line: f64,
    column: f64,
) {
    let Some(ua) = super::ua() else {
        return;
    };
    let Some((owner, outside)) = ua
        .workers
        .list
        .borrow()
        .iter()
        .find(|w| w.realm == Some(realm))
        .map(|w| (w.owner, w.outside))
    else {
        return;
    };
    let doc = crate::bindings::state_of(agent, owner).and_then(|s| s.document());
    queue_task(TaskSource::DomManipulation, doc, move |agent| {
        let m = Value::String(agent.heap.alloc_str(&message));
        let f = Value::String(agent.heap.alloc_str(&filename));
        let keep = Rc::new(super::window::Roots(vec![m, f]));
        let root = agent
            .heap
            .add_root_set(keep.clone() as Rc<dyn vjs::gc::Trace>);
        fire_on_worker(
            agent,
            owner,
            outside,
            "error",
            EventInterface::Other("ErrorEvent"),
            true,
            &[
                ("message", m),
                ("filename", f),
                ("lineno", Value::Number(line)),
                ("colno", Value::Number(column)),
                ("error", Value::Null),
            ],
        );
        agent.heap.remove_root_set(root);
    });
}

/// Sets the closing flag of worker `i` and discards its realm from a task
/// (the script that called `close()` or `terminate()` may still run).
fn terminate(ua: &super::UserAgent, i: usize) {
    let (inside, outside, realm) = {
        let mut list = ua.workers.list.borrow_mut();
        let w = &mut list[i];
        if w.closing {
            return;
        }
        w.closing = true;
        (w.inside, w.outside, w.realm)
    };
    messaging::forget_ports(ua, &[inside, outside]);
    if let Some(realm) = realm {
        super::event_loop::clear_timers_of(ua, realm);
        queue_task(TaskSource::Other, None, move |agent| discard(agent, realm));
    }
}

/// Forgets the realm of a closed worker.
fn discard(agent: &mut Agent, realm: Realm) {
    let Some(ua) = super::ua() else {
        return;
    };
    // Its own workers go with it.
    let children: Vec<usize> = ua
        .workers
        .list
        .borrow()
        .iter()
        .enumerate()
        .filter(|(_, w)| w.owner == realm)
        .map(|(i, _)| i)
        .collect();
    for i in children {
        terminate(&ua, i);
    }
    super::event_loop::clear_timers_of(&ua, realm);
    messaging::window_discarded(&ua, realm);
    crate::bindings::discard_document(agent, realm);
    ua.workers
        .list
        .borrow_mut()
        .retain(|w| w.realm != Some(realm));
}

/// Terminates the workers whose owner is the window or worker of `realm`
/// (its document was discarded).
pub fn owner_discarded(ua: &super::UserAgent, realm: Realm) {
    let owned: Vec<usize> = ua
        .workers
        .list
        .borrow()
        .iter()
        .enumerate()
        .filter(|(_, w)| w.owner == realm)
        .map(|(i, _)| i)
        .collect();
    for i in owned {
        terminate(ua, i);
    }
}

// ----- inside the worker --------------------------------------------------------------

/// The members of `WorkerGlobalScope` and `DedicatedWorkerGlobalScope`.
pub fn global_scope(
    agent: &mut Agent,
    state: &Rc<RealmState>,
    inv: &Invocation,
    member: &str,
) -> Option<R> {
    Some(match member {
        "get_self" => Ok(state.global.get().map_or(IdlValue::Null, IdlValue::Object)),
        "get_location" => Ok(cached(agent, state, &state.html.location, "WorkerLocation")),
        "get_navigator" => Ok(cached(
            agent,
            state,
            &state.html.navigator,
            "WorkerNavigator",
        )),
        "get_name" => {
            let ua = super::ua()?;
            let list = ua.workers.list.borrow();
            Ok(IdlValue::String(
                list.iter()
                    .find(|w| w.realm == Some(state.realm))
                    .map(|w| w.name.clone())
                    .unwrap_or_default(),
            ))
        }
        "importScripts" => import_scripts(agent, state, inv),
        "postMessage" => (|| {
            let Some(global) = state.global.get() else {
                return Ok(IdlValue::Undefined);
            };
            let message = crate::bindings::convert::to_js_any(agent, inv.arg(0))?;
            let transfer = super::members::transfer_of(inv.arg(1));
            messaging::port_post_message(agent, global, message, &transfer)?;
            Ok(IdlValue::Undefined)
        })(),
        "close" => {
            if let Some(ua) = super::ua() {
                if let Some(i) = index_of(&ua, |w| w.realm == Some(state.realm)) {
                    terminate(&ua, i);
                }
            }
            Ok(IdlValue::Undefined)
        }
        _ => return None,
    })
}

fn cached(
    agent: &mut Agent,
    state: &RealmState,
    cell: &std::cell::Cell<Option<Object>>,
    name: &str,
) -> IdlValue {
    if let Some(o) = cell.get() {
        return IdlValue::Object(o);
    }
    let Some(iface) = interface_by_name(name) else {
        return IdlValue::Null;
    };
    let o = platform::create(agent, state, iface, Native::None, None);
    cell.set(Some(o));
    IdlValue::Object(o)
}

/// `importScripts(...urls)` (HTML §10.3.2): fetches every URL first, then
/// runs each script in order, rethrowing its exceptions.
fn import_scripts(agent: &mut Agent, state: &Rc<RealmState>, inv: &Invocation) -> R {
    let Some(doc) = state.document() else {
        return Ok(IdlValue::Undefined);
    };
    let base = doc.borrow().url.clone();
    let origin = doc.borrow().origin.clone();
    let mut urls = Vec::new();
    for v in &inv.args {
        match Url::parse(v.as_str(), Some(&base)) {
            Ok(u) => urls.push(u),
            Err(_) => return dom(agent, DomException::SyntaxError),
        }
    }
    for url in urls {
        let Some(body) = fetch_script(&url, origin.clone(), base.clone(), Mode::NoCors) else {
            return dom(agent, DomException::NetworkError);
        };
        let source = crate::encoding::decode(&body, crate::encoding::Encoding::Utf8).0;
        let href = url.href();
        let record =
            vjs::module::create_script_record(agent, state.realm, Some(Rc::from(href.as_str())));
        if let Err(Throw(e)) =
            vjs::evaluate_script_record(agent, state.realm, &source, Some(record))
        {
            return Err(Throw(e));
        }
    }
    Ok(IdlValue::Undefined)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::{Browser, BrowserOptions, ClockMode};
    use std::time::Duration;

    fn browser() -> Browser {
        Browser::new(BrowserOptions {
            clock: ClockMode::Virtual,
            ..BrowserOptions::default()
        })
    }

    #[test]
    fn data_url_worker_round_trip() {
        let mut b = browser();
        let id = b.open("about:blank").unwrap();
        b.run_until_idle(Duration::from_secs(5));
        let src = "data:text/javascript,\
            onmessage = e => postMessage([e.data * 2, self instanceof DedicatedWorkerGlobalScope, \
            typeof document, typeof TextDecoder, location.protocol]);";
        let r = b.evaluate_to_string(
            id,
            &format!(
                "var out = 'none'; var w = new Worker('{src}'); \
                 w.onmessage = e => {{ out = String(e.data); }}; w.postMessage(21); typeof w"
            ),
        );
        assert_eq!(r, "object");
        b.run_until_idle(Duration::from_secs(5));
        assert_eq!(
            b.evaluate_to_string(id, "out"),
            "42,true,undefined,function,data:"
        );
    }

    #[test]
    fn worker_error_reaches_owner() {
        let mut b = browser();
        let id = b.open("about:blank").unwrap();
        b.run_until_idle(Duration::from_secs(5));
        b.evaluate_to_string(
            id,
            "var seen = ''; var w = new Worker('data:text/javascript,throw new TypeError(\"x\")'); \
             w.onerror = e => { seen = e.type + ':' + (e instanceof ErrorEvent) + ':' + e.message; e.preventDefault(); };",
        );
        b.run_until_idle(Duration::from_secs(5));
        assert_eq!(
            b.evaluate_to_string(id, "seen"),
            "error:true:Uncaught TypeError: x"
        );
    }

    #[test]
    fn fetch_inside_worker() {
        let mut b = browser();
        let id = b.open("about:blank").unwrap();
        b.run_until_idle(Duration::from_secs(5));
        b.evaluate_to_string(
            id,
            "var got = ''; var w = new Worker('data:text/javascript,\
             fetch(\"data:text/plain,hi\").then(r => r.text()).then(t => postMessage(t))'); \
             w.onmessage = e => { got = e.data; };",
        );
        b.run_until_idle(Duration::from_secs(5));
        assert_eq!(b.evaluate_to_string(id, "got"), "hi");
    }

    #[test]
    fn shared_worker_connections() {
        let mut b = browser();
        let id = b.open("about:blank").unwrap();
        b.run_until_idle(Duration::from_secs(5));
        b.evaluate_to_string(
            id,
            "var got = []; var src = 'data:text/javascript,var n = 0; onconnect = e => { n++; \
             var p = e.source; p.onmessage = m => p.postMessage([m.data, n, e.ports[0] === p, \
             self instanceof SharedWorkerGlobalScope, typeof postMessage].join())}'; \
             var a = new SharedWorker(src, 'w'); a.port.onmessage = e => got.push(e.data); \
             a.port.postMessage('one'); \
             var b = new SharedWorker(src, {name: 'w'}); b.port.onmessage = e => got.push(e.data); \
             b.port.postMessage('two');",
        );
        b.run_until_idle(Duration::from_secs(5));
        assert_eq!(
            b.evaluate_to_string(id, "got.sort().join('|')"),
            "one,2,true,true,undefined|two,2,true,true,undefined"
        );
    }

    #[test]
    fn terminate_stops_messages() {
        let mut b = browser();
        let id = b.open("about:blank").unwrap();
        b.run_until_idle(Duration::from_secs(5));
        b.evaluate_to_string(
            id,
            "var n = 0; var w = new Worker('data:text/javascript,setInterval(() => postMessage(1), 10)'); \
             w.onmessage = () => { n++; if (n == 3) w.terminate(); };",
        );
        b.run_until_idle(Duration::from_secs(5));
        assert_eq!(b.evaluate_to_string(id, "n"), "3");
    }
}
