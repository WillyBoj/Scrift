//! Parts in the other language, and the supplement and appendices.

use std::collections::HashMap;
use std::io::Read;

use scrift_core::layout::Layout;
use scrift_core::{Engine, convert, docx, template};
use serde_json::{Value, json};

fn text(s: &str) -> Value {
    json!({"type": "text", "text": s})
}

fn para(s: &str, lang: Option<&str>) -> Value {
    json!({"type": "paragraph", "attrs": {"lang": lang}, "content": [text(s)]})
}

fn heading(level: u64, s: &str, label: &str, lang: Option<&str>) -> Value {
    json!({"type": "heading", "attrs": {"level": level, "label": label, "lang": lang},
        "content": [text(s)]})
}

fn refs(before: &str, targets: &[&str], lang: Option<&str>) -> Value {
    let mut content = vec![text(before)];
    for t in targets {
        content.push(json!({"type": "crossRef", "attrs": {"target": t}}));
        content.push(text("; "));
    }
    json!({"type": "paragraph", "attrs": {"lang": lang}, "content": content})
}

fn table(caption: &str, label: &str, lang: Option<&str>) -> Value {
    json!({"type": "tableFigure", "attrs": {"label": label}, "content": [
        {"type": "tableCaption", "attrs": {"lang": lang}, "content": [text(caption)]},
        {"type": "table", "content": [{"type": "tableRow", "content": [
            {"type": "tableCell", "content": [para("cell", lang)]}
        ]}]}
    ]})
}

fn equation(label: &str) -> Value {
    json!({"type": "mathBlock", "attrs": {"math": "x = 1", "label": label, "numbered": true}})
}

fn mark(kind: &str, title: &str) -> Value {
    json!({"type": "partStart", "attrs": {"kind": kind, "title": title, "newPage": true}})
}

fn doc(content: Vec<Value>) -> Value {
    json!({"type": "doc", "content": content})
}

fn pdf_text(name: &str, doc: &Value, layout: &Layout, lang: &str) -> String {
    let dir = std::env::temp_dir().join(format!("scrift-it8-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("refs.bib"),
        "@article{a, author={Hansen, Ida}, title={On cohorts}, journal={J}, year={2020}}",
    )
    .unwrap();
    let options = convert::Options {
        lang: lang.into(),
        bibliography: Some(convert::Bibliography {
            file: "refs.bib".into(),
            style: "vancouver".into(),
            keys: ["a".to_string()].into(),
        }),
        layout: layout.clone(),
        markers: true,
    };
    let source = template::document(&convert::to_typst_with(doc, &options), layout, lang);
    let compiled = Engine::new(&dir)
        .compile(&source)
        .unwrap_or_else(|p| panic!("{name}: {:?}\n{source}", p[0].message));
    let _ = std::fs::remove_dir_all(dir);
    let mut out = String::new();
    for page in compiled.document.pages() {
        collect(&page.frame, &mut out);
        out.push('\u{c}');
    }
    // Non-breaking spaces read as spaces.
    out.replace('\u{a0}', " ")
}

fn collect(frame: &typst::layout::Frame, out: &mut String) {
    for (_, item) in frame.items() {
        match item {
            typst::layout::FrameItem::Group(g) => collect(&g.frame, out),
            typst::layout::FrameItem::Text(t) => out.push_str(&t.text),
            _ => {}
        }
    }
}

fn word_files(doc: &Value, layout: &Layout, lang: &str) -> HashMap<String, String> {
    let options = docx::WordOptions {
        lang,
        layout,
        bibliography: None,
        title: "Test",
        comments: &[],
    };
    let bytes = docx::export(doc, std::path::Path::new("."), &options, &mut |_, _| {
        Ok((vec![1, 2, 3], 100, 50))
    })
    .unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut files = HashMap::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let mut s = String::new();
        if f.read_to_string(&mut s).is_ok() {
            files.insert(f.name().unwrap().to_string(), s);
        }
    }
    files
}

/// The text Word shows, without field codes.
fn shown(xml: &str) -> String {
    let mut out = String::new();
    for p in xml.split("</w:p>") {
        for part in p.split("<w:t xml:space=\"preserve\">").skip(1) {
            out.push_str(part.split("</w:t>").next().unwrap());
        }
        out.push('\n');
    }
    out
}

fn has(haystack: &str, needle: &str) {
    assert!(haystack.contains(needle), "no “{needle}” in:\n{haystack}");
}

fn numbered() -> Layout {
    Layout {
        numbering: "1.1".into(),
        ..Layout::preset("paper")
    }
}

fn two_languages() -> Value {
    doc(vec![
        heading(1, "Methods", "sec:m", None),
        refs("See ", &["tab:a", "tab:b", "sec:s", "eq:a"], None),
        table("Ages", "tab:a", None),
        equation("eq:a"),
        heading(1, "Resumé", "sec:s", Some("da")),
        refs("Se ", &["tab:a", "tab:b", "sec:m", "eq:a"], Some("da")),
        table("Aldre", "tab:b", Some("da")),
        refs("Again ", &["tab:b"], None),
    ])
}

#[test]
fn a_danish_section_has_danish_words_in_the_pdf() {
    let t = pdf_text("da", &two_languages(), &numbered(), "en");
    has(&t, "See Table 1; Table 2; Section 2; Equation 1");
    has(&t, "Se Tabel 1; Tabel 2; Afsnit 1; Ligning 1");
    has(&t, "Tabel 2");
    has(&t, "Again Table 2");
}

#[test]
fn a_danish_section_hyphenates_in_danish() {
    // Only the language decides where these words may break.
    let long = "Sundhedsvidenskabelige registerundersøgelser beskriver befolkningsgruppernes sygdomsforekomst ".repeat(8);
    let layout = Layout {
        columns: 2,
        ..Layout::preset("journal")
    };
    let en = pdf_text("hy-en", &doc(vec![para(&long, None)]), &layout, "en");
    let marked = pdf_text("hy-da", &doc(vec![para(&long, Some("da"))]), &layout, "en");
    let danish = pdf_text("hy-all", &doc(vec![para(&long, None)]), &layout, "da");
    let body = |t: &str| {
        t.split("Sundheds")
            .skip(1)
            .collect::<Vec<_>>()
            .join("Sundheds")
    };
    assert_ne!(body(&en), body(&marked));
    assert_eq!(body(&marked), body(&danish));
}

#[test]
fn an_english_abstract_in_a_danish_document() {
    let d = doc(vec![
        heading(1, "Metode", "sec:m", None),
        table("Aldre", "tab:a", None),
        refs("See ", &["tab:a", "sec:m"], Some("en")),
        refs("Se ", &["tab:a", "sec:m"], None),
    ]);
    let t = pdf_text("en-in-da", &d, &numbered(), "da");
    has(&t, "See Table 1; Section 1");
    has(&t, "Se Tabel 1; Afsnit 1");
    let w = word_files(&d, &numbered(), "da");
    has(&shown(&w["word/document.xml"]), "See Table 1; Section 1");
    has(&w["word/document.xml"], r#"<w:lang w:val="en-GB"/>"#);
    has(&w["word/styles.xml"], r#"<w:lang w:val="da-DK"/>"#);
}

#[test]
fn the_word_copy_marks_the_danish_part() {
    let w = word_files(&two_languages(), &numbered(), "en");
    let xml = &w["word/document.xml"];
    let t = shown(xml);
    has(&t, "See Table 1; Table 2; Section 2; Equation (1)");
    has(&t, "Se Tabel 1; Tabel 2; Afsnit 1; Ligning (1)");
    has(&t, "Tabel 2. Aldre");
    has(&w["word/styles.xml"], r#"<w:lang w:val="en-GB"/>"#);
    for p in xml.split("</w:p>") {
        let danish = p.contains(r#"w:val="da-DK""#);
        assert_eq!(
            danish,
            p.contains("Se ")
                || p.contains("Resum")
                || p.contains("Aldre")
                || (p.contains(">cell<") && danish),
            "{p}"
        );
        // One properties element per run.
        assert!(!p.contains("</w:rPr><w:rPr>"), "{p}");
    }
    // Both captions are in the same sequence, so the list of tables has both.
    assert_eq!(xml.matches("SEQ Table").count(), 2);
    assert_eq!(xml.matches("SEQ Tabel").count(), 0);
}

fn with_parts() -> Value {
    let cite = json!({"type": "paragraph", "content": [text("Known "),
        {"type": "citation", "attrs": {"keys": ["a"]}}]});
    doc(vec![
        heading(1, "Results", "sec:r", None),
        cite,
        refs(
            "Main ",
            &[
                "tab:m", "tab:s", "eq:s", "sec:s", "sec:t", "tab:x", "tab:y", "app:b", "sec:b",
            ],
            None,
        ),
        table("Main table", "tab:m", None),
        mark("supplement", "Supplementary material"),
        heading(1, "More methods", "sec:s", None),
        heading(2, "Details", "sec:t", None),
        table("Extra", "tab:s", None),
        equation("eq:s"),
        mark("appendix", ""),
        heading(1, "Questionnaire", "app:a", None),
        table("Items", "tab:x", None),
        heading(1, "Codes", "app:b", None),
        heading(2, "Diagnoses", "sec:b", None),
        table("ICD", "tab:y", None),
    ])
}

const REFS: &str = "Main Table 1; Table S1; Equation (S1); Section S1; Section S1.1; Table A1; Table B1; Appendix B; Appendix B.1";

#[test]
fn supplement_and_appendices_in_the_pdf() {
    for design in ["paper", "journal"] {
        let layout = Layout {
            numbering: "1.1".into(),
            ..Layout::preset(design)
        };
        let t = pdf_text(&format!("parts-{design}"), &with_parts(), &layout, "en");
        let squeezed = t.replace([' ', '\u{ad}'], "");
        // The PDF leaves the brackets of an equation out.
        has(&squeezed, &REFS.replace([' ', '(', ')'], ""));
        for s in [
            "TableS1",
            "(S1)",
            "S1Moremethods",
            "S1.1Details",
            "AppendixA",
            "TableA1",
            "AppendixB",
            "TableB1",
        ] {
            has(&squeezed.replace('.', ""), &s.replace('.', ""));
        }
        // The reference list ends the main text.
        let at = |s: &str| {
            squeezed
                .rfind(s)
                .unwrap_or_else(|| panic!("no {s} in {squeezed}"))
        };
        assert!(at("Oncohorts") < at("Supplementarymaterial"), "{t}");
    }
}

#[test]
fn appendices_keep_letters_when_headings_have_no_numbers() {
    let layout = Layout {
        numbering: "none".into(),
        ..Layout::preset("paper")
    };
    let t = pdf_text("no-numbers", &with_parts(), &layout, "en").replace(' ', "");
    has(&t, "AppendixA");
    has(&t, "TableB1");
    assert!(!t.contains("B.1Diag"), "{t}");
}

#[test]
fn supplement_and_appendices_in_danish() {
    let t = pdf_text("parts-da", &with_parts(), &numbered(), "da").replace(' ', "");
    has(&t, "TabelS1");
    has(&t, "BilagB;BilagB.1");
}

#[test]
fn supplement_and_appendices_in_word() {
    let w = word_files(&with_parts(), &numbered(), "en");
    let xml = &w["word/document.xml"];
    let t = shown(xml);
    has(&t, REFS);
    has(&t, "Table S1. Extra");
    has(&t, "(S1)");
    has(&t, "Appendix A.\tQuestionnaire");
    has(&t, "Table B1. ICD");
    has(&t, "Supplementary material");
    assert_eq!(xml.matches(r"SEQ Table \* ARABIC \r 1").count(), 3);
    assert_eq!(xml.matches("<w:pageBreakBefore/>").count(), 2, "{t}");
}

#[test]
fn an_equation_in_the_text_is_shown_whole() {
    let mut engine = Engine::new(std::env::temp_dir());
    let mut height = |math: &str| -> f64 {
        let svg = engine.math_svg(math, false, 12.0).unwrap();
        let h = svg.split("height=\"").nth(1).unwrap();
        h.split("pt").next().unwrap().parse().unwrap()
    };
    let (line, fraction) = (height("x"), height("a/b"));
    assert!(fraction > line + 4.0, "{line} {fraction}");
}

fn abbreviated() -> Value {
    doc(vec![
        json!({"type": "abbreviationList", "attrs": {"title": ""}}),
        para(
            "The hazard ratio (HR) and the body mass index (BMI) were used. HR was 1.2 & rose.",
            None,
        ),
        para("PPV was low.", None),
        para("Den positive prædiktive værdi (PPV) var lav.", Some("da")),
    ])
}

#[test]
fn the_list_of_abbreviations_is_printed() {
    let mut layout = numbered();
    layout.abbreviations.entries = vec![scrift_core::abbreviations::Entry {
        short: "RCT".into(),
        long: "randomised #trial [x]".into(),
    }];
    let t = pdf_text("abbr", &abbreviated(), &layout, "en");
    let list = t.split("The hazard").next().unwrap();
    for s in [
        "Abbreviations",
        "BMIbody mass index",
        "HRhazard ratio",
        "RCTrandomised #trial [x]",
    ] {
        has(list, s);
    }
    let w = word_files(&abbreviated(), &layout, "en");
    has(
        &shown(&w["word/document.xml"]),
        "BMI\tbody mass index\nHR\thazard ratio\n",
    );
    let danish = pdf_text("abbr-da", &abbreviated(), &layout, "da");
    has(&danish, "Forkortelser");
    // Nothing to list: no empty heading.
    let empty = doc(vec![
        json!({"type": "abbreviationList"}),
        para("Text.", None),
    ]);
    assert!(!pdf_text("abbr-none", &empty, &numbered(), "en").contains("Abbreviations"));
}

fn back_from_word(doc: &Value, lang: &str) -> Value {
    let options = docx::WordOptions {
        lang,
        layout: &numbered(),
        bibliography: None,
        title: "Test",
        comments: &[],
    };
    let bytes = docx::export(doc, std::path::Path::new("."), &options, &mut |_, _| {
        Ok((vec![1, 2, 3], 100, 50))
    })
    .unwrap();
    let mut store = |_: &str, _: &[u8]| -> Result<String, String> { Err("none".into()) };
    let mut ok = |_: &str, _: bool| true;
    let back = scrift_core::docx_import::import(&bytes, &mut store, &mut ok).expect("import");
    assert_eq!(back.language, lang);
    back.doc
}

fn all_text(node: &Value) -> String {
    match node["text"].as_str() {
        Some(t) => t.to_string(),
        None => node["content"]
            .as_array()
            .map(|c| c.iter().map(all_text).collect())
            .unwrap_or_default(),
    }
}

#[test]
fn a_word_copy_opened_again_keeps_the_danish_part() {
    let back = back_from_word(&two_languages(), "en");
    let blocks = back["content"].as_array().unwrap();
    let lang_of = |text: &str| -> Value {
        let b = blocks
            .iter()
            .find(|b| all_text(b).contains(text))
            .unwrap_or_else(|| panic!("no {text} in {back:#}"));
        match b["type"].as_str() {
            Some("tableFigure") => {
                let parts = b["content"].as_array().unwrap();
                parts.iter().find(|p| p["type"] == "tableCaption").unwrap()["attrs"]["lang"].clone()
            }
            _ => b["attrs"]["lang"].clone(),
        }
    };
    assert_eq!(lang_of("Resumé"), "da");
    assert_eq!(lang_of("Se "), "da");
    assert_eq!(lang_of("Aldre"), "da");
    assert_eq!(lang_of("Methods"), Value::Null);
    assert_eq!(lang_of("Ages"), Value::Null);
    // The words before the numbers are Scrift's own again.
    let t = all_text(&back);
    assert!(!t.contains("Tabel") && !t.contains("Table"), "{t}");
}

#[test]
fn a_word_copy_opened_again_keeps_the_supplement_and_appendices() {
    let back = back_from_word(&with_parts(), "en");
    let parts: Vec<&Value> = back["content"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["type"] == "partStart")
        .map(|b| &b["attrs"])
        .collect();
    assert_eq!(
        parts,
        [
            &json!({"kind": "supplement", "title": "Supplementary material", "newPage": true}),
            &json!({"kind": "appendix", "title": "", "newPage": true}),
        ]
    );
    let headings: Vec<String> = back["content"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["type"] == "heading")
        .map(all_text)
        .collect();
    assert_eq!(
        headings,
        [
            "Results",
            "More methods",
            "Details",
            "Questionnaire",
            "Codes",
            "Diagnoses"
        ]
    );
    let t = all_text(&back);
    has(&t, "Extra");
    assert!(!t.contains("S1. Extra") && !t.contains("Table S1"), "{t}");
}

#[test]
fn kept_latex_code_is_not_prose() {
    let code = json!({"type": "latexCode", "attrs": {"kind": "tikzpicture"},
        "content": [text("The hazard ratio (HR) in LaTeX, then BMI.")]});
    let d = doc(vec![para("Plain text.", None), code]);
    assert!(
        scrift_core::abbreviations::paragraphs(&d, "en")
            .iter()
            .all(|p| !p.text.contains("BMI"))
    );
}
