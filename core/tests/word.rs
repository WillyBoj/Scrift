//! Word copy and Word import, checked against each other.
use scrift_core::docx::{self, WordOptions};
use scrift_core::docx_import;
use scrift_core::layout::Layout;
use serde_json::{Value, json};

fn t(s: &str) -> Value {
    json!({"type": "text", "text": s})
}

fn find<'a>(v: &'a Value, kind: &str, out: &mut Vec<&'a Value>) {
    if v["type"] == kind {
        out.push(v);
    }
    if let Some(c) = v["content"].as_array() {
        for x in c {
            find(x, kind, out);
        }
    }
}

#[test]
fn a_word_copy_imports_back_with_its_structure() {
    let doc = json!({"type": "doc", "content": [
        {"type": "title", "content": [t("A study")]},
        {"type": "heading", "attrs": {"level": 1, "label": "sec:intro"}, "content": [t("Introduction")]},
        {"type": "paragraph", "content": [
            t("Plain "), {"type": "text", "text": "bold", "marks": [{"type": "bold"}]},
            t(" and a note"), {"type": "footnote", "attrs": {"text": "The note & more <text>."}},
            {"type": "text", "text": " commented words", "marks": [{"type": "comment", "attrs": {"id": "c1"}}]},
            t(", see "), {"type": "crossRef", "attrs": {"target": "tab:one"}}, t(".")
        ]},
        {"type": "orderedList", "attrs": {"numbering": "a)"}, "content": [
            {"type": "listItem", "content": [{"type": "paragraph", "content": [t("first")]},
                {"type": "orderedList", "attrs": {"numbering": "a)"}, "content": [{"type": "listItem", "content": [{"type": "paragraph", "content": [t("nested")]}]}]}]},
            {"type": "listItem", "content": [{"type": "paragraph", "content": [t("second")]}]}
        ]},
        {"type": "tableFigure", "attrs": {"style": "grid", "captionPosition": "above", "label": "tab:one"}, "content": [
            {"type": "table", "content": [
                {"type": "tableRow", "content": [
                    {"type": "tableHeader", "attrs": {"rowspan": 2}, "content": [{"type": "paragraph", "content": [t("Group")]}]},
                    {"type": "tableHeader", "attrs": {"colspan": 2}, "content": [{"type": "paragraph", "content": [t("Cases")]}]}]},
                {"type": "tableRow", "content": [
                    {"type": "tableCell", "content": [{"type": "paragraph", "content": [t("n")]}]},
                    {"type": "tableCell", "content": [{"type": "paragraph", "content": [t("%")]}]}]}
            ]},
            {"type": "tableCaption", "content": [t("Counts")]}
        ]}
    ]});
    let layout = Layout::default();
    let comments = vec![
        json!({"id": "c1", "author": "Anna B", "created": "2026-12-02T10:00:00Z", "text": "Check this", "resolved": false,
        "replies": [{"author": "Bo", "created": "2026-12-02T11:00:00Z", "text": "Done"}]}),
    ];
    let options = WordOptions {
        lang: "en",
        layout: &layout,
        bibliography: None,
        title: "A study",
        comments: &comments,
    };
    let mut raster =
        |_: &str, _: f64| -> Result<(Vec<u8>, u32, u32), String> { Err("no pictures here".into()) };
    let bytes =
        docx::export(&doc, std::path::Path::new("."), &options, &mut raster).expect("export");

    let mut store = |_: &str, _: &[u8]| -> Result<String, String> { Err("no pictures".into()) };
    let mut ok = |_: &str, _: bool| true;
    let imported = docx_import::import(&bytes, &mut store, &mut ok).expect("import");
    assert_eq!(imported.comments.len(), 1);
    assert_eq!(imported.comments[0]["author"], "Anna B");
    assert_eq!(imported.comments[0]["text"], "Check this\nBo: Done");
    let comment_id = imported.comments[0]["id"].as_str().unwrap().to_string();
    let back = imported.doc;
    assert!(
        serde_json::to_string(&back).unwrap().contains(&comment_id),
        "commented text keeps its mark"
    );

    let mut v = vec![];
    find(&back, "title", &mut v);
    assert_eq!(v.len(), 1);
    let mut h = vec![];
    find(&back, "heading", &mut h);
    assert_eq!(
        h[0]["content"][0]["text"], "Introduction",
        "typed heading number removed"
    );
    let mut notes = vec![];
    find(&back, "footnote", &mut notes);
    assert_eq!(notes[0]["attrs"]["text"], "The note & more <text>.");
    let mut lists = vec![];
    find(&back, "orderedList", &mut lists);
    assert_eq!(lists[0]["attrs"]["numbering"], "a)");
    assert_eq!(lists.len(), 2, "nested list kept");
    let mut tables = vec![];
    find(&back, "tableFigure", &mut tables);
    assert_eq!(tables[0]["attrs"]["style"], "grid");
    let label = tables[0]["attrs"]["label"].as_str().unwrap().to_string();
    let mut caption = vec![];
    find(tables[0], "tableCaption", &mut caption);
    assert_eq!(
        caption[0]["content"][0]["text"], "Counts",
        "caption label and number removed"
    );
    let mut cells = vec![];
    find(tables[0], "tableHeader", &mut cells);
    assert_eq!(cells[0]["attrs"]["rowspan"], 2);
    assert_eq!(cells[1]["attrs"]["colspan"], 2);
    let mut refs = vec![];
    find(&back, "crossRef", &mut refs);
    assert_eq!(
        refs[0]["attrs"]["target"], label,
        "cross-reference points at the table again"
    );
}

#[test]
fn not_a_word_file_is_refused_politely() {
    let mut store = |_: &str, _: &[u8]| -> Result<String, String> { Ok(String::new()) };
    let mut ok = |_: &str, _: bool| true;
    let err = docx_import::import(b"hello", &mut store, &mut ok)
        .err()
        .unwrap();
    assert!(err.contains("not a Word document"));
}

#[test]
fn styles_and_paragraph_settings_reach_word() {
    use scrift_core::layout::Look;
    let doc = json!({"type": "doc", "content": [
        {"type": "title", "content": [t("Styled")]},
        {"type": "heading", "attrs": {"level": 1, "textAlign": "center"}, "content": [t("Centred heading")]},
        {"type": "paragraph", "attrs": {"textAlign": "right", "lineHeight": 2, "spaceBefore": 12, "spaceAfter": 6, "indent": false}, "content": [t("Right")]},
        {"type": "paragraph", "content": [{"type": "text", "text": "red", "marks": [{"type": "textStyle", "attrs": {"font": "Arial", "size": 16, "color": "#ff0000"}}, {"type": "highlight", "attrs": {"color": "#fff59d"}}]}]}
    ]});
    let mut layout = Layout::default();
    layout.styles.headings[0] = Look {
        color: Some("#225588".into()),
        italic: Some(true),
        size: Some(20.0),
        ..Default::default()
    };
    layout.styles.body = Look {
        align: Some("left".into()),
        indent: Some(0.0),
        ..Default::default()
    };
    let options = WordOptions {
        lang: "en",
        layout: &layout,
        bibliography: None,
        title: "Styled",
        comments: &[],
    };
    let mut raster =
        |_: &str, _: f64| -> Result<(Vec<u8>, u32, u32), String> { Err("none".into()) };
    let bytes =
        docx::export(&doc, std::path::Path::new("."), &options, &mut raster).expect("export");
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
    let mut read = |name: &str| {
        let mut s = String::new();
        std::io::Read::read_to_string(&mut zip.by_name(name).unwrap(), &mut s).unwrap();
        s
    };
    let styles = read("word/styles.xml");
    let h1 = &styles[styles.find(r#"w:styleId="Heading1""#).unwrap()..];
    let h1 = &h1[..h1.find("</w:style>").unwrap()];
    assert!(
        h1.contains(r#"<w:color w:val="225588"/>"#)
            && h1.contains("<w:i/>")
            && h1.contains(r#"<w:sz w:val="40"/>"#),
        "{h1}"
    );
    let body = read("word/document.xml");
    assert!(body.contains(r#"<w:spacing w:before="240" w:after="120" w:line="528" w:lineRule="auto"/><w:ind w:firstLine="0"/><w:jc w:val="right"/>"#), "{body}");
    assert!(body.contains(r#"<w:jc w:val="center"/>"#));
    std::fs::write(std::env::temp_dir().join("styled.docx"), &bytes).unwrap();
}

#[test]
fn table_looks_reach_word() {
    let cell = |kind: &str, text: &str, attrs: Value| json!({"type": kind, "attrs": attrs, "content": [{"type": "paragraph", "content": [t(text)]}]});
    let doc = json!({"type": "doc", "content": [
        {"type": "tableFigure", "attrs": {"style": "striped", "fontSize": "9", "width": "75", "headerFill": "#1f3a5f", "stripeFill": "#e3f2fd", "borderColor": "#7a1f1f", "padding": "roomy", "captionPosition": "above", "label": "tab:a"}, "content": [
            {"type": "table", "content": [
                {"type": "tableRow", "content": [cell("tableHeader", "Name", json!({"colwidth": [300]})), cell("tableHeader", "Value", json!({"colwidth": [100]}))]},
                {"type": "tableRow", "content": [cell("tableCell", "a", json!({})), cell("tableCell", "1", json!({"background": "#fff59d"}))]},
                {"type": "tableRow", "content": [cell("tableCell", "b", json!({})), cell("tableCell", "2", json!({}))]}
            ]},
            {"type": "tableCaption", "content": [t("Styled table")]}
        ]}
    ]});
    let layout = Layout::default();
    let options = WordOptions {
        lang: "en",
        layout: &layout,
        bibliography: None,
        title: "T",
        comments: &[],
    };
    let mut raster =
        |_: &str, _: f64| -> Result<(Vec<u8>, u32, u32), String> { Err("none".into()) };
    let bytes =
        docx::export(&doc, std::path::Path::new("."), &options, &mut raster).expect("export");
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
    let mut read = |name: &str| {
        let mut s = String::new();
        std::io::Read::read_to_string(&mut zip.by_name(name).unwrap(), &mut s).unwrap();
        s
    };
    let body = read("word/document.xml");
    assert!(
        body.contains(r#"w:fill="1F3A5F""#)
            && body.contains(r#"w:fill="FFF59D""#)
            && body.contains(r#"w:fill="E3F2FD""#)
    );
    assert!(body.contains(r#"w:color="7A1F1F""#));
    assert!(
        body.contains(r#"<w:color w:val="FFFFFF"/>"#),
        "white text on the dark header"
    );
    assert!(body.contains(r#"w:val="TableText18""#));
    assert!(read("word/styles.xml").contains(r#"w:styleId="TableText18""#));
    std::fs::write(std::env::temp_dir().join("table.docx"), &bytes).unwrap();
}

#[test]
fn header_slots_reach_word() {
    let doc = json!({"type": "doc", "content": [{"type": "paragraph", "content": [t("x")]}]});
    let layout = Layout {
        header: vec!["{title}".into(), "{section}".into(), "Draft".into()],
        mirror_even: true,
        page_numbers: "bottom-left".into(),
        ..Layout::default()
    };
    let options = WordOptions {
        lang: "en",
        layout: &layout,
        bibliography: None,
        title: "T",
        comments: &[],
    };
    let mut raster =
        |_: &str, _: f64| -> Result<(Vec<u8>, u32, u32), String> { Err("none".into()) };
    let bytes =
        docx::export(&doc, std::path::Path::new("."), &options, &mut raster).expect("export");
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
    let mut read = |name: &str| {
        let mut s = String::new();
        std::io::Read::read_to_string(&mut zip.by_name(name).unwrap(), &mut s).unwrap();
        s
    };
    let h1 = read("word/header1.xml");
    assert!(
        h1.contains("TITLE")
            && h1.contains("STYLEREF &quot;heading 1&quot;")
            && h1.contains("Draft"),
        "{h1}"
    );
    let h2 = read("word/header2.xml");
    assert!(
        h2.find("Draft").unwrap() < h2.find("TITLE").unwrap(),
        "mirrored on even pages"
    );
    assert!(read("word/footer1.xml").contains("PAGE"));
    assert!(read("word/settings.xml").contains("evenAndOddHeaders"));
    assert!(read("word/document.xml").contains(r#"w:type="even""#));
    std::fs::write(std::env::temp_dir().join("hf.docx"), &bytes).unwrap();
}

#[test]
fn paragraph_indent_and_alignment_round_trip() {
    let doc = json!({"type": "doc", "content": [
        {"type": "paragraph", "attrs": {"indent": true}, "content": [t("Indented by Tab")]},
        {"type": "paragraph", "attrs": {"textAlign": "center"}, "content": [t("Centred")]},
        {"type": "paragraph", "content": [t("Plain")]}
    ]});
    let layout = Layout::default();
    let options = WordOptions {
        lang: "en",
        layout: &layout,
        bibliography: None,
        title: "T",
        comments: &[],
    };
    let mut raster =
        |_: &str, _: f64| -> Result<(Vec<u8>, u32, u32), String> { Err("none".into()) };
    let bytes =
        docx::export(&doc, std::path::Path::new("."), &options, &mut raster).expect("export");
    let mut store = |_: &str, _: &[u8]| -> Result<String, String> { Err("no pictures".into()) };
    let mut ok = |_: &str, _: bool| true;
    let back = docx_import::import(&bytes, &mut store, &mut ok)
        .expect("import")
        .doc;
    let paras: Vec<&Value> = back["content"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["type"] == "paragraph")
        .collect();
    assert_eq!(paras[0]["attrs"]["indent"], true, "{back}");
    assert_eq!(paras[1]["attrs"]["textAlign"], "center");
    assert!(paras[2]["attrs"]["indent"].is_null());
}

#[test]
fn table_designer_settings_reach_word() {
    let cell = |kind: &str, text: &str| json!({"type": kind, "content": [{"type": "paragraph", "content": [t(text)]}]});
    let doc = json!({"type": "doc", "content": [
        {"type": "tableFigure", "attrs": {
            "style": "booktabs", "headerBold": "yes", "numbers": "right", "valign": "top",
            "rowLines": "0.3", "colLines": "0.5", "frame": "0", "repeatHeader": "no",
            "notes": "HR: hazard ratio.\nAdjusted for age.", "font": "Source Sans 3",
            "colWidths": "3cm,auto|0,0", "label": "tab:d"
        }, "content": [
            {"type": "table", "content": [
                {"type": "tableRow", "content": [cell("tableHeader", "Group"), cell("tableHeader", "HR (95% CI)")]},
                {"type": "tableRow", "attrs": {"lineBelow": "1.2"}, "content": [cell("tableCell", "0 h (ref)"), cell("tableCell", "1")]},
                {"type": "tableRow", "content": [cell("tableCell", "< 1 h"), cell("tableCell", "0.84 (0.40-1.78)")]}
            ]},
            {"type": "tableCaption", "content": [t("Designed table")]}
        ]}
    ]});
    let layout = Layout::default();
    let options = WordOptions {
        lang: "en",
        layout: &layout,
        bibliography: None,
        title: "T",
        comments: &[],
    };
    let mut raster =
        |_: &str, _: f64| -> Result<(Vec<u8>, u32, u32), String> { Err("none".into()) };
    let bytes =
        docx::export(&doc, std::path::Path::new("."), &options, &mut raster).expect("export");
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
    let mut body = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("word/document.xml").unwrap(), &mut body)
        .unwrap();
    // Lines: thin lines between rows and columns, no sides, 1.2pt under one row.
    assert!(
        body.contains(r#"<w:insideH w:val="single" w:sz="2""#),
        "row lines"
    );
    assert!(
        body.contains(r#"<w:insideV w:val="single" w:sz="4""#),
        "column lines"
    );
    assert!(body.contains(r#"<w:left w:val="nil"/>"#), "no sides");
    assert!(
        body.contains(r#"<w:bottom w:val="single" w:sz="10""#),
        "line under a row"
    );
    // The header row is not repeated, text sits at the top of cells.
    assert!(!body.contains("<w:tblHeader/>"));
    assert!(body.contains(r#"<w:vAlign w:val="top"/>"#));
    // Bold header in the chosen font; numbers right-aligned, labels not.
    assert!(body.contains(r#"<w:rFonts w:ascii="Source Sans 3""#));
    assert!(body.contains("<w:b/>"));
    assert_eq!(
        body.matches(r#"<w:jc w:val="right"/>"#).count(),
        2,
        "1 and 0.84 (…)"
    );
    // A 3 cm first column (1701 twips).
    assert!(body.contains(r#"<w:gridCol w:w="1701"/>"#));
    // Notes under the table.
    assert!(body.contains("HR: hazard ratio.") && body.contains("Adjusted for age."));
}

#[test]
fn tracked_changes_go_to_word_and_come_back() {
    let ins = json!({"type": "insertion", "attrs": {"author": "Anna <B>", "date": "2026-12-06T10:00:00Z"}});
    let del =
        json!({"type": "deletion", "attrs": {"author": "Bo", "date": "2026-12-06T11:00:00Z"}});
    let doc = json!({"type": "doc", "content": [{"type": "paragraph", "content": [
        t("Sleep was "),
        {"type": "text", "text": "much ", "marks": [ins]},
        {"type": "text", "text": "slightly ", "marks": [del]},
        t("better, see "),
        {"type": "text", "text": "the site", "marks": [{"type": "link", "attrs": {"href": "https://example.org"}}, del]},
        t(".")
    ]}]});
    let layout = Layout::default();
    let options = WordOptions {
        lang: "en",
        layout: &layout,
        bibliography: None,
        title: "T",
        comments: &[],
    };
    let mut raster =
        |_: &str, _: f64| -> Result<(Vec<u8>, u32, u32), String> { Err("none".into()) };
    let bytes =
        docx::export(&doc, std::path::Path::new("."), &options, &mut raster).expect("export");

    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes.clone())).unwrap();
    let mut body = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("word/document.xml").unwrap(), &mut body)
        .unwrap();
    assert!(
        body.contains(r#"w:author="Anna &lt;B&gt;" w:date="2026-12-06T10:00:00Z">"#),
        "{body}"
    );
    assert!(
        body.contains("<w:del ") && body.contains(">slightly </w:delText>"),
        "{body}"
    );
    assert!(
        !body.contains(
            "<w:del w:id=\"3\" w:author=\"Bo\" w:date=\"2026-12-06T11:00:00Z\"><w:hyperlink"
        ),
        "a change goes inside a link"
    );

    let mut store = |_: &str, _: &[u8]| -> Result<String, String> { Err("none".into()) };
    let mut ok = |_: &str, _: bool| true;
    let back = docx_import::import(&bytes, &mut store, &mut ok).expect("import");
    let mut texts = vec![];
    find(&back.doc, "text", &mut texts);
    let marked = |kind: &str| -> String {
        texts
            .iter()
            .filter(|n| {
                n["marks"]
                    .as_array()
                    .is_some_and(|m| m.iter().any(|m| m["type"] == kind))
            })
            .map(|n| n["text"].as_str().unwrap())
            .collect()
    };
    assert_eq!(marked("insertion"), "much ");
    assert_eq!(marked("deletion"), "slightly the site");
    let author = texts
        .iter()
        .find_map(|n| {
            n["marks"]
                .as_array()?
                .iter()
                .find(|m| m["type"] == "insertion")
                .cloned()
        })
        .unwrap();
    assert_eq!(author["attrs"]["author"], "Anna <B>");
}

fn b64(b: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for ch in b.chunks(3) {
        let n = (ch[0] as u32) << 16
            | (*ch.get(1).unwrap_or(&0) as u32) << 8
            | *ch.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= ch.len() {
                A[(n >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    s
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// A complex field: begin, instruction, separate, shown text, end.
fn field(instr: &str, shown: &str, data: Option<&str>) -> String {
    let data = data
        .map(|d| format!("<w:fldData>{d}</w:fldData>"))
        .unwrap_or_default();
    format!(
        r#"<w:r><w:fldChar w:fldCharType="begin">{data}</w:fldChar></w:r><w:r><w:instrText xml:space="preserve">{}</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t xml:space="preserve">{shown}</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
        xml_escape(instr)
    )
}

#[test]
fn citations_from_reference_managers_come_in_as_citations() {
    let zotero = r#"ADDIN ZOTERO_ITEM CSL_CITATION {"citationItems":[{"uris":["http://zotero.org/users/1/items/AB"],"itemData":{"type":"article-journal","title":"Smoking and carcinoma of the lung","container-title":"BMJ","author":[{"family":"Doll","given":"Richard"}],"issued":{"date-parts":[[1950]]},"DOI":"10.1136/bmj.2.4682.739"},"locator":"740"}]}"#;
    let endnote_xml = r#"<EndNote><Cite><RecNum>7</RecNum><record><rec-number>7</rec-number><ref-type name="Book">6</ref-type><contributors><authors><author>Rothman, K. J.</author></authors></contributors><titles><title>Modern epidemiology</title></titles><dates><year>2008</year></dates></record></Cite></EndNote>"#;
    // EndNote's long form: the XML sits, base64-encoded, in a field inside
    // the instruction.
    let endnote = format!(
        r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> ADDIN EN.CITE </w:instrText></w:r><w:r><w:fldChar w:fldCharType="begin"><w:fldData>{}</w:fldData></w:fldChar></w:r><w:r><w:instrText xml:space="preserve"> ADDIN EN.CITE.DATA </w:instrText></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>(Rothman 2008)</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
        b64(endnote_xml.as_bytes())
    );
    let mendeley = r#"{"citationItems":[{"itemData":{"type":"book","title":"Causal inference: what if","author":[{"family":"Hernán","given":"Miguel"}],"issued":{"date-parts":[[2020]]}}}]}"#;
    let body = format!(
        r#"<w:body>
<w:p><w:r><w:t xml:space="preserve">Smoking causes cancer </w:t></w:r>{zotero}<w:r><w:t xml:space="preserve">, as do others </w:t></w:r><w:fldSimple w:instr=" CITATION Smi20 \p 4 \l 1033 "><w:r><w:t>(Smith 2020)</w:t></w:r></w:fldSimple><w:r><w:t xml:space="preserve"> and </w:t></w:r>{endnote}<w:r><w:t>.</w:t></w:r></w:p>
<w:p><w:r><w:t xml:space="preserve">Methods </w:t></w:r><w:sdt><w:sdtPr><w:tag w:val="MENDELEY_CITATION_v3_{}"/></w:sdtPr><w:sdtContent><w:r><w:t>(Hernán 2020)</w:t></w:r></w:sdtContent></w:sdt></w:p>
<w:p><w:pPr><w:outlineLvl w:val="0"/></w:pPr><w:r><w:t>Literature cited</w:t></w:r></w:p>
<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> ADDIN ZOTERO_BIBL {{"uncited":[]}} CSL_BIBLIOGRAPHY </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>1. Doll R. Smoking and carcinoma of the lung. BMJ 1950.</w:t></w:r></w:p>
<w:p><w:r><w:t>2. Rothman KJ. Modern epidemiology. 2008.</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>
<w:p><w:r><w:t>The end.</w:t></w:r></w:p>
</w:body>"#,
        b64(mendeley.as_bytes()),
        zotero = field(zotero, "(Doll 1950)", None),
    );
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">{body}</w:document>"#
    );
    let sources = r#"<?xml version="1.0"?><b:Sources StyleName="APA" xmlns:b="http://schemas.openxmlformats.org/officeDocument/2006/bibliography"><b:Source><b:Tag>Smi20</b:Tag><b:SourceType>JournalArticle</b:SourceType><b:Author><b:Author><b:NameList><b:Person><b:Last>Smith</b:Last><b:First>Anna</b:First></b:Person></b:NameList></b:Author></b:Author><b:Title>Register studies</b:Title><b:Year>2020</b:Year></b:Source></b:Sources>"#;
    let custom = r#"<?xml version="1.0"?><Properties><property name="ZOTERO_PREF_1"><vt:lpwstr>&lt;data&gt;&lt;style id="http://www.zotero.org/styles/vancouver"/&gt;&lt;/data&gt;</vt:lpwstr></property></Properties>"#;

    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, text) in [
            ("word/document.xml", document.as_str()),
            ("customXml/item1.xml", sources),
            ("docProps/custom.xml", custom),
        ] {
            z.start_file(name, opts).unwrap();
            std::io::Write::write_all(&mut z, text.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }
    let bytes = buf.into_inner();

    let mut store = |_: &str, _: &[u8]| -> Result<String, String> { Err("none".into()) };
    let mut ok = |_: &str, _: bool| true;
    let back = docx_import::import(&bytes, &mut store, &mut ok).expect("import");

    let mut cites = vec![];
    find(&back.doc, "citation", &mut cites);
    let keys: Vec<String> = cites
        .iter()
        .map(|c| c["attrs"]["keys"][0].as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        keys,
        [
            "doll1950smoking",
            "smith2020register",
            "rothman2008modern",
            "hernan2020causal"
        ],
        "{}",
        back.doc
    );
    assert_eq!(cites[0]["attrs"]["supplement"], "p. 740");
    assert_eq!(cites[1]["attrs"]["supplement"], "p. 4");
    assert!(cites.iter().all(|c| c.get("_open").is_none()));

    let text = back.doc.to_string();
    for shown in [
        "(Doll 1950)",
        "(Smith 2020)",
        "(Rothman 2008)",
        "(Hernán 2020)",
        "Modern epidemiology. 2008",
        "Literature cited",
    ] {
        assert!(!text.contains(shown), "{shown} is left in: {text}");
    }
    assert!(text.contains("Smoking causes cancer") && text.contains("The end."));
    let blocks = back.doc["content"].as_array().unwrap();
    let types: Vec<&str> = blocks.iter().map(|b| b["type"].as_str().unwrap()).collect();
    assert_eq!(
        types,
        ["paragraph", "paragraph", "bibliography", "paragraph"],
        "{text}"
    );

    assert_eq!(back.references.len(), 4);
    assert_eq!(back.citation_style.as_deref(), Some("elsevier-vancouver"));
    assert_eq!(back.references_title.as_deref(), Some("Literature cited"));
    assert!(
        back.notes
            .iter()
            .any(|n| n.starts_with("4 citations came across")),
        "{:?}",
        back.notes
    );
}

#[test]
fn numbered_lists_keep_their_first_number() {
    let item = |s: &str| json!({"type": "listItem", "content": [{"type": "paragraph", "content": [t(s)]}]});
    let doc = json!({"type": "doc", "content": [
        {"type": "orderedList", "attrs": {"start": 3}, "content": [item("third"), item("fourth")]},
        {"type": "paragraph", "content": [t("between")]},
        {"type": "orderedList", "attrs": {"start": 1}, "content": [item("one")]}
    ]});
    let layout = Layout::default();
    let options = WordOptions {
        lang: "en",
        layout: &layout,
        bibliography: None,
        title: "",
        comments: &[],
    };
    let mut raster =
        |_: &str, _: f64| -> Result<(Vec<u8>, u32, u32), String> { Err("no pictures".into()) };
    let bytes = docx::export(&doc, std::path::Path::new("."), &options, &mut raster).unwrap();
    let starts = |bytes: &[u8]| -> Vec<u64> {
        let mut store = |_: &str, _: &[u8]| -> Result<String, String> { Err("none".into()) };
        let mut ok = |_: &str, _: bool| true;
        let back = docx_import::import(bytes, &mut store, &mut ok).unwrap().doc;
        let mut lists = vec![];
        find(&back, "orderedList", &mut lists);
        lists
            .iter()
            .map(|l| l["attrs"]["start"].as_u64().unwrap_or(1))
            .collect()
    };
    assert_eq!(starts(&bytes), [3, 1]);

    // In Word, a list can go on after other text: the same list, still counting.
    let mut from = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut buf = std::io::Cursor::new(Vec::new());
    let mut z = zip::ZipWriter::new(&mut buf);
    for i in 0..from.len() {
        let mut f = from.by_index(i).unwrap();
        let name = f.name().unwrap().into_owned();
        let mut data = vec![];
        std::io::Read::read_to_end(&mut f, &mut data).unwrap();
        if name == "word/document.xml" {
            let xml = String::from_utf8(data).unwrap();
            assert!(xml.contains(r#"<w:numId w:val="2"/>"#), "{xml}");
            data = xml
                .replace(r#"<w:numId w:val="2"/>"#, r#"<w:numId w:val="1"/>"#)
                .into_bytes();
        }
        z.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut z, &data).unwrap();
    }
    z.finish().unwrap();
    assert_eq!(starts(&buf.into_inner()), [3, 5]);
}
