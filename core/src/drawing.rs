//! Drawings (Insert → Drawing): flowcharts such as a STROBE or CONSORT
//! participant flow, drawn in Scrift and typeset by Typst as a vector
//! figure, in the document's own font.
//!
//! A drawing is stored as JSON on its figure (`attrs.drawing`):
//!
//! ```json
//! { "w": 420, "h": 300,
//!   "shapes": [{ "id": "a", "kind": "box", "x": 20, "y": 20, "w": 160, "h": 40,
//!                "text": "Assessed (n = 1 200)", "size": 10, "bold": false,
//!                "align": "center", "fill": "#ffffff", "stroke": "#000000",
//!                "line": 0.8, "radius": 3, "dash": false }],
//!   "links":  [{ "from": "a", "to": "b", "pts": [[100, 60], [100, 100]],
//!                "head": "end", "stroke": "#000000", "line": 0.8, "dash": false,
//!                "text": "" }] }
//! ```
//!
//! Lengths are points. The editor works out each arrow's path (`pts`) when
//! shapes move, so the PDF draws exactly what the editor shows. Everything
//! is checked here: numbers are clamped, colours must be `#rrggbb`, and
//! text is escaped, so a drawing can never inject Typst code.

use std::fmt::Write as _;

use serde_json::Value;

use crate::convert::{css_color, escape, fmt_num};

/// The most shapes and arrows a drawing may have.
const MAX_ITEMS: usize = 400;
/// The largest a drawing may be, in points (about 70 cm).
const MAX_SIZE: f64 = 2000.0;

fn num(v: &Value, default: f64, lo: f64, hi: f64) -> f64 {
    v.as_f64()
        .filter(|x| x.is_finite())
        .unwrap_or(default)
        .clamp(lo, hi)
}

fn color(v: &Value, default: Option<&str>) -> Option<String> {
    match v.as_str() {
        Some("") | Some("none") => None,
        Some(c) => css_color(c).or_else(|| default.and_then(css_color)),
        None => default.and_then(css_color),
    }
}

fn pt(v: f64) -> String {
    format!("{}pt", fmt_num(v))
}

/// The text of a shape or arrow as Typst markup: escaped, lines kept, at
/// most 2000 characters.
fn markup(text: &str) -> String {
    text.chars()
        .take(2000)
        .collect::<String>()
        .lines()
        .map(|l| escape(l.trim_end()))
        .collect::<Vec<_>>()
        .join(" \\ ")
}

/// Text formatted in parts (bold, italic, size, colour, highlight) as
/// Typst markup. Each run: `{"text", "b", "i", "size", "color", "hl"}`.
fn rich_markup(runs: &[Value]) -> String {
    let mut out = String::new();
    let mut total = 0;
    for r in runs.iter().take(500) {
        let raw = r["text"].as_str().unwrap_or("");
        total += raw.len();
        if total > 4000 {
            break;
        }
        // Lines inside a run end with a line break (`\`), as in `markup`.
        let text = raw.split('\n').map(escape).collect::<Vec<_>>().join(" \\ ");
        if text.is_empty() {
            continue;
        }
        let mut args = vec![];
        // Set only where the part differs from the box: bold in a plain box,
        // or plain in a bold one.
        match r["b"].as_bool() {
            Some(true) => args.push("weight: \"bold\"".to_string()),
            Some(false) => args.push("weight: \"regular\"".to_string()),
            None => {}
        }
        match r["i"].as_bool() {
            Some(true) => args.push("style: \"italic\"".to_string()),
            Some(false) => args.push("style: \"normal\"".to_string()),
            None => {}
        }
        if let Some(size) = r["size"].as_f64().filter(|v| v.is_finite()) {
            args.push(format!("size: {}", pt(size.clamp(5.0, 40.0))));
        }
        if let Some(c) = r["color"].as_str().and_then(css_color) {
            args.push(format!("fill: {c}"));
        }
        let mut piece = if args.is_empty() {
            text
        } else {
            format!("#text({})[{text}]", args.join(", "))
        };
        if let Some(h) = r["hl"].as_str().and_then(css_color) {
            piece = format!("#highlight(fill: {h})[{piece}]");
        }
        out.push_str(&piece);
    }
    out
}

fn stroke(line: f64, paint: &Option<String>, dash: bool) -> String {
    match paint {
        Some(p) if line > 0.0 => format!(
            "(thickness: {}, paint: {p}{})",
            pt(line),
            if dash { ", dash: \"dashed\"" } else { "" }
        ),
        _ => "none".to_string(),
    }
}

/// The size of a drawing in points: (width, height).
pub fn size(drawing: &Value) -> (f64, f64) {
    (
        num(&drawing["w"], 400.0, 20.0, MAX_SIZE),
        num(&drawing["h"], 300.0, 20.0, MAX_SIZE),
    )
}

/// The drawing as Typst code (no leading `#`): a box exactly as large as
/// the drawing, with everything placed inside. `None` if it isn't a
/// drawing at all.
pub fn to_typst(drawing: &Value) -> Option<String> {
    let shapes = drawing["shapes"].as_array()?;
    let links = drawing["links"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let (w, h) = size(drawing);
    let mut out = String::new();
    // Arrows first, so boxes (with their fill) sit on top of line ends.
    for link in links.iter().take(MAX_ITEMS) {
        write_link(&mut out, link);
    }
    for shape in shapes.iter().take(MAX_ITEMS) {
        write_shape(&mut out, shape);
    }
    Some(format!(
        "box(width: {}, height: {}, {{ set par(justify: false, first-line-indent: 0pt); set text(hyphenate: false); {out} }})",
        pt(w),
        pt(h)
    ))
}

fn write_shape(out: &mut String, s: &Value) {
    let kind = s["kind"].as_str().unwrap_or("box");
    let x = num(&s["x"], 0.0, -MAX_SIZE, MAX_SIZE);
    let y = num(&s["y"], 0.0, -MAX_SIZE, MAX_SIZE);
    let w = num(&s["w"], 120.0, 4.0, MAX_SIZE);
    let h = num(&s["h"], 40.0, 4.0, MAX_SIZE);
    let size = num(&s["size"], 10.0, 5.0, 40.0);
    let line = num(&s["line"], 0.8, 0.0, 6.0);
    let dash = s["dash"].as_bool() == Some(true);
    let bold = s["bold"].as_bool() == Some(true);
    let italic = s["italic"].as_bool() == Some(true);
    let align = match s["align"].as_str() {
        Some("left") => "left",
        Some("right") => "right",
        _ => "center",
    };
    let fill = color(&s["fill"], None);
    let paint = if kind == "text" {
        None
    } else {
        color(&s["stroke"], Some("#000000"))
    };
    let ink = color(&s["color"], Some("#000000")).unwrap_or_else(|| "black".into());
    let stroke = stroke(line, &paint, dash);
    let fill = fill.unwrap_or_else(|| "none".into());
    let text = match s["rich"].as_array() {
        Some(runs) if !runs.is_empty() => rich_markup(runs),
        _ => markup(s["text"].as_str().unwrap_or("")),
    };
    let mut text_args = format!("size: {}, fill: {ink}", pt(size));
    if bold {
        text_args.push_str(", weight: \"bold\"");
    }
    if italic {
        text_args.push_str(", style: \"italic\"");
    }
    let body = format!(
        "align({align} + horizon, block(width: 100%, align({align}, text({text_args})[{text}])))"
    );
    let inset = pt((size * 0.5).clamp(2.0, 10.0));
    let (wp, hp) = (pt(w), pt(h));
    let shape = match kind {
        "ellipse" => format!(
            "ellipse(width: {wp}, height: {hp}, fill: {fill}, stroke: {stroke}, inset: {inset}, {body})"
        ),
        "diamond" => {
            let (hw, hh) = (w / 2.0, h / 2.0);
            format!(
                "box(width: {wp}, height: {hp}, {{ place(top + left, polygon(fill: {fill}, stroke: {stroke}, ({}, 0pt), ({wp}, {}), ({}, {hp}), (0pt, {}))); place(top + left, dx: {}, box(width: {}, height: {hp}, {body})) }})",
                pt(hw),
                pt(hh),
                pt(hw),
                pt(hh),
                pt(w * 0.2),
                pt(w * 0.6),
            )
        }
        _ => {
            let radius = num(&s["radius"], 0.0, 0.0, 40.0);
            format!(
                "rect(width: {wp}, height: {hp}, radius: {}, fill: {fill}, stroke: {stroke}, inset: {inset}, {body})",
                pt(radius)
            )
        }
    };
    let _ = write!(
        out,
        "place(top + left, dx: {}, dy: {}, {shape}); ",
        pt(x),
        pt(y)
    );
}

fn write_link(out: &mut String, l: &Value) {
    let pts: Vec<(f64, f64)> = l["pts"]
        .as_array()
        .map(|a| {
            a.iter()
                .take(64)
                .filter_map(|p| {
                    let p = p.as_array()?;
                    Some((
                        num(p.first()?, 0.0, -MAX_SIZE, MAX_SIZE),
                        num(p.get(1)?, 0.0, -MAX_SIZE, MAX_SIZE),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    if pts.len() < 2 {
        return;
    }
    let line = num(&l["line"], 0.8, 0.2, 6.0);
    let paint = color(&l["stroke"], Some("#000000")).unwrap_or_else(|| "black".into());
    let dash = l["dash"].as_bool() == Some(true);
    let head = l["head"].as_str().unwrap_or("end");
    let stroke = stroke(line, &Some(paint.clone()), dash);
    // Arrow heads scale a little with the line.
    let len = (5.0 + line * 2.5).min(14.0);
    let half = len * 0.42;
    let mut pts = pts;
    let n = pts.len();
    let mut heads = Vec::new();
    if matches!(head, "end" | "both") {
        heads.push(arrow_head(&mut pts, n - 1, n - 2, len, half));
    }
    if matches!(head, "start" | "both") {
        heads.push(arrow_head(&mut pts, 0, 1, len, half));
    }
    for seg in pts.windows(2) {
        let ((x1, y1), (x2, y2)) = (seg[0], seg[1]);
        if (x1 - x2).abs() < 0.01 && (y1 - y2).abs() < 0.01 {
            continue;
        }
        let _ = write!(
            out,
            "place(top + left, line(start: ({}, {}), end: ({}, {}), stroke: {stroke})); ",
            pt(x1),
            pt(y1),
            pt(x2),
            pt(y2)
        );
    }
    for tri in heads.into_iter().flatten() {
        let v: Vec<String> = tri
            .iter()
            .map(|(x, y)| format!("({}, {})", pt(*x), pt(*y)))
            .collect();
        let _ = write!(
            out,
            "place(top + left, polygon(fill: {paint}, stroke: none, {})); ",
            v.join(", ")
        );
    }
    // A label at the middle of the arrow, on a white patch.
    let text = l["text"].as_str().unwrap_or("").trim();
    if !text.is_empty() {
        let (mx, my) = midpoint(&pts);
        let size = num(&l["size"], 9.0, 5.0, 30.0);
        let _ = write!(
            out,
            "place(top + left, dx: {}, dy: {}, place(center + horizon, box(fill: white, inset: 2pt, text(size: {})[{}]))); ",
            pt(mx),
            pt(my),
            pt(size),
            markup(text)
        );
    }
}

/// The triangle of an arrow head at `pts[tip]`, pointing away from
/// `pts[from]`; the line is shortened so it ends inside the head.
fn arrow_head(
    pts: &mut [(f64, f64)],
    tip: usize,
    from: usize,
    len: f64,
    half: f64,
) -> Option<[(f64, f64); 3]> {
    let (tx, ty) = pts[tip];
    let (fx, fy) = pts[from];
    let (dx, dy) = (tx - fx, ty - fy);
    let d = (dx * dx + dy * dy).sqrt();
    if d < 0.01 {
        return None;
    }
    let (ux, uy) = (dx / d, dy / d);
    let base = (tx - ux * len, ty - uy * len);
    let (px, py) = (-uy * half, ux * half);
    pts[tip] = (tx - ux * len * 0.7, ty - uy * len * 0.7);
    Some([
        (tx, ty),
        (base.0 + px, base.1 + py),
        (base.0 - px, base.1 - py),
    ])
}

/// The point halfway along a path.
fn midpoint(pts: &[(f64, f64)]) -> (f64, f64) {
    let lengths: Vec<f64> = pts
        .windows(2)
        .map(|s| ((s[1].0 - s[0].0).powi(2) + (s[1].1 - s[0].1).powi(2)).sqrt())
        .collect();
    let mut rest = lengths.iter().sum::<f64>() / 2.0;
    for (i, l) in lengths.iter().enumerate() {
        if rest <= *l && *l > 0.0 {
            let t = rest / l;
            let (a, b) = (pts[i], pts[i + 1]);
            return (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        }
        rest -= l;
    }
    pts[pts.len() / 2]
}

/// A drawing as a figure body sized to `width` (a Typst length such as
/// `100%`): it is scaled, text and all, like a picture, but only above its
/// own size when `enlarge` is set.
pub fn figure_body(drawing: &Value, width: &str, enlarge: bool) -> Option<String> {
    let code = to_typst(drawing)?;
    let (w, _) = size(drawing);
    let most = if enlarge { "" } else { "1.0, " };
    Some(format!(
        "block(width: {width}, layout(size => {{ let d = {code}; let r = calc.min({most}size.width / {}); align(center, scale(r * 100%, reflow: true, d)) }}))",
        pt(w)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn shapes_and_arrows_become_typst() {
        let d = json!({"w": 300, "h": 200, "shapes": [
            {"id": "a", "kind": "box", "x": 10, "y": 10, "w": 120, "h": 40, "text": "Assessed\n(n = 1 200)", "radius": 3},
            {"id": "b", "kind": "ellipse", "x": 10, "y": 100, "w": 120, "h": 40, "text": "End", "fill": "#e3f2fd"},
            {"id": "c", "kind": "diamond", "x": 160, "y": 60, "w": 100, "h": 60, "text": "OK?"},
            {"id": "d", "kind": "text", "x": 160, "y": 150, "w": 100, "h": 20, "text": "Note", "italic": true}
        ], "links": [{"from": "a", "to": "b", "pts": [[70, 50], [70, 100]], "head": "end", "text": "yes"}]});
        let code = to_typst(&d).unwrap();
        assert!(code.starts_with("box(width: 300pt, height: 200pt"));
        assert!(code.contains("rect(width: 120pt, height: 40pt, radius: 3pt"));
        assert!(
            code.contains("Assessed \\ (n = 1~200)"),
            "lines and a number kept whole"
        );
        assert!(code.contains("ellipse(") && code.contains("polygon("));
        assert!(code.contains("line(start: (70pt, 50pt)"));
        assert!(code.contains("[yes]"));
        assert!(code.contains("style: \"italic\""));
    }

    #[test]
    fn parts_of_the_text_can_be_formatted() {
        let d = json!({"w": 200, "h": 80, "shapes": [{"kind": "box", "x": 0, "y": 0, "w": 200, "h": 80, "text": "x",
            "rich": [{"text": "Participants", "b": true, "size": 12}, {"text": "\nN = 16 685 #x", "hl": "#fff59d"},
                     {"text": " data", "i": true, "color": "#901a1e"}, {"text": "bad", "color": "red); panic("}]}], "links": []});
        let code = to_typst(&d).unwrap();
        assert!(
            code.contains("#text(weight: \"bold\", size: 12pt)[Participants]"),
            "{code}"
        );
        assert!(
            code.contains("#highlight(fill: rgb(\"#fff59d\"))[ \\ N = 16~685 \\#x]"),
            "{code}"
        );
        assert!(code.contains("style: \"italic\", fill: rgb(\"#901a1e\"))[ data]"));
        assert!(!code.contains("panic"));
    }

    #[test]
    fn drawings_cannot_inject_typst() {
        let d = json!({"w": 1e9, "h": -5, "shapes": [
            {"kind": "box", "x": "a", "w": 1e30, "text": "#panic(\"x\") ] ) $ `", "fill": "red); panic(", "stroke": "#zzz"}
        ], "links": [{"pts": [[0, 0], [1, "x"], [5, 5]], "stroke": "\")", "text": "#x"}]});
        let code = to_typst(&d).unwrap();
        assert!(
            code.contains("\\#panic") && !code.contains(" #panic"),
            "text is escaped"
        );
        assert!(!code.contains("red); panic("));
        assert!(code.contains("width: 2000pt"), "size clamped");
        assert!(to_typst(&json!({"nothing": true})).is_none());
    }
}
