//! The number of text columns of each section (Layout → Columns → Choose for
//! each section…). A Heading 1 can say how many columns its section has, and
//! a supplement or appendix mark how many everything after it has. A section
//! that says nothing follows its supplement or appendices, or else the
//! document. Where the number changes, a new page starts, as with LaTeX's
//! `\onecolumn`.
//!
//! The editor does the same in `app/src/columns.ts`; keep the two in step.

use serde_json::Value;

use crate::layout::Layout;
use crate::numbering::Part;

/// The number of columns a heading or mark asks for, if any.
fn own(block: &Value) -> Option<u8> {
    block["attrs"]["columns"]
        .as_u64()
        .filter(|n| (1..=3).contains(n))
        .map(|n| n as u8)
}

/// The number of columns of each of the document's own blocks.
/// `bibliography`: the reference list is printed, which is a section too.
pub fn of_blocks(blocks: &[Value], layout: &Layout, bibliography: bool) -> Vec<u8> {
    let document = layout.columns.clamp(1, 3);
    let mut part = document;
    let mut now = document;
    let mut first_section = None;
    let mut out = Vec::with_capacity(blocks.len());
    for (i, block) in blocks.iter().enumerate() {
        let section = if Part::of(block).is_some() {
            part = own(block).unwrap_or(document);
            now = part;
            true
        } else {
            match block["type"].as_str() {
                Some("heading") if block["attrs"]["level"].as_u64() == Some(1) => {
                    now = own(block).unwrap_or(part);
                    true
                }
                Some("bibliography") if bibliography => {
                    now = part;
                    true
                }
                _ => false,
            }
        };
        if section && first_section.is_none() {
            first_section = Some(i);
        }
        out.push(now);
    }
    // Only a title before the first section: it goes on the same page.
    if let Some(i) = first_section
        && blocks[..i].iter().all(only_opens)
    {
        let columns = out[i];
        out[..i].fill(columns);
    }
    out
}

/// A title, a front page or an empty paragraph.
fn only_opens(block: &Value) -> bool {
    match block["type"].as_str() {
        Some("title" | "frontPage") => true,
        Some("paragraph") => block["content"].as_array().is_none_or(Vec::is_empty),
        _ => false,
    }
}

/// Whether block `i` is a page break right before a change of columns,
/// which starts a new page by itself.
pub fn break_is_done(blocks: &[Value], columns: &[u8], i: usize) -> bool {
    blocks[i]["type"] == "pageBreak" && columns.get(i + 1).is_some_and(|n| *n != columns[i])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn h1(columns: Value) -> Value {
        json!({"type": "heading", "attrs": {"level": 1, "columns": columns}})
    }
    fn mark(columns: Value) -> Value {
        json!({"type": "partStart", "attrs": {"kind": "appendix", "columns": columns}})
    }
    fn para() -> Value {
        json!({"type": "paragraph", "content": [{"type": "text", "text": "x"}]})
    }
    fn two() -> Layout {
        Layout::preset("journal")
    }

    #[test]
    fn a_heading_sets_only_its_own_section() {
        let blocks = [para(), h1(json!(1)), para(), h1(Value::Null), para()];
        assert_eq!(of_blocks(&blocks, &two(), false), [2, 1, 1, 2, 2]);
    }

    #[test]
    fn a_mark_sets_everything_after_it() {
        let blocks = [
            h1(Value::Null),
            mark(json!(1)),
            h1(Value::Null),
            h1(json!(3)),
            h1(Value::Null),
            mark(Value::Null),
            para(),
        ];
        assert_eq!(of_blocks(&blocks, &two(), false), [2, 1, 1, 3, 1, 2, 2]);
    }

    #[test]
    fn a_title_goes_with_the_first_section() {
        let title = json!({"type": "title"});
        let blocks = [title.clone(), h1(json!(1)), h1(Value::Null)];
        assert_eq!(of_blocks(&blocks, &two(), false), [1, 1, 2]);
        let blocks = [title, para(), h1(json!(1))];
        assert_eq!(of_blocks(&blocks, &two(), false), [2, 2, 1]);
    }

    #[test]
    fn only_a_printed_reference_list_is_a_section() {
        let blocks = [para(), h1(json!(1)), json!({"type": "bibliography"})];
        assert_eq!(of_blocks(&blocks, &two(), true), [2, 1, 2]);
        assert_eq!(of_blocks(&blocks, &two(), false), [2, 1, 1]);
    }

    #[test]
    fn numbers_out_of_range_are_ignored() {
        for bad in [json!(0), json!(9), json!("1"), json!(-1)] {
            assert_eq!(of_blocks(&[h1(bad)], &two(), false), [2]);
        }
    }
}
