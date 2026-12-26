//! The converter must turn any text into Typst that compiles and shows the
//! text as typed.

use scrift_core::{Engine, convert, template};
use serde_json::json;

/// Text that would break a naive conversion.
pub const NASTY: &[&str] = &[
    "Costs were $5 and $10 (total: 15$).",
    "Email me at someone@example.com or #hashtag",
    "Use *stars* and _underscores_ and `backticks`",
    "Brackets [like this] and <angles> and ~tilde",
    "A path C:\\Users\\data\\file.csv and a URL https://example.com/a//b",
    "/* not a comment */ and // not a comment either",
    "= not a heading",
    "- not a list",
    "+ not a numbered list",
    "/ not a term: list",
    "2021. The year of the study",
    "Semicolons; parentheses (a) [b]; dots...",
    "Danish: æøå ÆØÅ, Greek: α β γ, ≤ ≥ ± ×",
    "Quotes \"double\" and 'single' and -- dashes --- here",
];

fn compile(doc: &serde_json::Value) -> Result<(), String> {
    let dir = std::env::temp_dir().join("scrift-convert-test");
    std::fs::create_dir_all(&dir).unwrap();
    let mut engine = Engine::new(&dir);
    let source = template::paper(&convert::to_typst(doc));
    engine.compile(&source).map(|_| ()).map_err(|p| {
        format!(
            "{:?}\n--- source ---\n{}",
            p.iter().map(|p| &p.message).collect::<Vec<_>>(),
            source
        )
    })
}

fn para(text: &str) -> serde_json::Value {
    json!({"type": "paragraph", "content": [{"type": "text", "text": text}]})
}

#[test]
fn nasty_text_compiles_in_every_position() {
    for text in NASTY {
        let marked =
            json!({"type": "text", "text": text, "marks": [{"type": "bold"}, {"type": "italic"}]});
        let doc = json!({"type": "doc", "content": [
            {"type": "title", "content": [{"type": "text", "text": text}]},
            {"type": "heading", "attrs": {"level": 2}, "content": [{"type": "text", "text": text}]},
            para(text),
            {"type": "paragraph", "content": [marked, {"type": "text", "text": text}]},
            {"type": "bulletList", "content": [{"type": "listItem", "content": [para(text)]}]},
            {"type": "orderedList", "content": [{"type": "listItem", "content": [para(text), para(text)]}]},
            {"type": "blockquote", "content": [para(text)]},
        ]});
        compile(&doc).unwrap_or_else(|e| panic!("failed for {text:?}: {e}"));
    }
}

#[test]
fn formatting_inside_words_and_before_punctuation() {
    let doc = json!({"type": "doc", "content": [{"type": "paragraph", "content": [
        {"type": "text", "text": "un"},
        {"type": "text", "text": "bold", "marks": [{"type": "bold"}]},
        {"type": "text", "text": "ed(1) and "},
        {"type": "text", "text": "x", "marks": [{"type": "italic"}]},
        {"type": "text", "text": ".field and H"},
        {"type": "text", "text": "2", "marks": [{"type": "subscript"}]},
        {"type": "text", "text": "O, m"},
        {"type": "text", "text": "2", "marks": [{"type": "superscript"}]},
        {"type": "hardBreak"},
        {"type": "text", "text": "code: a*b", "marks": [{"type": "code"}]},
        {"type": "text", "text": "[after]"},
    ]}]});
    compile(&doc).unwrap();
}

#[test]
fn nested_lists_and_empty_paragraphs() {
    let doc = json!({"type": "doc", "content": [
        {"type": "paragraph"},
        {"type": "bulletList", "content": [{"type": "listItem", "content": [
            para("outer"),
            {"type": "orderedList", "content": [{"type": "listItem", "content": [para("inner")]}]}
        ]}]},
        {"type": "pageBreak"},
        {"type": "typstBlock", "content": [{"type": "text", "text": "$ a^2 + b^2 = c^2 $"}]},
    ]});
    compile(&doc).unwrap();
}

#[test]
fn word_count_counts_words() {
    let doc = json!({"type": "doc", "content": [para("one two  three"), para("four")]});
    assert_eq!(convert::word_count(&doc), 4);
}

fn cell(kind: &str, text: &str, attrs: serde_json::Value) -> serde_json::Value {
    json!({"type": kind, "attrs": attrs, "content": [para(text)]})
}

fn table_doc(style: &str, caption: &str, extra: serde_json::Value) -> serde_json::Value {
    let mut attrs = json!({"style": style, "placement": "here", "captionPosition": "above", "label": "tab:one"});
    for (k, v) in extra.as_object().unwrap() {
        attrs[k] = v.clone();
    }
    json!({"type": "doc", "content": [
        {"type": "tableFigure", "attrs": attrs, "content": [
            {"type": "table", "content": [
                {"type": "tableRow", "content": [
                    cell("tableHeader", "Characteristic", json!({"rowspan": 2})),
                    cell("tableHeader", "Exposed", json!({"colspan": 2, "align": "center"})),
                ]},
                {"type": "tableRow", "content": [
                    cell("tableHeader", "n", json!({"align": "right"})),
                    cell("tableHeader", "%", json!({"align": "right"})),
                ]},
                {"type": "tableRow", "content": [
                    cell("tableCell", "Women", json!({"background": "#4e433b"})),
                    cell("tableCell", "1,234", json!({"align": "right", "colwidth": [80]})),
                    cell("tableCell", "52.1 $ # [x]", json!({"align": "right"})),
                ]},
            ]},
            {"type": "tableCaption", "content": [{"type": "text", "text": caption}]},
        ]},
        para("See the table."),
    ]})
}

#[test]
fn tables_compile_in_every_style() {
    for style in ["booktabs", "grid", "striped"] {
        for extra in [
            json!({}),
            json!({"fontSize": "small", "width": "full", "placement": "top", "captionPosition": "below"}),
            json!({"fontSize": "9", "width": "75", "headerFill": "#1f3a5f", "stripeFill": "#e3f2fd", "borderColor": "#7a1f1f", "padding": "tall"}),
            json!({"fontSize": "nonsense", "width": "500", "headerFill": "red\") evil", "padding": "x"}),
        ] {
            compile(&table_doc(style, "Baseline characteristics", extra.clone()))
                .unwrap_or_else(|e| panic!("{style} {extra}: {e}"));
        }
        // No caption: an unnumbered table.
        compile(&table_doc(style, "", json!({}))).unwrap();
    }
}

#[test]
fn danish_document_compiles() {
    let dir = std::env::temp_dir().join("scrift-convert-test");
    std::fs::create_dir_all(&dir).unwrap();
    let mut engine = Engine::new(&dir);
    let doc = table_doc("booktabs", "Baseline", json!({}));
    let source = template::paper_in(&convert::to_typst(&doc), "da");
    assert!(engine.compile(&source).is_ok());
}

const BIB: &str = r#"
@article{smith2020,
  title = {Incidence of diabetes in {Denmark}},
  author = {Smith, Anna and Jensen, Lars},
  year = {2020},
  journal = {Clinical Epidemiology}
}
@book{rothman2008,
  title = {Modern Epidemiology},
  author = {Rothman, Kenneth J. and Greenland, Sander},
  year = {2008},
  publisher = {Lippincott}
}"#;

fn compile_with(
    doc: &serde_json::Value,
    style: &str,
    lang: &str,
) -> Result<scrift_core::Compiled, String> {
    compile_in(doc, style, lang, &scrift_core::layout::Layout::default())
}

fn compile_in(
    doc: &serde_json::Value,
    style: &str,
    lang: &str,
    layout: &scrift_core::layout::Layout,
) -> Result<scrift_core::Compiled, String> {
    let dir = std::env::temp_dir().join("scrift-cite-test");
    std::fs::create_dir_all(&dir).unwrap();
    // Tests run at the same time: write the shared file whole (to a file of
    // our own, then renamed), so no test ever reads it half written.
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let tmp = dir.join(format!(
        "references-{}-{}.tmp",
        std::process::id(),
        N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    std::fs::write(&tmp, BIB).unwrap();
    std::fs::rename(&tmp, dir.join("references.bib")).unwrap();
    let keys = scrift_core::bib::parse(BIB)
        .unwrap()
        .into_iter()
        .map(|e| e.key)
        .collect();
    let options = convert::Options {
        lang: lang.into(),
        bibliography: Some(convert::Bibliography {
            file: "references.bib".into(),
            style: style.into(),
            keys,
        }),
        layout: layout.clone(),
        markers: true,
    };
    let source = template::document(&convert::to_typst_with(doc, &options), layout, lang);
    let mut engine = Engine::new(&dir);
    engine.compile(&source).map_err(|p| {
        format!(
            "{:?}\n{source}",
            p.iter().map(|p| &p.message).collect::<Vec<_>>()
        )
    })
}

fn text_of(compiled: &scrift_core::Compiled) -> String {
    let dir = std::env::temp_dir().join("scrift-cite-test");
    // A file of its own: tests run at the same time.
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let pdf = dir.join(format!("out-{}-{n}.pdf", std::process::id()));
    Engine::export_pdf(compiled, &pdf).unwrap();
    let out = std::process::Command::new("pdftotext")
        .arg(&pdf)
        .arg("-")
        .output();
    let out = out.expect(
        "pdftotext is needed to read the PDFs these tests make (poppler-utils on Linux, poppler on a Mac)",
    );
    String::from_utf8_lossy(&out.stdout).to_string()
}

#[test]
fn citations_crossrefs_and_outline() {
    // Simpler, fully converter-driven document for the assertions.
    let doc = json!({"type": "doc", "content": [
        {"type": "tableOfContents", "attrs": {"depth": 2}},
        {"type": "heading", "attrs": {"level": 1, "label": "sec:intro"}, "content": [{"type": "text", "text": "Introduction"}]},
        {"type": "heading", "attrs": {"level": 1, "label": "sec:methods"}, "content": [{"type": "text", "text": "Methods"}]},
        {"type": "paragraph", "content": [
            {"type": "text", "text": "Cited "},
            {"type": "citation", "attrs": {"keys": ["smith2020", "rothman2008"]}},
            {"type": "text", "text": " and "},
            {"type": "citation", "attrs": {"keys": ["rothman2008"], "supplement": "p. 12"}},
            {"type": "text", "text": ". See "},
            {"type": "crossRef", "attrs": {"target": "tab:one"}},
            {"type": "text", "text": " in "},
            {"type": "crossRef", "attrs": {"target": "sec:methods"}},
            {"type": "text", "text": ", not "},
            {"type": "crossRef", "attrs": {"target": "fig:deleted"}},
            {"type": "text", "text": ". Missing "},
            {"type": "citation", "attrs": {"keys": ["notInBib"]}},
            {"type": "text", "text": "."},
        ]},
        {"type": "tableFigure", "attrs": {"label": "tab:zero"}, "content": [
            {"type": "table", "content": [{"type": "tableRow", "content": [{"type": "tableCell", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "a"}]}]}]}]},
            {"type": "tableCaption", "content": [{"type": "text", "text": "First table"}]},
        ]},
        {"type": "tableFigure", "attrs": {"label": "tab:one"}, "content": [
            {"type": "table", "content": [{"type": "tableRow", "content": [{"type": "tableCell", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "b"}]}]}]}]},
            {"type": "tableCaption", "content": [{"type": "text", "text": "Second table"}]},
        ]},
        // A copy with the same label must not break the document.
        {"type": "tableFigure", "attrs": {"label": "tab:one"}, "content": [
            {"type": "table", "content": [{"type": "tableRow", "content": [{"type": "tableCell", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "c"}]}]}]}]},
            {"type": "tableCaption", "content": [{"type": "text", "text": "Copied table"}]},
        ]},
        {"type": "listOfTables"},
    ]});

    let compiled = compile_with(&doc, "elsevier-vancouver", "en").unwrap();
    let text = text_of(&compiled);
    if text.is_empty() {
        return; // pdftotext not installed: compiling was the test
    }
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains("Cited [1,2] and [2]"), "{flat}");
    assert!(flat.contains("Smith A, Jensen L"), "{flat}");
    assert!(flat.contains("See Table 2 in Section 2"), "{flat}");
    assert!(flat.contains("not ??"), "{flat}");
    assert!(flat.contains("[?notInBib]"), "{flat}");
    assert!(flat.contains("References"), "{flat}");
    assert!(flat.contains("Modern Epidemiology"), "{flat}");
    assert!(flat.contains("Contents"), "{flat}");
    assert!(flat.contains("List of Tables"), "{flat}");

    // Author–year style and Danish.
    let text = text_of(&compile_with(&doc, "apa", "da").unwrap());
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains("Rothman & Greenland, 2008, p. 12"), "{flat}");
    assert!(
        flat.contains("Litteratur") && flat.contains("Tabel 2") && flat.contains("Afsnit 2"),
        "{flat}"
    );
}

#[test]
fn nothing_cited_means_no_bibliography_and_no_error() {
    let doc = json!({"type": "doc", "content": [
        {"type": "paragraph", "content": [{"type": "text", "text": "No citations."}]},
        {"type": "bibliography"},
    ]});
    compile_with(&doc, "elsevier-vancouver", "en").unwrap();
    // Without any linked bibliography, citations still compile.
    let doc = json!({"type": "doc", "content": [
        {"type": "paragraph", "content": [{"type": "citation", "attrs": {"keys": ["smith2020"]}}]},
    ]});
    compile(&doc).unwrap();
}

#[test]
fn every_design_typesets_citations_lists_and_references() {
    use scrift_core::layout::{DESIGNS, Layout};
    let doc = json!({"type": "doc", "content": [
        {"type": "title", "content": [{"type": "text", "text": "A study"}]},
        {"type": "tableOfContents", "attrs": {"depth": 3}},
        {"type": "heading", "attrs": {"level": 1, "label": "sec:a"}, "content": [{"type": "text", "text": "Intro"}]},
        {"type": "heading", "attrs": {"level": 4, "label": "sec:deep"}, "content": [{"type": "text", "text": "Deep"}]},
        {"type": "paragraph", "content": [
            {"type": "citation", "attrs": {"keys": ["smith2020"]}},
            {"type": "text", "text": " see "},
            {"type": "crossRef", "attrs": {"target": "sec:a"}},
            {"type": "text", "text": " and "},
            {"type": "crossRef", "attrs": {"target": "sec:deep"}}
        ]},
        {"type": "bulletList", "attrs": {"marker": "square"}, "content": [{"type": "listItem", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "one"}]}]}]},
        {"type": "orderedList", "attrs": {"numbering": "i."}, "content": [{"type": "listItem", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "two"}]}]}]}
    ]});
    for design in DESIGNS {
        let mut layout = Layout::preset(design);
        layout.references.hanging_indent = true;
        layout.references.title = "Works cited".into();
        layout.contents.page_numbers = "inline".into();
        let compiled =
            compile_in(&doc, "apa", "en", &layout).unwrap_or_else(|e| panic!("{design}: {e}"));
        let text = text_of(&compiled);
        assert!(
            text.contains("Works cited"),
            "{design}: custom reference list title"
        );
        assert!(text.contains("▪"), "{design}: chosen bullet");
        assert!(text.contains("i."), "{design}: chosen numbering");
        // Heading 4 is unnumbered in every preset, so it is referred to by name.
        assert!(
            text.contains("“Deep”"),
            "{design}: unnumbered heading by name"
        );
    }
    // With no numbering at all, every heading reference becomes its name.
    let none = Layout {
        numbering: "none".into(),
        ..Layout::default()
    };
    let text = text_of(&compile_in(&doc, "apa", "en", &none).unwrap());
    assert!(text.contains("“Intro”"));
}

#[test]
fn styles_and_paragraph_settings_compile() {
    use scrift_core::layout::{DESIGNS, Layout, Look};
    let p = |attrs: serde_json::Value, t: &str| json!({"type": "paragraph", "attrs": attrs, "content": [{"type": "text", "text": t}]});
    let doc = json!({"type": "doc", "content": [
        {"type": "title", "content": [{"type": "text", "text": "Styled title"}]},
        {"type": "heading", "attrs": {"level": 1, "textAlign": "center"}, "content": [{"type": "text", "text": "Centred heading"}]},
        p(json!({"textAlign": "center"}), "Centred paragraph"),
        p(json!({"textAlign": "right", "lineHeight": 2}), "Right, double spaced"),
        p(json!({"spaceBefore": 24, "spaceAfter": 6, "indent": false}), "Spaced, no indent [x] #y"),
        p(json!({"textAlign": "justify", "lineHeight": "bad"}), "Justified"),
        p(json!({"indent": true}), "Indented by Tab"),
        {"type": "blockquote", "content": [para("A quote")]},
        {"type": "paragraph", "content": [{"type": "text", "text": "Note"}, {"type": "footnote", "attrs": {"text": "Footnote text"}}]},
        {"type": "paragraph", "content": [{"type": "text", "text": "Cite "}, {"type": "citation", "attrs": {"keys": ["rothman2008"]}}]},
        {"type": "bibliography"}
    ]});
    let look = Look {
        font: Some("Fira Sans".into()),
        size: Some(13.0),
        color: Some("#225588".into()),
        bold: Some(true),
        italic: Some(true),
        small_caps: Some(true),
        align: Some("right".into()),
        above: Some(10.0),
        below: Some(8.0),
        indent: Some(0.0),
        leading: Some(1.5),
    };
    for design in DESIGNS {
        let mut layout = Layout::preset(design);
        let st = &mut layout.styles;
        st.body = Look {
            align: Some("left".into()),
            indent: Some(0.0),
            color: Some("#333333".into()),
            ..Default::default()
        };
        st.title = look.clone();
        st.headings = vec![
            look.clone(),
            Look::default(),
            Look {
                color: Some("not a colour\")".into()),
                ..Default::default()
            },
        ];
        st.quote = look.clone();
        st.caption = Look {
            align: Some("left".into()),
            ..look.clone()
        };
        st.footnote = look.clone();
        st.references = look.clone();
        st.table = look.clone();
        let compiled =
            compile_in(&doc, "apa", "en", &layout).unwrap_or_else(|e| panic!("{design}: {e}"));
        let text = text_of(&compiled);
        for t in [
            "Styled title",
            "Centred heading",
            "Right, double spaced",
            "Spaced, no indent [x] #y",
            "A quote",
            "Footnote text",
        ] {
            assert!(text.contains(t), "{design}: {t} missing in\n{text}");
        }
    }
    // The editor's defaults: every style filled in.
    let resolved = Layout::default().resolved_styles();
    assert_eq!(resolved.len(), 11);
    assert_eq!(Layout::default().style("heading1").size, 14.0);
}

#[test]
fn block_positions_follow_pages() {
    let doc = json!({"type": "doc", "content": [
        {"type": "title", "content": [{"type": "text", "text": "T"}]},
        para("first"),
        {"type": "pageBreak"},
        {"type": "heading", "attrs": {"level": 1}, "content": [{"type": "text", "text": "Second page"}]},
        para("on page two")
    ]});
    for title_page in [false, true] {
        let layout = scrift_core::layout::Layout {
            title_page,
            ..Default::default()
        };
        let compiled = compile_in(&doc, "apa", "en", &layout).unwrap();
        let pos = scrift_core::block_positions(&compiled);
        let page = |i: usize| pos.iter().find(|p| p.0 == i).map(|p| p.1);
        assert_eq!(page(0), Some(1), "{pos:?}");
        assert_eq!(page(3), Some(2), "{pos:?}");
        assert_eq!(page(4), Some(2), "{pos:?}");
        assert!(pos.iter().all(|p| (0.0..=1.0).contains(&p.2)));
    }
}

#[test]
fn header_and_footer_fields_compile() {
    // Also kept as header.pdf for a look.
    use scrift_core::layout::{Layout, PAGE_NUMBER_PLACES};
    let doc = json!({"type": "doc", "content": [
        {"type": "title", "content": [{"type": "text", "text": "My title"}]},
        {"type": "heading", "attrs": {"level": 1}, "content": [{"type": "text", "text": "Chapter one"}]},
        para("text"), {"type": "pageBreak"}, para("more")
    ]});
    for place in PAGE_NUMBER_PLACES {
        let layout = Layout {
            header: vec![
                "{title}".into(),
                "{section}".into(),
                "{date} #x [y] $z".into(),
            ],
            footer: vec![
                "Left {page}/{pages}".into(),
                String::new(),
                "{unknown}".into(),
            ],
            page_numbers: place.into(),
            mirror_even: true,
            plain_first_page: place == "top-left",
            ..Layout::default()
        };
        let compiled =
            compile_in(&doc, "apa", "en", &layout).unwrap_or_else(|e| panic!("{place}: {e}"));
        let text = text_of(&compiled);
        assert!(
            text.contains("Chapter one") && text.contains("Left 2/2") && text.contains("#x [y] $z"),
            "{place}: {text}"
        );
        if place == "bottom-center" {
            Engine::export_pdf(&compiled, &std::env::temp_dir().join("header.pdf")).unwrap();
        }
    }
}

#[test]
fn every_table_design_setting_compiles() {
    let cell = |kind: &str, text: &str, attrs: serde_json::Value| json!({"type": kind, "attrs": attrs, "content": [{"type": "paragraph", "content": [{"type": "text", "text": text}]}]});
    let wide = "Mortality rate in 100,000 person-years (95% CI) [x] #y $z$ *bold*";
    let table = |attrs: serde_json::Value| {
        let mut rows = vec![
            json!({"type": "tableRow", "content": [
            cell("tableHeader", "Group", json!({"rowspan": 2})),
            cell("tableHeader", "Cases", json!({"colspan": 2})),
            cell("tableHeader", wide, json!({}))]}),
            json!({"type": "tableRow", "content": [
            cell("tableHeader", "n", json!({})), cell("tableHeader", "%", json!({})), cell("tableHeader", "HR", json!({}))]}),
        ];
        for i in 0..6 {
            rows.push(json!({"type": "tableRow", "attrs": {"lineBelow": if i == 2 { "0.8" } else { "" }}, "content": [
                cell("tableCell", "0 h (ref) a long label that wraps", json!({})),
                cell("tableCell", "10000", json!({})),
                cell("tableCell", "47.4%", json!({})),
                cell("tableCell", "0.84 (0.40-1.78) 0.99 (0.47-2.10) 1.23 (0.01-9.99)", json!({}))]}));
        }
        json!({"type": "tableFigure", "attrs": attrs, "content": [
            {"type": "table", "content": rows},
            {"type": "tableCaption", "content": [{"type": "text", "text": "Results"}]}]})
    };
    let looks = [
        json!({}),
        json!({"style": "grid", "width": "full"}),
        json!({"style": "striped", "width": "75", "headerFill": "#1f3a5f", "numbers": "right", "headerBold": "yes", "headerItalic": "yes", "headerAlign": "center", "headerSize": "12", "firstColBold": "yes"}),
        json!({"width": "full", "fontSize": "14", "padding": "1,2", "valign": "bottom", "hyphenate": "yes"}),
        json!({"width": "full", "fontSize": "14", "shrink": "no"}),
        json!({"topRule": "2", "headRule": "0", "bottomRule": "0.3", "rowLines": "0.3", "colLines": "1.2", "frame": "0.8", "borderColor": "#7a1f1f"}),
        json!({"colWidths": "3cm,auto,20%,1fr|0,0,0,0", "width": "full"}),
        json!({"colWidths": "40cm,40cm,auto,auto|0,0,0,0"}),
        json!({"colWidths": "nonsense|0,0,0,0", "width": "span"}),
        json!({"landscape": "yes", "breakable": "yes", "repeatHeader": "no", "notes": "HR: hazard ratio.\n* p < 0.05 [x] #y", "font": "Source Sans 3\")"}),
        json!({"breakable": "yes", "placement": "top", "captionPosition": "below", "notes": "Note"}),
    ];
    for columns in [1, 2] {
        let layout = scrift_core::layout::Layout {
            columns,
            ..Default::default()
        };
        for look in &looks {
            let doc = json!({"type": "doc", "content": [para("Before"), table(look.clone()), para("After")]});
            let compiled = compile_in(&doc, "apa", "en", &layout)
                .unwrap_or_else(|e| panic!("{look} in {columns} columns: {e}"));
            // A font that isn't installed only warns (the name is kept safe).
            let warnings: Vec<_> = compiled
                .warnings
                .iter()
                .map(|w| &w.message)
                .filter(|m| !m.starts_with("unknown font family"))
                .collect();
            assert!(warnings.is_empty(), "{look}: {warnings:?}");
            let text = text_of(&compiled);
            assert!(text.contains("Results") && text.contains("10000"), "{look}");
        }
    }
}

#[test]
fn documents_export_as_pdf_a() {
    let doc = json!({"type": "doc", "content": [
        {"type": "title", "content": [{"type": "text", "text": "Archived thesis"}]},
        {"type": "heading", "attrs": {"level": 1}, "content": [{"type": "text", "text": "Introduction"}]},
        para("Text with æøå and an equation."),
        {"type": "mathBlock", "attrs": {"latex": "sum_(i=1)^n x_i", "numbered": true}},
        {"type": "tableFigure", "attrs": {"style": "striped", "headerFill": "#1f3a5f"}, "content": [
            {"type": "table", "content": [
                {"type": "tableRow", "content": [{"type": "tableHeader", "content": [para("A")]}, {"type": "tableHeader", "content": [para("B")]}]},
                {"type": "tableRow", "content": [{"type": "tableCell", "content": [para("1")]}, {"type": "tableCell", "content": [para("2")]}]}
            ]},
            {"type": "tableCaption", "content": [{"type": "text", "text": "A table"}]}
        ]}
    ]});
    let layout = scrift_core::layout::Layout::default();
    let compiled = compile_in(&doc, "apa", "en", &layout).unwrap();
    let pdf = Engine::pdf_bytes_as(&compiled, true)
        .unwrap_or_else(|p| panic!("{:?}", p.iter().map(|p| &p.message).collect::<Vec<_>>()));
    let text = String::from_utf8_lossy(&pdf);
    assert!(
        text.contains("pdfaid:part") && text.contains("pdfaid:conformance"),
        "PDF/A metadata"
    );
    // The ordinary PDF is not marked as PDF/A.
    let plain = Engine::pdf_bytes_as(&compiled, false).unwrap();
    assert!(!String::from_utf8_lossy(&plain).contains("pdfaid:part"));

    // A PDF figure (as R or Stata make them) inside a PDF/A.
    let dir = std::env::temp_dir().join("scrift-cite-test");
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    std::fs::write(dir.join("assets/pdfa-figure.pdf"), &plain).unwrap();
    let with_figure = json!({"type": "doc", "content": [
        para("A figure:"),
        {"type": "figure", "attrs": {"src": "assets/pdfa-figure.pdf", "width": "60%"}, "content": [{"type": "text", "text": "From R"}]}
    ]});
    // Directly, PDF/A can't hold the PDF figure; export_pdfa turns it into
    // a vector SVG first.
    let compiled = compile_in(&with_figure, "apa", "en", &layout).unwrap();
    assert!(Engine::pdf_bytes_as(&compiled, true).is_err());
    let options = convert::Options {
        lang: "en".into(),
        layout: layout.clone(),
        ..Default::default()
    };
    let source = template::document(
        &convert::to_typst_with(&with_figure, &options),
        &layout,
        "en",
    );
    let mut engine = Engine::new(&dir);
    let out = dir.join(format!("pdfa-{}.pdf", std::process::id()));
    engine
        .export_pdfa(&source, &out)
        .expect("PDF/A with a PDF figure");
    let bytes = std::fs::read(&out).unwrap();
    assert!(String::from_utf8_lossy(&bytes).contains("pdfaid:part"));
    // The figure stays vector: no picture (raster image) in the file.
    if let Ok(list) = std::process::Command::new("pdfimages")
        .arg("-list")
        .arg(&out)
        .output()
    {
        let rows = String::from_utf8_lossy(&list.stdout).lines().count();
        assert_eq!(
            rows, 2,
            "only the header of pdfimages' list: no raster images"
        );
    }
}

#[test]
fn drawings_typeset_as_figures() {
    let box_ = |id: &str, x: i32, y: i32, text: &str| json!({"id": id, "kind": "box", "x": x, "y": y, "w": 170, "h": 44, "text": text});
    let drawing = json!({"w": 420, "h": 260, "shapes": [
        box_("a", 20, 10, "Assessed for eligibility\n(n = 12 400)"),
        box_("b", 230, 70, "Excluded (n = 400)\n• Missing data [x] #y $z$ *b*"),
        box_("c", 20, 130, "Included (n = 12 000)"),
        {"id": "d", "kind": "ellipse", "x": 20, "y": 200, "w": 170, "h": 40, "text": "Analysed", "fill": "#eef3fb", "bold": true},
        {"id": "e", "kind": "diamond", "x": 240, "y": 170, "w": 120, "h": 70, "text": "Follow-up?", "dash": true},
        {"id": "f", "kind": "text", "x": 240, "y": 10, "w": 160, "h": 30, "text": "Note: \"quoted\" ] ) }", "align": "left", "italic": true}
    ], "links": [
        {"from": "a", "to": "c", "pts": [[105, 54], [105, 130]], "head": "end"},
        {"pts": [[105, 92], [230, 92]], "head": "end", "text": "excluded"},
        {"from": "c", "to": "d", "pts": [[105, 174], [105, 200]], "head": "both", "dash": true, "line": 1.5}
    ]});
    let figure = |d: serde_json::Value, width: &str| {
        json!({"type": "figure", "attrs": {"src": "", "width": width, "drawing": d, "label": "fig:flow"},
        "content": [{"type": "text", "text": "Participant flow"}]})
    };
    for (d, width) in [
        (drawing.to_string().into(), "100%"),
        (drawing.clone(), "50%"),
        (
            json!({"w": 5000, "h": 10, "shapes": [], "links": []})
                .to_string()
                .into(),
            "span",
        ),
        (json!("not json at all"), "75%"),
    ] {
        let doc = json!({"type": "doc", "content": [figure(d, width), para("See the flow.")]});
        compile(&doc).unwrap_or_else(|e| panic!("{e}"));
    }
    let doc = json!({"type": "doc", "content": [figure(drawing.to_string().into(), "100%")]});
    let compiled = compile_with(&doc, "apa", "en").unwrap();
    let text = text_of(&compiled);
    assert!(text.contains("Assessed for eligibility"), "{text}");
    assert!(
        text.contains("#y $z$ *b*"),
        "typed text is shown as typed: {text}"
    );
    assert!(text.contains("Figure 1"), "{text}");

    // In Word the drawing becomes a picture, in the document's font.
    let dir = std::env::temp_dir().join("scrift-convert-test");
    std::fs::create_dir_all(&dir).unwrap();
    let mut engine = Engine::new(&dir);
    let layout = scrift_core::layout::Layout::default();
    let options = scrift_core::docx::WordOptions {
        lang: "en",
        layout: &layout,
        bibliography: None,
        title: "Test",
        comments: &[],
    };
    let mut asked = Vec::new();
    let mut raster = |src: &str, width: f64| {
        asked.push(src.to_string());
        engine.rasterize(src, width)
    };
    let bytes = scrift_core::docx::export(&doc, &dir, &options, &mut raster).expect("export");
    assert!(asked.iter().any(|s| s.starts_with("drawing:")));
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let names: Vec<String> = zip
        .file_names()
        .filter_map(|n| n.ok().map(|n| n.to_string()))
        .collect();
    let mut body = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("word/document.xml").unwrap(), &mut body)
        .unwrap();
    assert!(!body.contains("could not be converted"), "{body}");
    assert!(
        names.iter().any(|n| n.starts_with("word/media/")),
        "the drawing is a picture: {names:?}"
    );
}

#[test]
fn front_pages_typeset_and_reach_word() {
    for (id, _, _) in scrift_core::frontpage::TEMPLATES {
        let fields = json!({"kind": "Master's thesis", "title": "Sleep #and $heart$", "subtitle": "A cohort",
            "authors": "Ann Hansen\nBo Lund", "institution": "University\nFaculty", "supervisor": "Kim", "date": "1 June 2027",
            "note": "Characters: 120 000", "color": "#123456"});
        let front =
            json!({"type": "frontPage", "attrs": {"template": id, "fields": fields.to_string()}});
        // A page break straight after the front page must not leave an empty page.
        let doc = json!({"type": "doc", "content": [front, {"type": "pageBreak"},
            {"type": "heading", "attrs": {"level": 1}, "content": [{"type": "text", "text": "Introduction"}]}, para("Text.")]});
        let compiled = compile_with(&doc, "apa", "en").unwrap_or_else(|e| panic!("{id}: {e}"));
        let pages = compiled.document.pages().len();
        assert_eq!(pages, 2, "{id}");
        let text = text_of(&compiled);
        let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(line.contains("Sleep #and $heart$"), "{id}: {text}");
        assert!(text.contains("Supervisor") && text.contains("Kim"), "{id}");

        let dir = std::env::temp_dir().join("scrift-front-test");
        std::fs::create_dir_all(&dir).unwrap();
        let layout = scrift_core::layout::Layout::default();
        let options = scrift_core::docx::WordOptions {
            lang: "en",
            layout: &layout,
            bibliography: None,
            title: "T",
            comments: &[],
        };
        let mut raster = |_: &str, _: f64| Err("none".to_string());
        let bytes = scrift_core::docx::export(&doc, &dir, &options, &mut raster).expect("word");
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut body = String::new();
        std::io::Read::read_to_string(&mut zip.by_name("word/document.xml").unwrap(), &mut body)
            .unwrap();
        assert!(
            body.contains("Sleep #and $heart$") && body.contains("Ann Hansen"),
            "{id}"
        );
        assert!(body.contains("Supervisor: Kim"), "{id}");
        let breaks = body.matches(r#"w:type="page""#).count();
        assert!(breaks <= 1, "{id}: {breaks} page breaks");
    }
}

/// A long title, many details, a logo and a picture still make one page.
#[test]
fn full_front_pages_stay_on_one_page() {
    let dir = std::env::temp_dir().join("scrift-front-full");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("p.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="300"><rect width="400" height="300" fill="red"/></svg>"#,
    )
    .unwrap();
    let mut engine = Engine::new(&dir);
    for paper in ["a4", "us-letter", "iso-b5"] {
        for (id, _, _) in scrift_core::frontpage::TEMPLATES.iter().skip(5) {
            // Its text may well go on to the next page.
            if !scrift_core::frontpage::own_page(id) {
                continue;
            }
            let fields = json!({"kind": "Master's thesis",
                "title": "Sundhedsvidenskabelige registerundersøgelser: Associations between sleep duration, night shift work and incident cardiovascular disease among middle-aged adults in a nationwide setting",
                "subtitle": "A register-based cohort study with twenty years of follow-up and repeated measurements",
                "authors": "Ann Hansen (201912345)\nBo Lund (201954321)", "institution": "University\nFaculty of Health Sciences\nDepartment of Public Health",
                "supervisor": "Kim", "cosupervisor": "Lee\nMo", "date": "1 June 2027", "note": "30 ECTS\nCharacters: 120 000",
                "logo": "p.svg", "image": "p.svg", "imageSize": "large"});
            let doc = json!({"type": "doc", "content": [
                {"type": "frontPage", "attrs": {"template": id, "fields": fields.to_string()}}, para("Text.")]});
            let layout = scrift_core::layout::Layout {
                paper: paper.into(),
                ..Default::default()
            };
            let options = convert::Options {
                lang: "en".into(),
                bibliography: None,
                layout: layout.clone(),
                markers: false,
            };
            let source = template::document(&convert::to_typst_with(&doc, &options), &layout, "en");
            let compiled = engine
                .compile(&source)
                .unwrap_or_else(|e| panic!("{id}: {e:?}"));

            assert_eq!(compiled.document.pages().len(), 2, "{id} on {paper}");
        }
    }
}

#[test]
fn the_pdf_shows_tracked_changes_accepted() {
    let doc = json!({"type": "doc", "content": [{"type": "paragraph", "content": [
        {"type": "text", "text": "Kept "},
        {"type": "text", "text": "added ", "marks": [{"type": "insertion", "attrs": {"author": "A"}}]},
        {"type": "text", "text": "removed ", "marks": [{"type": "deletion", "attrs": {"author": "B"}}]},
        {"type": "text", "text": "end."}
    ]}]});
    let compiled = compile_with(&doc, "apa", "en").unwrap();
    let text = text_of(&compiled);
    assert!(text.contains("Kept added end."), "{text}");
    assert!(!text.contains("removed"));
}

#[test]
fn lists_follow_line_spacing_and_list_settings() {
    let item = |t: &str| json!({"type": "listItem", "content": [{"type": "paragraph", "attrs": {"lineHeight": 1.5}, "content": [{"type": "text", "text": t}]}]});
    let doc = json!({"type": "doc", "content": [{"type": "bulletList", "content": [item("One"), item("Two")]}]});
    let mut layout = scrift_core::layout::Layout::default();
    layout.lists.item_spacing = 6.0;
    layout.lists.indent = 1.0;
    let options = scrift_core::convert::Options {
        lang: "en".into(),
        bibliography: None,
        layout: layout.clone(),
        markers: false,
    };
    let body = scrift_core::convert::to_typst_with(&doc, &options);
    assert!(body.contains("#set par(leading: 1.12em)"), "{body}");
    let source = scrift_core::template::document(&body, &layout, "en");
    assert!(source.contains("#set list(indent: 1em"), "{source}");
    assert!(source.contains("+ 6pt)"), "{source}");
    compile_in(&doc, "apa", "en", &layout).expect("compiles");
}

#[test]
fn crops_reach_the_pdf_and_word_pictures() {
    let dir = std::env::temp_dir().join(format!("scrift-crop-test-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    // A 300 × 200 picture (SVG, so no image library is needed to make it).
    std::fs::write(dir.join("assets/pic.svg"), r##"<svg xmlns="http://www.w3.org/2000/svg" width="300" height="200"><rect width="300" height="200" fill="#6b8"/></svg>"##).unwrap();
    scrift_core::assets::set_crop(&dir, "pic.svg", Some([0.25, 0.1, 0.0, 0.3])).unwrap();
    let doc = json!({"type": "doc", "content": [{"type": "figure", "attrs": {"src": "assets/pic.svg", "width": "50%"}, "content": [{"type": "text", "text": "A picture"}]}]});
    let cropped = scrift_core::assets::apply_crops(&doc, &dir);
    assert_eq!(
        cropped["content"][0]["attrs"]["crop"],
        json!([0.25, 0.1, 0.0, 0.3])
    );
    let body = scrift_core::convert::to_typst(&cropped);
    assert!(body.contains("clip: true"), "{body}");
    let mut engine = Engine::new(&dir);
    let (_, w, h) = engine
        .rasterize("crop:0.25,0.1,0,0.3:assets/pic.svg", 6.0)
        .unwrap();
    let ratio = w as f64 / h as f64;
    assert!(
        (ratio - 225.0 / 120.0).abs() < 0.03,
        "cropped picture is 225 × 120: {w} × {h}"
    );
    // Taking the crop away, and odd values, are safe.
    scrift_core::assets::set_crop(&dir, "pic.svg", None).unwrap();
    assert!(scrift_core::assets::apply_crops(&doc, &dir)["content"][0]["attrs"]["crop"].is_null());
    assert_eq!(
        scrift_core::assets::clean_crop([0.9, f64::NAN, 0.45, -1.0]),
        Some([0.45, 0.0, 0.45, 0.0])
    );
    assert_eq!(scrift_core::assets::clean_crop([0.0; 4]), None);
    assert!(scrift_core::assets::set_crop(&dir, "../x.svg", Some([0.1; 4])).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_centred_date_is_not_a_list() {
    // "1. May" at the start of a centred line is text, not item 1.
    let doc = serde_json::json!({"type": "doc", "content": [{"type": "paragraph",
        "attrs": {"textAlign": "center"},
        "content": [{"type": "text", "text": "1. May 2026"}]}]});
    let source = convert::to_typst(&doc);
    assert!(!source.contains("[1. May"), "{source}");
    assert!(source.contains("May 2026"));
}

#[test]
fn a_list_keeps_its_first_number() {
    let item = |s: &str| json!({"type": "listItem", "content": [{"type": "paragraph", "content": [{"type": "text", "text": s}]}]});
    let doc = json!({"type": "doc", "content": [
        {"type": "orderedList", "attrs": {"start": 3}, "content": [item("third"), item("fourth")]}]});
    let source = convert::to_typst(&doc);
    assert!(
        source.contains("3. third") && source.contains("+ fourth"),
        "{source}"
    );
    compile(&doc).unwrap();
}
