//! Links to web pages, in the preview and in the exported files.

use scrift_core::docx::{self, WordOptions};
use scrift_core::layout::Layout;
use scrift_core::{Engine, convert, template};
use serde_json::{Value, json};

const VIDEO: &str = "https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=RDdQw4w9WgXcQ&start_radio=1";

fn with_link(href: &str, more: &[Value]) -> Value {
    let mut marks = vec![json!({"type": "link", "attrs": {"href": href}})];
    marks.extend_from_slice(more);
    json!({"type": "doc", "content": [
        {"type": "paragraph", "content": [{"type": "text", "text": "a link", "marks": marks}]},
        {"type": "paragraph", "content": [{"type": "text", "text": "after it"}]},
    ]})
}

fn compile(doc: &Value) -> scrift_core::Compiled {
    let source = template::document(&convert::to_typst(doc), &Layout::default(), "en");
    Engine::new(std::env::temp_dir())
        .compile(&source)
        .unwrap_or_else(|p| panic!("{p:?}\n{source}"))
}

/// The addresses in a page of the preview, read as the webview reads it:
/// a page that is not well-formed XML does not show at all.
fn addresses(svg: &str) -> Vec<String> {
    let mut reader = quick_xml::Reader::from_str(svg);
    let mut found = vec![];
    loop {
        match reader.read_event().expect("well-formed") {
            quick_xml::events::Event::Start(e) | quick_xml::events::Event::Empty(e) => {
                for a in e.attributes() {
                    let a = a.expect("well-formed attribute");
                    let raw = a.value.as_ref();
                    assert!(!raw.contains('<'), "{raw}");
                    let value = quick_xml::escape::unescape(raw).expect("escaped");
                    if e.name().as_ref() == "a" && a.key.as_ref() == "href" {
                        found.push(value.into_owned());
                    }
                }
            }
            quick_xml::events::Event::Eof => return found,
            _ => {}
        }
    }
}

#[test]
fn the_preview_shows_a_page_with_any_address() {
    for href in [
        VIDEO,
        "https://example.com/?a=1&b=<2>&c=\"3\"&amp;d='4'",
        "https://example.com/æøå?q=%26&r",
        "mailto:a@example.com?subject=x&body=y",
    ] {
        let pages = Engine::preview_pages(&compile(&with_link(href, &[])), &[]);
        let svg = pages[0].1.as_ref().unwrap();
        assert_eq!(addresses(svg), [href]);
    }
}

#[test]
fn an_address_typst_refuses_does_not_stop_the_document() {
    for href in [
        String::new(),
        " ".into(),
        format!("https://x.dk/{}", "a".repeat(9000)),
    ] {
        compile(&with_link(&href, &[]));
    }
}

#[test]
fn links_are_in_the_exports_and_look_like_links() {
    let doc = with_link(VIDEO, &[]);
    let pdf = Engine::pdf_bytes(&compile(&doc)).unwrap();
    let address = format!("({VIDEO})");
    assert!(pdf.windows(address.len()).any(|w| w == address.as_bytes()));

    let word = docx::export(
        &doc,
        &std::env::temp_dir(),
        &WordOptions {
            lang: "en",
            layout: &Layout::default(),
            bibliography: None,
            title: "",
            comments: &[],
        },
        &mut |_, _| Err("none".into()),
    )
    .unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(word)).unwrap();
    let mut rels = String::new();
    std::io::Read::read_to_string(
        &mut zip.by_name("word/_rels/document.xml.rels").unwrap(),
        &mut rels,
    )
    .unwrap();
    assert!(rels.contains(&VIDEO.replace('&', "&amp;")), "{rels}");

    let source = convert::to_typst(&doc);
    assert!(
        source.contains("#text(fill: rgb(\"#0563c1\"))[#underline[#link("),
        "{source}"
    );
    // A colour chosen for the words is kept, and they are underlined once.
    let own = [
        json!({"type": "underline"}),
        json!({"type": "textStyle", "attrs": {"color": "#aa0000"}}),
    ];
    let source = convert::to_typst(&with_link(VIDEO, &own));
    assert!(!source.contains("0563c1"), "{source}");
    assert_eq!(source.matches("#underline").count(), 1, "{source}");
    compile(&with_link(VIDEO, &own));
}
