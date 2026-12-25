//! The documents the start screen offers: a paper, a thesis and a report
//! with the usual sections in place and a short note on what goes where,
//! and the example paper.

use serde_json::{Value, json};

use crate::layout::Layout;

/// The example paper, as it is on the website (`docs/example`).
pub const EXAMPLE: &[u8] = include_bytes!("../../docs/example/Example paper.scrift");

/// A starting point: its text and the design it is written in.
pub struct Starter {
    pub doc: Value,
    pub layout: Layout,
}

/// The starter called `id` (`paper`, `thesis` or `report`), titled `title`.
pub fn starter(id: &str, title: &str) -> Option<Starter> {
    let (blocks, design) = match id {
        "paper" => (paper(title), "paper"),
        "thesis" => (thesis(title), "thesis"),
        "report" => (report(title), "report"),
        _ => return None,
    };
    let mut layout = Layout::preset(design);
    // The front page takes the place of the design's own title page.
    if id != "paper" {
        layout.title_page = false;
    }
    Some(Starter {
        doc: json!({"type": "doc", "content": blocks}),
        layout,
    })
}

fn heading(level: u8, text: &str) -> Value {
    json!({"type": "heading", "attrs": {"level": level}, "content": [{"type": "text", "text": text}]})
}

/// What to write in a section, in italics so it is easy to see and replace.
fn note(text: &str) -> Value {
    json!({"type": "paragraph", "content": [
        {"type": "text", "text": text, "marks": [{"type": "italic"}]}
    ]})
}

fn front(template: &str, title: &str, kind: &str) -> Value {
    let fields = json!({"kind": kind, "title": title, "authors": "Your name", "institution": "Your institution", "color": crate::frontpage::COLOR});
    json!({"type": "frontPage", "attrs": {"template": template, "fields": fields.to_string()}})
}

fn paper(title: &str) -> Vec<Value> {
    vec![
        json!({"type": "title", "content": [{"type": "text", "text": title}]}),
        note(
            "Your name, department and institution. For a title block with several authors, use Insert → Front page → Journal article.",
        ),
        heading(1, "Abstract"),
        note(
            "Background, methods, results and conclusion in a few sentences each. Most journals allow 250 to 300 words; click the word count at the bottom to count only this section.",
        ),
        heading(1, "Introduction"),
        note(
            "What is known, what is missing, and what this study asks. Press Ctrl+Shift+C to cite; the reference list builds itself.",
        ),
        heading(1, "Methods"),
        heading(2, "Study population"),
        note("Who was included, when and from where. Insert → Drawing has ready-made flow charts."),
        heading(2, "Exposure and outcome"),
        note("How each was defined and measured."),
        heading(2, "Statistical analysis"),
        note("The models, what they were adjusted for, and the software used."),
        heading(1, "Results"),
        note(
            "Lead with the main finding. Refer to figures and tables with Ctrl+Shift+R, so the numbers stay right.",
        ),
        heading(1, "Discussion"),
        note(
            "What the findings mean, how they compare with other studies, strengths and limitations.",
        ),
        heading(1, "Conclusion"),
        note("The answer to the question in the introduction."),
    ]
}

fn thesis(title: &str) -> Vec<Value> {
    vec![
        front("thesis", title, "Thesis"),
        heading(1, "Preface"),
        note("Where and when the work was done, and whom you want to thank."),
        heading(1, "Summary"),
        note("The whole thesis on one page, for readers outside your field."),
        json!({"type": "tableOfContents", "attrs": {"depth": 3}}),
        heading(1, "Introduction"),
        note("The problem and why it matters."),
        heading(2, "Aims"),
        note("What the thesis sets out to answer."),
        heading(1, "Background"),
        note(
            "What is known already. Press Ctrl+Shift+C to cite; the reference list builds itself.",
        ),
        heading(1, "Methods"),
        heading(2, "Data sources"),
        note("Where the data come from and how they were linked."),
        heading(2, "Statistical analysis"),
        note("The models and the choices behind them."),
        heading(1, "Results"),
        note(
            "One section per aim. Refer to figures and tables with Ctrl+Shift+R, so the numbers stay right.",
        ),
        heading(1, "Discussion"),
        heading(2, "Main findings"),
        note("The answers to the aims, in the same order."),
        heading(2, "Strengths and limitations"),
        note("Bias, confounding and how far the results apply to others."),
        heading(1, "Conclusion"),
        note("What is now known, and what should be done next."),
    ]
}

fn report(title: &str) -> Vec<Value> {
    vec![
        front("report", title, "Report"),
        heading(1, "Summary"),
        note("The main message first, then what you recommend. Many readers stop here."),
        json!({"type": "tableOfContents", "attrs": {"depth": 2}}),
        heading(1, "Background"),
        note("Why the report was made, and what it covers."),
        heading(1, "Approach"),
        note("What was done, and with which data."),
        heading(1, "Findings"),
        note("One section per finding, each with a heading that says what was found."),
        heading(1, "Recommendations"),
        note("Who should do what, and by when."),
    ]
}
