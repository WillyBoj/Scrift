//! Sections with their own number of columns, in the PDF and the Word copy.

use std::io::Read;

use scrift_core::layout::Layout;
use scrift_core::{Engine, convert, docx, template};
use serde_json::{Value, json};

fn text(s: &str) -> Value {
    json!({"type": "text", "text": s})
}

/// Enough text to reach the second column of a page.
fn long(word: &str) -> Value {
    json!({"type": "paragraph", "content": [text(&format!("{word} ").repeat(1000))]})
}

fn short(s: &str) -> Value {
    json!({"type": "paragraph", "content": [text(s)]})
}

fn h1(s: &str, columns: Option<u8>) -> Value {
    json!({"type": "heading", "attrs": {"level": 1, "columns": columns}, "content": [text(s)]})
}

fn title() -> Value {
    json!({"type": "title", "content": [text("A title")]})
}

fn mark(columns: Option<u8>, new_page: bool) -> Value {
    json!({"type": "partStart", "attrs":
        {"kind": "appendix", "title": "", "newPage": new_page, "columns": columns}})
}

fn cite() -> Value {
    json!({"type": "paragraph", "content": [
        {"type": "citation", "attrs": {"items": [{"key": "a"}], "keys": ["a"]}}]})
}

fn doc(content: Vec<Value>) -> Value {
    json!({"type": "doc", "content": content})
}

/// The text of each page, and its columns: 2 when a line starts right of the
/// middle, 0 on a page without text.
fn pages(name: &str, doc: &Value, layout: &Layout) -> Vec<(u8, String)> {
    let dir = std::env::temp_dir().join(format!("scrift-columns-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("refs.bib"),
        "@article{a, author={Hansen, Ida}, title={On cohorts}, journal={J}, year={2020}}",
    )
    .unwrap();
    let mut out = vec![];
    // The page markers of the preview must not change the pages.
    for markers in [false, true] {
        let options = convert::Options {
            lang: "en".into(),
            bibliography: Some(convert::Bibliography {
                file: "refs.bib".into(),
                style: "vancouver".into(),
                keys: ["a".to_string()].into(),
            }),
            layout: layout.clone(),
            markers,
        };
        let source = template::document(&convert::to_typst_with(doc, &options), layout, "en");
        let compiled = Engine::new(&dir)
            .compile(&source)
            .unwrap_or_else(|p| panic!("{name}: {:?}\n{source}", p[0].message));
        let found: Vec<(u8, String)> = compiled
            .document
            .pages()
            .iter()
            .map(|page| {
                let mut lines = vec![];
                collect(&page.frame, 0.0, &mut lines);
                let middle = page.frame.width().to_pt() / 2.0;
                let columns = match lines.iter().any(|(x, _)| *x > middle && *x < middle + 20.0) {
                    _ if lines.is_empty() => 0,
                    true => 2,
                    false => 1,
                };
                (columns, lines.into_iter().map(|(_, t)| t).collect())
            })
            .collect();
        if markers {
            assert_eq!(out, found, "{name}: with markers");
        }
        out = found;
    }
    let _ = std::fs::remove_dir_all(dir);
    out
}

/// Text (without page numbers) and where it starts.
fn collect(frame: &typst::layout::Frame, x: f64, out: &mut Vec<(f64, String)>) {
    for (at, item) in frame.items() {
        let x = x + at.x.to_pt();
        match item {
            typst::layout::FrameItem::Group(g) => collect(&g.frame, x, out),
            typst::layout::FrameItem::Text(t) if !t.text.chars().all(|c| c.is_ascii_digit()) => {
                out.push((x, t.text.replace("\u{a0}", " ").to_string()));
            }
            _ => {}
        }
    }
}

fn columns(pages: &[(u8, String)]) -> Vec<u8> {
    pages.iter().map(|p| p.0).collect()
}

fn journal() -> Layout {
    Layout::preset("journal")
}

#[test]
fn a_two_column_report_with_one_column_appendices() {
    let d = doc(vec![
        title(),
        h1("Introduction", None),
        long("intro"),
        mark(Some(1), true),
        h1("Tables", None),
        short("tables"),
        h1("Questionnaire", None),
        short("last"),
    ]);
    let p = pages("appendix", &d, &journal());
    let at = p.iter().position(|p| p.1.contains("Tables")).unwrap();
    assert!(
        columns(&p[..at]).iter().all(|c| *c == 2),
        "{:?}",
        columns(&p)
    );
    assert!(
        columns(&p[at..]).iter().all(|c| *c == 1),
        "{:?}",
        columns(&p)
    );
    // The second appendix goes on under the first.
    assert!(p.last().unwrap().1.contains("Questionnaire"));
    assert!(p.last().unwrap().1.contains("tables"));
}

#[test]
fn one_section_and_back_without_blank_pages() {
    for new_chapter_page in [false, true] {
        let mut l = journal();
        l.columns = 1;
        l.chapter_new_page = new_chapter_page;
        let d = doc(vec![
            title(),
            h1("One", Some(2)),
            long("one"),
            json!({"type": "pageBreak"}),
            h1("Two", None),
            short("two"),
        ]);
        let p = pages("back", &d, &l);
        // With chapters on new pages the title is alone on the first page.
        let expected: &[u8] = if new_chapter_page {
            &[1, 2, 1]
        } else {
            &[2, 1]
        };
        assert_eq!(columns(&p), expected, "{p:?}");
        assert!(p[0].1.contains("A title") && p.last().unwrap().1.contains("Two"));
    }
}

#[test]
fn title_page_front_page_and_landscape_table() {
    let mut l = journal();
    l.title_page = true;
    let d = doc(vec![
        title(),
        h1("One", Some(1)),
        short("one"),
        mark(None, true),
        long("app"),
    ]);
    assert_eq!(columns(&pages("titlepage", &d, &l)), [1, 1, 2]);

    let front = json!({"type": "frontPage", "attrs": {"template": "classic", "title": "Front"}});
    let table = json!({"type": "tableFigure", "attrs": {"landscape": "yes"}, "content": [
        {"type": "table", "content": [{"type": "tableRow", "content": [
            {"type": "tableCell", "content": [short("cell")]}]}]}]});
    let d = doc(vec![
        front,
        h1("One", None),
        table,
        h1("Two", Some(1)),
        short("two"),
    ]);
    let p = pages("front", &d, &journal());
    // The front page, then no page without text.
    assert!(columns(&p)[1..].iter().all(|c| *c > 0), "{p:?}");
    assert!(p.last().unwrap().1.contains("two"));
    assert_eq!(p.len(), 4, "{p:?}");
}

#[test]
fn the_reference_list_follows_the_document() {
    // Added at the end, before the appendices, or placed by hand.
    let list = json!({"type": "bibliography"});
    for (name, blocks) in [
        ("end", vec![h1("One", Some(1)), cite()]),
        (
            "mark",
            vec![
                h1("One", Some(1)),
                cite(),
                mark(Some(1), true),
                short("app"),
            ],
        ),
        ("placed", vec![h1("One", Some(1)), cite(), list]),
    ] {
        let p = pages(name, &doc(blocks.clone()), &journal());
        assert_eq!(p.len(), if name == "mark" { 3 } else { 2 }, "{name}: {p:?}");
        assert!(p[1].1.contains("On cohorts"), "{name}: {p:?}");
        let source = convert::to_typst_with(
            &doc(blocks),
            &convert::Options {
                bibliography: Some(convert::Bibliography {
                    file: "refs.bib".into(),
                    style: "vancouver".into(),
                    keys: ["a".to_string()].into(),
                }),
                layout: journal(),
                ..Default::default()
            },
        );
        let list = source.find("#bibliography(").unwrap();
        let last = source[..list].rfind("#set page(columns: ").unwrap();
        assert!(
            source[last..].starts_with("#set page(columns: 2)"),
            "{name}"
        );
    }
}

#[test]
fn wide_tables_span_only_where_there_are_columns() {
    let table = json!({"type": "tableFigure", "attrs": {"width": "span"}, "content": [
        {"type": "tableCaption", "content": [text("Wide")]},
        {"type": "table", "content": [{"type": "tableRow", "content": [
            {"type": "tableCell", "content": [short("cell")]}]}]}]});
    let options = convert::Options {
        layout: journal(),
        ..Default::default()
    };
    let source = |c| convert::to_typst_with(&doc(vec![h1("One", c), table.clone()]), &options);
    assert!(source(None).contains("scope: \"parent\""));
    assert!(!source(Some(1)).contains("scope: \"parent\""));
}

#[test]
fn a_document_without_own_columns_is_written_as_before() {
    let d = doc(vec![
        title(),
        h1("One", None),
        mark(None, false),
        h1("Two", None),
    ]);
    let options = convert::Options {
        layout: journal(),
        ..Default::default()
    };
    assert!(!convert::to_typst_with(&d, &options).contains("#set page("));
}

#[test]
fn the_word_copy_has_a_section_for_each_change() {
    let mut l = journal();
    l.plain_first_page = true;
    let d = doc(vec![
        h1("One", None),
        json!({"type": "pageBreak"}),
        mark(Some(1), true),
        h1("Two", None),
    ]);
    let options = docx::WordOptions {
        lang: "en",
        layout: &l,
        bibliography: None,
        title: "Test",
        comments: &[],
    };
    let bytes = docx::export(&d, std::path::Path::new("."), &options, &mut |_, _| {
        Ok((vec![1], 1, 1))
    })
    .unwrap();
    let mut xml = String::new();
    zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .unwrap()
        .by_name("word/document.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    let sections: Vec<&str> = xml.split("<w:sectPr>").skip(1).collect();
    assert_eq!(sections.len(), 2);
    assert!(sections[0].contains(r#"<w:cols w:num="2""#) && sections[0].contains("<w:titlePg/>"));
    let last = sections[1].split("</w:sectPr>").next().unwrap();
    assert!(!last.contains("w:titlePg"), "{last}");
    // The section break is the only page break.
    assert!(
        !xml.contains(r#"w:type="page""#) && !xml.contains("w:pageBreakBefore"),
        "{xml}"
    );
    assert!(xml.find("One").unwrap() < xml.find("<w:sectPr>").unwrap());
}
