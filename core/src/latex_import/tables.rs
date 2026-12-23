//! Tables: columns, merged cells and rules.

use serde_json::{Value, json};

use super::figures::{Parts, TABULARS, tabular_args};
use super::text::Cur;
use super::words::*;
use super::{Importer, Marks, Out, look};

/// More columns or rows than this are not a table.
const MAX_COLUMNS: usize = 60;
const MAX_SPAN: usize = 1000;

/// A cell as written.
#[derive(Default)]
struct Cell {
    text: String,
    colspan: usize,
    rowspan: usize,
    align: Option<&'static str>,
    fill: Option<u32>,
}

/// A row, with the rules above it.
#[derive(Default)]
struct Row {
    cells: Vec<Cell>,
    /// `\hline` above.
    line: bool,
    /// `\midrule` above.
    midrule: bool,
}

impl Importer<'_, '_> {
    /// A table environment, or a table without one.
    pub(super) fn table(&mut self, env: &str, raw: &str, out: &mut Out) {
        // A table in a cell only breaks its lines.
        if self.in_cell {
            let mut cur = Cur::new(raw);
            if TABULARS.contains(&env) {
                tabular_args(env, &mut cur);
            }
            self.flow(&mut cur, out, &Marks::default());
            return;
        }
        let mut p = Parts::default();
        let mut place = String::new();
        let bare = env.trim_end_matches('*');
        if TABULARS.contains(&env) {
            if raw.contains("\\includegraphics") {
                let whole = format!("\\begin{{{env}}}{raw}\\end{{{env}}}");
                self.parts(&mut Cur::new(&whole), &mut p);
            } else {
                p.tables.push((env.into(), raw.into(), String::new()));
            }
            place = "h".into();
        } else {
            let mut cur = Cur::new(raw);
            place = cur.opt().unwrap_or(place);
            if bare == "wraptable" {
                cur.group();
                cur.opt();
                cur.group();
            }
            if bare == "threeparttable" {
                place = "h".into();
            }
            self.parts(&mut cur, &mut p);
        }
        let wide = env == "table*";
        if p.tables.is_empty() {
            return self.write_parts(p, &place, wide, out);
        }
        self.write_tables(p, &place, wide, bare == "sidewaystable", out);
    }

    pub(super) fn write_tables(
        &mut self,
        mut p: Parts,
        place: &str,
        wide: bool,
        landscape: bool,
        out: &mut Out,
    ) {
        out.end_paragraph();
        for q in std::mem::take(&mut p.own) {
            self.write_parts(q, place, wide, out);
        }
        let placement = self.placement(place, wide);
        // Lines under the table become its notes.
        for t in std::mem::take(&mut p.left).split("\n\n") {
            let t = self.plain(t);
            if !t.is_empty() {
                p.notes.push(t);
            }
        }
        let last = p.tables.len() - 1;
        for (i, (env, raw, sub)) in std::mem::take(&mut p.tables).into_iter().enumerate() {
            let mut raw = raw;
            if matches!(
                env.as_str(),
                "longtable" | "longtabu" | "xltabular" | "supertabular"
            ) {
                raw = self.long_table(&raw, &mut p);
            }
            let sub = self.inline(&sub);
            if !sub.is_empty() {
                out.blocks.push(json!({"type": "paragraph",
                    "attrs": {"textAlign": "center"}, "content": sub}));
            }
            let Some((table, grid)) = self.tabular(&env, &raw) else {
                continue;
            };
            self.report.tables += 1;
            let first = i == 0;
            let labels = if first { p.labels.clone() } else { vec![] };
            let label = self.label_for("tab", &labels);
            let caption = p.caption.take().filter(|_| first);
            let caption = caption.map(|c| self.inline(&c)).unwrap_or_default();
            let full = matches!(env.as_str(), "tabular*" | "tabularx" | "xltabular");
            let mut attrs = json!({
                "style": if grid { "grid" } else { "booktabs" },
                "captionPosition": if p.caption_first { "above" } else { "below" },
                "placement": placement,
                "fontSize": if p.small { "small" } else { "normal" },
                "width": if wide && self.columns > 1 {
                    "span"
                } else if full {
                    "full"
                } else {
                    "natural"
                },
                "label": label,
            });
            if env.starts_with("long") || env == "xltabular" {
                attrs["breakable"] = json!("yes");
            }
            if landscape {
                attrs["landscape"] = json!("yes");
            }
            if i == last && !p.notes.is_empty() {
                attrs["notes"] = json!(p.notes.join("\n"));
            }
            let mut c = json!({"type": "tableCaption"});
            if !caption.is_empty() {
                c["content"] = json!(caption);
            }
            out.blocks
                .push(json!({"type": "tableFigure", "attrs": attrs, "content": [table, c]}));
        }
        for (kind, _, raw) in p.code {
            self.code(kind, &raw, out);
        }
    }

    /// A long table holds its caption, and says its head and foot twice:
    /// for the first page and the others.
    fn long_table(&mut self, raw: &str, p: &mut Parts) -> String {
        let mut raw = raw.to_string();
        let head = raw
            .find("\\endfirsthead")
            .map(|i| (i, "\\endfirsthead"))
            .or_else(|| raw.find("\\endhead").map(|i| (i, "\\endhead")));
        if let Some((i, word)) = head {
            let mut body = &raw[i + word.len()..];
            for end in ["\\endhead", "\\endfoot", "\\endlastfoot"] {
                if let Some(j) = body.find(end) {
                    body = &body[j + end.len()..];
                }
            }
            raw = format!("{}\\midrule {body}", &raw[..i]);
        }
        // The caption stands in a row of its own.
        let mut text = String::new();
        let mut cur = Cur::new(&raw);
        while let Some(c) = cur.peek() {
            if c != '\\' {
                text.push(c);
                cur.bump();
                continue;
            }
            if cur.starts_with("\\caption") {
                cur.command();
                cur.opt();
                let (t, labels) = take_labels(&cur.arg());
                p.labels.extend(labels);
                p.caption_first |= p.caption.is_none() && text.matches("\\\\").count() < 2;
                p.caption.get_or_insert(t);
                let (_, labels) = {
                    cur.skip_all_space();
                    if cur.starts_with("\\label") {
                        cur.command();
                        (String::new(), vec![cur.arg()])
                    } else {
                        (String::new(), vec![])
                    }
                };
                p.labels.extend(labels.iter().map(|l| l.trim().to_string()));
                cur.skip_all_space();
                if cur.eat("\\\\") && cur.peek() == Some('[') {
                    cur.opt();
                }
                cur.eat("\\tabularnewline");
                continue;
            }
            text.extend(cur.bump());
            text.extend(cur.bump());
        }
        let (text, labels) = take_labels(&text);
        p.labels.extend(labels);
        text
    }

    /// The table itself, and whether it has lines all over.
    fn tabular(&mut self, env: &str, raw: &str) -> Option<(Value, bool)> {
        let mut cur = Cur::new(raw);
        let spec = tabular_args(env, &mut cur);
        let spec = match look::options(&spec)
            .into_iter()
            .find(|(k, _)| k == "colspec")
        {
            Some((_, v)) => v,
            None => spec,
        };
        let (columns, bars) = self.columns_of(&spec, 0);
        let body = rest(&mut cur);

        let mut rows: Vec<Row> = vec![];
        let mut lines = 0;
        let mut row = Row::default();
        for piece in split_top(&body, &["\\\\", "\\tabularnewline", "\\cr"]) {
            let mut cur = Cur::new(&piece);
            let fill = self.rules(&mut cur, &mut row);
            lines += usize::from(row.line || row.midrule);
            let text = rest(&mut cur);
            if text.trim().is_empty() {
                // Only rules: they belong to the next row.
                continue;
            }
            for t in split_top(&text, &["&"]) {
                let mut cell = self.cell(&t);
                cell.fill = cell.fill.or(fill);
                row.cells.push(cell);
            }
            rows.push(std::mem::take(&mut row));
        }
        if rows.is_empty() {
            return None;
        }

        // Header: down to the first `\midrule`, or the second `\hline`.
        let header = rows
            .iter()
            .skip(1)
            .position(|r| r.midrule)
            .or_else(|| rows.iter().skip(1).position(|r| r.line))
            .map(|i| i + 1)
            .filter(|h| *h <= 4)
            .unwrap_or(0);

        let ncols = rows
            .iter()
            .map(|r| r.cells.iter().map(|c| c.colspan).sum())
            .max()
            .unwrap_or(1)
            .max(columns.len())
            .clamp(1, MAX_COLUMNS);
        let count = rows.len();
        // How many more rows each column is covered by a cell above, and
        // which cell that is.
        let mut covered: Vec<(usize, (usize, usize))> = vec![(0, (0, 0)); ncols];
        let mut placed: Vec<Vec<Value>> = vec![];
        let below: Vec<bool> = (0..count)
            .map(|r| rows.get(r + 1).is_some_and(|n| n.line || n.midrule))
            .collect();
        for (r, row) in rows.into_iter().enumerate() {
            let is_head = r < header;
            // Merged cells stay on their side of the header line.
            let room = if is_head { header - r } else { count - r };
            let mut cells: Vec<Value> = vec![];
            let mut x = 0;
            for cell in row.cells {
                if x >= ncols {
                    break;
                }
                let span = cell.colspan.clamp(1, ncols - x);
                if (x..x + span).any(|i| covered[i].0 > 0) {
                    if cell.text.trim().is_empty() {
                        // The empty cell LaTeX wants under a merged one; a
                        // wide one can also reach past it.
                        for _ in covered[x..x + span].iter().filter(|c| c.0 == 0) {
                            cells.push(empty_cell(is_head));
                        }
                        x += span;
                        continue;
                    }
                    // There is text under it after all: the merged cell
                    // ends above this row.
                    for i in x..x + span {
                        if covered[i].0 > 0 {
                            let (pr, pc) = covered[i].1;
                            let origin: &mut Value = &mut placed[pr][pc];
                            origin["attrs"]["rowspan"] = json!(r - pr);
                            for c in covered.iter_mut().filter(|c| c.1 == (pr, pc)) {
                                c.0 = 0;
                            }
                        }
                    }
                }
                let down = cell.rowspan.clamp(1, room);
                for c in &mut covered[x..x + span] {
                    if down > 1 {
                        *c = (down, (r, cells.len()));
                    }
                }
                let align = cell
                    .align
                    .or_else(|| columns.get(x).copied().flatten())
                    .filter(|a| *a != "left");
                let mut attrs = json!({"colspan": span, "rowspan": down});
                if let Some(a) = align {
                    attrs["align"] = json!(a);
                }
                if let Some(f) = cell.fill.filter(|f| *f != 0xFFFFFF) {
                    attrs["background"] = json!(format!("#{f:06x}"));
                }
                let content = self.cell_blocks(&cell.text);
                cells.push(json!({
                    "type": if is_head { "tableHeader" } else { "tableCell" },
                    "attrs": attrs, "content": content}));
                x += span;
            }
            for c in &covered[x.min(ncols)..] {
                if c.0 == 0 {
                    cells.push(empty_cell(is_head));
                }
            }
            for c in &mut covered {
                c.0 = c.0.saturating_sub(1);
            }
            placed.push(cells);
        }
        let grid = bars > 0 && lines + 1 >= count;
        let rows: Vec<Value> = placed
            .into_iter()
            .enumerate()
            .map(|(r, cells)| {
                let mut row = json!({"type": "tableRow", "content": cells});
                if !grid && below[r] && r + 1 != header {
                    row["attrs"] = json!({"lineBelow": "0.5"});
                }
                row
            })
            .collect();
        Some((json!({"type": "table", "content": rows}), grid))
    }

    /// Takes the rules in front of a row. Gives the row's colour.
    fn rules(&mut self, cur: &mut Cur, row: &mut Row) -> Option<u32> {
        let mut fill = None;
        loop {
            cur.skip_all_space();
            if cur.peek() != Some('\\') {
                return fill;
            }
            let word: String = (1..)
                .map_while(|i| cur.at(i).filter(char::is_ascii_alphabetic))
                .collect();
            match word.as_str() {
                "hline" | "toprule" | "bottomrule" | "firsthline" | "lasthline" | "Xhline"
                | "hhline" | "specialrule" | "thickhline" | "Hline" => {
                    cur.command();
                    row.line = true;
                    match word.as_str() {
                        "toprule" | "bottomrule" => {
                            cur.opt();
                        }
                        "Xhline" | "hhline" => {
                            cur.arg();
                        }
                        "specialrule" => {
                            for _ in 0..3 {
                                cur.arg();
                            }
                        }
                        _ => {}
                    }
                }
                "midrule" => {
                    cur.command();
                    cur.opt();
                    row.midrule = true;
                }
                // Scrift draws the lines under merged header cells itself.
                "cmidrule" | "cline" | "addlinespace" | "morecmidrules" | "noalign"
                | "arrayrulecolor" | "endhead" | "endfoot" | "endfirsthead" | "endlastfoot"
                | "nopagebreak" | "pagebreak" | "rowstyle" | "rowfont" => {
                    cur.command();
                    cur.opt();
                    if word == "cmidrule" {
                        cur.delimited('(', ')');
                    }
                    if matches!(
                        word.as_str(),
                        "cmidrule"
                            | "cline"
                            | "noalign"
                            | "arrayrulecolor"
                            | "rowstyle"
                            | "rowfont"
                    ) {
                        cur.arg();
                    }
                }
                "rowcolor" => {
                    cur.command();
                    fill = self.fill(cur);
                }
                _ => return fill,
            }
        }
    }

    /// `[HTML]{EFEFEF}` or `{gray!20}`.
    fn fill(&mut self, cur: &mut Cur) -> Option<u32> {
        let model = cur.opt();
        let c = cur.arg();
        while cur.opt().is_some() {}
        match model {
            Some(m) => look::define_color(&m, &c),
            None => look::color(&c, &self.colors),
        }
    }

    fn cell(&mut self, raw: &str) -> Cell {
        let mut cell = Cell {
            colspan: 1,
            rowspan: 1,
            ..Default::default()
        };
        let mut text = raw.trim().to_string();
        // Each can stand inside the other.
        for _ in 0..4 {
            let mut cur = Cur::new(&text);
            if text.starts_with("\\multicolumn") {
                cur.command();
                let n = cur.arg().trim().parse().unwrap_or(1);
                cell.colspan = usize::clamp(n, 1, MAX_COLUMNS);
                let (spec, _) = self.columns_of(&cur.arg(), 0);
                cell.align = spec.first().copied().flatten().or(Some("left"));
                text = cur.arg();
                // What follows it in the cell stays.
                text.push_str(&rest(&mut cur));
            } else if text.starts_with("\\multirow") {
                cur.command();
                cur.opt();
                let n: f64 = cur.arg().trim().parse().unwrap_or(1.0);
                cell.rowspan = (n.max(1.0) as usize).min(MAX_SPAN);
                cur.opt();
                cur.arg();
                cur.opt();
                text = cur.arg();
                text.push_str(&rest(&mut cur));
            } else if text.starts_with("\\cellcolor") {
                cur.command();
                cell.fill = self.fill(&mut cur);
                text = rest(&mut cur);
            } else {
                break;
            }
            text = text.trim().to_string();
        }
        cell.text = text;
        cell
    }

    fn cell_blocks(&mut self, raw: &str) -> Vec<Value> {
        let before = std::mem::replace(&mut self.in_cell, true);
        let mut o = Out::default();
        self.flow(&mut Cur::new(raw), &mut o, &Marks::default());
        let blocks = o.finish();
        let simple = blocks.iter().all(|b| {
            matches!(
                b["type"].as_str(),
                Some("paragraph" | "bulletList" | "orderedList")
            )
        });
        let blocks = if simple {
            // The cell's own alignment counts.
            let mut blocks = blocks;
            for b in blocks.iter_mut().filter(|b| b["type"] == "paragraph") {
                if let Some(o) = b.as_object_mut() {
                    o.remove("attrs");
                }
            }
            blocks
        } else {
            let content = self.inline(raw);
            vec![json!({"type": "paragraph", "content": content})]
        };
        self.in_cell = before;
        if blocks.is_empty() {
            vec![json!({"type": "paragraph"})]
        } else {
            blocks
        }
    }

    /// The alignment of each column (`None`: as usual), and how many
    /// upright lines there are.
    fn columns_of(&mut self, spec: &str, depth: usize) -> (Vec<Option<&'static str>>, usize) {
        let mut cols = vec![];
        let mut bars = 0;
        let mut next = None;
        let mut cur = Cur::new(spec);
        while let Some(c) = cur.bump() {
            if cols.len() >= MAX_COLUMNS {
                break;
            }
            let own = next;
            if let Some(how) = self.column_types.get(&c).cloned()
                && depth < 4
            {
                if cur.peek() == Some('{') {
                    cur.arg();
                }
                let (part, _) = self.columns_of(&how, depth + 1);
                cols.extend(part.into_iter().map(|a| own.or(a)));
                next = None;
                continue;
            }
            match c {
                '|' => {
                    bars += 1;
                    continue;
                }
                '>' => {
                    let t = cur.arg();
                    if t.contains("\\centering") {
                        next = Some("center");
                    } else if t.contains("\\raggedleft") {
                        next = Some("right");
                    }
                    continue;
                }
                '<' | '@' | '!' => {
                    cur.arg();
                    continue;
                }
                '*' => {
                    let n: usize = cur.arg().trim().parse().unwrap_or(1);
                    let part = cur.arg();
                    if depth < 4 {
                        let (part, b) = self.columns_of(&part, depth + 1);
                        for _ in 0..n.min(MAX_COLUMNS) {
                            cols.extend(part.iter().copied());
                            bars += b;
                        }
                        cols.truncate(MAX_COLUMNS);
                    }
                    continue;
                }
                'p' | 'm' | 'b' | 'w' | 'W' | 'Q' => {
                    if matches!(c, 'w' | 'W') {
                        cur.arg();
                    }
                    let opts = cur.opt().unwrap_or_default();
                    if cur.peek() == Some('{') {
                        cur.arg();
                    }
                    let kind = opts.split(',').map(str::trim);
                    cols.push(
                        own.or(match kind.clone().find(|k| matches!(*k, "c" | "r")) {
                            Some("c") => Some("center"),
                            Some(_) => Some("right"),
                            None => None,
                        }),
                    );
                }
                'c' | 'C' => cols.push(own.or(Some("center"))),
                'r' | 'R' | 'S' | 's' | 'd' | 'D' | 'n' => {
                    if c == 'D' {
                        for _ in 0..3 {
                            cur.arg();
                        }
                    }
                    cur.opt();
                    cols.push(own.or(Some("right")));
                }
                c if c.is_alphabetic() => {
                    // `X[2,l]` and the author's own kinds of column.
                    cur.opt();
                    if cur.peek() == Some('{') {
                        cur.arg();
                    }
                    cols.push(own);
                }
                _ => continue,
            }
            next = None;
        }
        (cols, bars)
    }
}

fn empty_cell(header: bool) -> Value {
    json!({"type": if header { "tableHeader" } else { "tableCell" },
        "attrs": {"colspan": 1, "rowspan": 1}, "content": [{"type": "paragraph"}]})
}
