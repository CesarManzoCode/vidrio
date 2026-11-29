//! Style sheets that load (HTML §4.2.4 and §4.6.7.3, CSS Cascade §6):
//! a `link rel=stylesheet` fetches its sheet, delays the load event,
//! blocks scripts while the parser runs, and fires `load` or `error`;
//! the `@import` rules of a fetched or inline sheet fetch theirs.

use std::rc::Rc;

use vjs::Agent;

use crate::css::om::{self, RuleKind, SheetRef};
use crate::css::sheets;
use crate::dom::events::{EventInit, Target};
use crate::dom::{DocRef, NodeId};
use crate::encoding::Encoding;
use crate::url::Url;

/// The deepest `@import` chain that is followed.
const MAX_IMPORT_DEPTH: usize = 16;

/// The fallback encoding of a sheet (CSS Syntax §3.2): the `charset` of
/// its content type, else the label of a leading `@charset "…";` (with
/// UTF-16BE/LE read as UTF-8), else the environment encoding.
fn fallback_encoding(body: &[u8], content_type: Option<&str>, environment: Encoding) -> Encoding {
    if let Some(e) = super::loader::charset_of(content_type) {
        return e;
    }
    if let Some(e) = at_charset(body) {
        return match e {
            Encoding::Utf16Be | Encoding::Utf16Le => Encoding::Utf8,
            e => e,
        };
    }
    environment
}

/// The encoding named by an `@charset "…";` at the very start of the
/// first 1024 bytes of `body`.
fn at_charset(body: &[u8]) -> Option<Encoding> {
    let head = &body[..body.len().min(1024)];
    let rest = head.strip_prefix(b"@charset \"")?;
    let end = rest.iter().position(|&b| b == b'"')?;
    if rest.get(end + 1) != Some(&b';') {
        return None;
    }
    Encoding::for_label_bytes(&rest[..end])
}

/// Decodes a sheet's bytes (CSS Syntax §3.2): a BOM wins, then the
/// fallback encoding. Returns the text and the encoding used, which is
/// the environment encoding of the sheets it imports.
fn decode(body: &[u8], content_type: Option<&str>, environment: Encoding) -> (String, Encoding) {
    crate::encoding::decode(body, fallback_encoding(body, content_type, environment))
}

/// The environment encoding of a `link` element's sheet: its `charset`
/// attribute when it names an encoding, else the document's encoding.
fn link_encoding(doc: &DocRef, node: NodeId) -> Encoding {
    let d = doc.borrow();
    d.get_attribute(node, "charset")
        .and_then(Encoding::for_label)
        .unwrap_or(d.encoding)
}

/// Runs when a `link` element is inserted, or its `rel`, `href`,
/// `media` or `type` change: (re)fetches its sheet if it is a connected
/// stylesheet link with a URL, and drops the old sheet otherwise.
pub fn link_changed(doc: &DocRef, node: NodeId) {
    let (is_link, href) = {
        let d = doc.borrow();
        (
            sheets::is_stylesheet_link(&d, node) && d.is_connected(node),
            d.get_attribute(node, "href").map(str::to_string),
        )
    };
    sheets::set_link_sheet(doc, node, None);
    if !is_link {
        return;
    }
    let Some(ua) = super::ua() else {
        return;
    };
    let Some(info) = ua.doc_info(doc) else {
        return;
    };
    let base = super::document::base_url(doc);
    let url = match href.as_deref().filter(|h| !h.is_empty()) {
        Some(h) => Url::parse(h, Some(&base)).ok(),
        None => None,
    };
    let Some(url) = url else {
        // No URL: nothing loads, and nothing fires (HTML §4.6.7.3).
        return;
    };
    let environment = link_encoding(doc, node);
    let blocking = info.active_parser().is_some();
    if blocking {
        sheets::add_blocking(doc, node);
    }
    info.load_delay.set(info.load_delay.get() + 1);
    let doc2 = doc.clone();
    super::loader::fetch(&ua, url, Some(doc.clone()), move |agent, result| {
        let sheet = match result {
            Ok(r) if (200..300).contains(&r.status) => {
                let css_type = r.content_type.as_deref().is_none_or(|t| {
                    let essence = t.split(';').next().unwrap_or("").trim();
                    essence.eq_ignore_ascii_case("text/css") || essence.is_empty()
                });
                css_type.then(|| {
                    let (text, encoding) = decode(&r.body, r.content_type.as_deref(), environment);
                    let sheet = om::parse_sheet(&text);
                    {
                        let mut s = sheet.borrow_mut();
                        s.href = Some(r.url.href());
                        s.base_url = Some(r.url.href());
                    }
                    (sheet, encoding)
                })
            }
            _ => None,
        };
        let still_link = {
            let d = doc2.borrow();
            sheets::is_stylesheet_link(&d, node) && d.is_connected(node)
        };
        let ok = sheet.is_some();
        if still_link {
            if let Some((sheet, encoding)) = &sheet {
                sheets::set_link_sheet(&doc2, node, Some(sheet.clone()));
                load_imports(&doc2, sheet, *encoding, 0);
            }
            let event = if ok { "load" } else { "error" };
            super::navigable::fire_simple_event(
                agent,
                &doc2,
                Target::Node(node),
                event,
                EventInit::default(),
            );
        }
        finish(agent, &doc2, node);
    });
}

/// The sheet of `node` is done: it stops blocking scripts and delaying
/// the load event, and the parser and "the end" go on.
fn finish(agent: &mut Agent, doc: &DocRef, node: NodeId) {
    sheets::remove_blocking(doc, node);
    if let Some(info) = super::ua().and_then(|ua| ua.doc_info(doc)) {
        info.load_delay.set(info.load_delay.get().saturating_sub(1));
    }
    super::document::resume_parser_soon(doc);
    super::document::continue_the_end(agent, doc);
}

/// Fetches the sheets of the `@import` rules of `sheet` (whose rules may
/// be read before they arrive: `styleSheet` is `null` until then);
/// `encoding` is the one `sheet` was decoded with.
pub fn load_imports(doc: &DocRef, sheet: &SheetRef, encoding: Encoding, depth: usize) {
    if depth >= MAX_IMPORT_DEPTH {
        return;
    }
    let Some(ua) = super::ua() else {
        return;
    };
    let base = {
        let s = sheet.borrow();
        s.base_url
            .as_deref()
            .and_then(|b| Url::parse(b, None).ok())
            .unwrap_or_else(|| super::document::base_url(doc))
    };
    let rules: Vec<_> = sheet.borrow().rules.clone();
    for rule in rules {
        let href = match &rule.borrow().kind {
            RuleKind::Import { href, supports, .. } => {
                if supports
                    .as_deref()
                    .is_some_and(|c| !om::css_supports_condition(c))
                {
                    continue;
                }
                href.clone()
            }
            _ => continue,
        };
        let Ok(url) = Url::parse(&href, Some(&base)) else {
            continue;
        };
        let info = ua.doc_info(doc);
        if let Some(info) = &info {
            info.load_delay.set(info.load_delay.get() + 1);
        }
        let doc2 = doc.clone();
        let parent = Rc::downgrade(sheet);
        let rule2 = Rc::downgrade(&rule);
        super::loader::fetch(&ua, url, Some(doc.clone()), move |agent, result| {
            if let (Ok(r), Some(rule), Some(parent)) = (result, rule2.upgrade(), parent.upgrade()) {
                if (200..300).contains(&r.status) {
                    let (text, child_encoding) =
                        decode(&r.body, r.content_type.as_deref(), encoding);
                    let child = om::parse_sheet(&text);
                    {
                        let mut c = child.borrow_mut();
                        c.href = Some(r.url.href());
                        c.base_url = Some(r.url.href());
                        c.owner_rule = Some(Rc::downgrade(&rule));
                        c.parent_sheet = Some(Rc::downgrade(&parent));
                    }
                    if let RuleKind::Import { sheet, media, .. } = &mut rule.borrow_mut().kind {
                        child.borrow_mut().media = media.clone();
                        *sheet = Some(child.clone());
                    }
                    load_imports(&doc2, &child, child_encoding, depth + 1);
                }
            }
            if let Some(info) = super::ua().and_then(|ua| ua.doc_info(&doc2)) {
                info.load_delay.set(info.load_delay.get().saturating_sub(1));
            }
            super::document::continue_the_end(agent, &doc2);
        });
    }
}

/// Runs when the text of a connected `style` element may have changed:
/// its sheet is updated and its imports load.
pub fn style_changed(doc: &DocRef, node: NodeId) {
    if let Some(sheet) = sheets::sheet_of(doc, node) {
        let has_imports = sheet
            .borrow()
            .rules
            .iter()
            .any(|r| matches!(&r.borrow().kind, RuleKind::Import { sheet: None, .. }));
        if has_imports {
            let encoding = doc.borrow().encoding;
            load_imports(doc, &sheet, encoding, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_type_charset_wins_over_at_charset() {
        let body = b"@charset \"shift_jis\"; p {}";
        let e = fallback_encoding(body, Some("text/css; charset=iso-8859-1"), Encoding::Utf8);
        assert_eq!(e, Encoding::for_label("iso-8859-1").unwrap());
        assert_eq!(
            fallback_encoding(body, Some("text/css"), Encoding::Utf8),
            Encoding::for_label("shift_jis").unwrap()
        );
    }

    #[test]
    fn at_charset_must_match_byte_for_byte() {
        assert_eq!(
            at_charset(b"@charset \"Big5\";"),
            Encoding::for_label("big5")
        );
        assert_eq!(at_charset(b"@CHARSET \"big5\";"), None);
        assert_eq!(at_charset(b"@charset  \"big5\";"), None);
        assert_eq!(at_charset(b"@charset 'big5';"), None);
        assert_eq!(at_charset(b"@charset \"big5\" ;"), None);
        assert_eq!(at_charset(b" @charset \"big5\";"), None);
        assert_eq!(at_charset(b"@charset \"bogus\";"), None);
    }

    #[test]
    fn utf16_at_charset_reads_as_utf8_and_environment_is_the_fallback() {
        let latin1 = Encoding::for_label("windows-1252").unwrap();
        assert_eq!(
            fallback_encoding(b"@charset \"utf-16le\";", None, latin1),
            Encoding::Utf8
        );
        assert_eq!(fallback_encoding(b"p { color: red }", None, latin1), latin1);
    }

    #[test]
    fn decoding_uses_the_bom_then_the_fallback() {
        let latin1 = Encoding::for_label("windows-1252").unwrap();
        let (text, e) = decode(b".\xf1\xdd {}", None, latin1);
        assert_eq!((text.as_str(), e), (".\u{f1}\u{dd} {}", latin1));
        let (text, e) = decode(b"\xef\xbb\xbf.\xc3\xb1 {}", None, latin1);
        assert_eq!((text.as_str(), e), (".\u{f1} {}", Encoding::Utf8));
    }
}
