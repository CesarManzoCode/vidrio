// Scratch: dumps the fragment tree of the file in DUMP_FILE (not committed).
use std::cell::RefCell;
use std::rc::Rc;
use vidrio::css::style::styles;
use vidrio::dom::{DocRef, NodeId};
use vidrio::layout::fragment::{Fragment, FragmentKind};
use vidrio::layout::{Options, layout};

fn dump(f: &Fragment, depth: usize, out: &mut String) {
    let kind = match &f.kind {
        FragmentKind::Text(t) => format!("Text {:?}", t.text),
        k => format!("{:?}", k).chars().take(40).collect(),
    };
    out.push_str(&format!(
        "{}{} node={:?} rect=({:.1},{:.1},{:.1},{:.1}) b=({:.0},{:.0},{:.0},{:.0})\n",
        "  ".repeat(depth),
        kind,
        f.node.map(|n| n.0),
        f.rect.x,
        f.rect.y,
        f.rect.width,
        f.rect.height,
        f.border.top,
        f.border.right,
        f.border.bottom,
        f.border.left
    ));
    for c in &f.children {
        dump(c, depth + 1, out);
    }
}

#[test]
fn dump_file() {
    let Ok(path) = std::env::var("DUMP_FILE") else {
        return;
    };
    let html = std::fs::read_to_string(&path).unwrap();
    let xml = path.ends_with(".xht") || path.ends_with(".xhtml");
    let doc: DocRef = Rc::new(RefCell::new(if xml {
        let mut d =
            vidrio::dom::Document::new(vidrio::dom::DocumentKind::Xml, "application/xhtml+xml");
        vidrio::xml::parse_into(&mut d, &html).unwrap();
        d
    } else {
        vidrio::html::parse_document(&html, true)
    }));
    let map = styles(&doc);
    let images = |_: NodeId| Some((15.0, 25.0));
    let tree = layout(
        &doc.borrow(),
        &map,
        Options {
            viewport: (800.0, 600.0),
            web_fonts: vec![],
            system_fonts: true,
            images: &images,
        },
    );
    let mut out = String::new();
    dump(&tree.root, 0, &mut out);
    std::fs::write(std::env::var("DUMP_OUT").unwrap(), out).unwrap();
}
