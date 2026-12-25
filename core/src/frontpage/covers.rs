//! The front pages with a design of their own: Frame, Overview, Notebook,
//! Side panel, Waves, Tiles, Photo and Poster, and the Assignment heading.
//!
//! Unlike the first templates they come with their own fonts and a second
//! colour, and the title shrinks until it fits its place. Sizes are given
//! for A4 and scaled to the width of the paper.

use std::fmt::Write as _;

use super::{Fields, Words, image_width, logo, m, own_page, picture, safe_src, supervisors};
use crate::convert::{escape, string_literal};
use crate::layout::{Layout, paper_cm};

const SANS: &str = "Source Sans 3";
const SERIF: &str = "Source Serif 4";
/// Text on white and on light colours.
const INK: &str = "rgb(\"#1b1e24\")";

/// `#rgb` or `#rrggbb` as `#rrggbb`; anything else is `fallback`.
fn hex(color: &str, fallback: &str) -> String {
    let h = color.trim().trim_start_matches('#');
    let h = if crate::convert::css_color(color).is_none() {
        fallback.trim_start_matches('#').to_string()
    } else if h.len() == 3 {
        h.chars().flat_map(|c| [c, c]).collect()
    } else {
        h.to_string()
    };
    format!("#{h}")
}

/// Relative luminance (WCAG), 0 for black and 1 for white.
fn luminance(hex: &str) -> f64 {
    let part = |i: usize| {
        let v = u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0) as f64 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5)
}

/// A chosen colour as Typst code, with what can be read on and beside it.
struct Paint {
    /// The colour.
    fill: String,
    /// Text on top of the colour: white or nearly black.
    on: &'static str,
    /// The colour as text on white: darker if it is too light to read.
    text: String,
}

impl Paint {
    fn new(color: &str, fallback: &str) -> Paint {
        let hex = hex(color, fallback);
        let lum = luminance(&hex);
        let fill = format!("rgb(\"{hex}\")");
        Paint {
            on: if lum > 0.3 { INK } else { "white" },
            text: if lum > 0.5 {
                format!("{fill}.darken(60%)")
            } else if lum > 0.2 {
                format!("{fill}.darken(35%)")
            } else {
                fill.clone()
            },
            fill,
        }
    }
}

struct Cover<'a> {
    f: &'a Fields,
    w: &'a Words,
    /// Main and second colour.
    c: Paint,
    a: Paint,
    /// Paper size in cm, and its width compared with A4.
    width: f64,
    height: f64,
    scale: f64,
    /// `font: …, ` for text and for the title; empty: the document's.
    font: String,
    title_font: String,
}

/// The front page as Typst markup.
pub(super) fn to_typst(
    template: &str,
    f: &Fields,
    layout: &Layout,
    w: &Words,
    document_title_font: &str,
) -> String {
    let (color, accent) = super::colors(template);
    let (width, height) = paper_cm(&layout.paper);
    let own = match template {
        "frame" | "overview" | "notebook" => SERIF,
        "assignment" => "",
        _ => SANS,
    };
    let (font, title_font) = if own.is_empty() || f.font == "document" {
        (String::new(), document_title_font.to_string())
    } else {
        let font = format!("font: {}, ", string_literal(own));
        (font.clone(), font)
    };
    let cover = Cover {
        f,
        w,
        c: Paint::new(&f.color, color),
        a: Paint::new(&f.accent, accent),
        width,
        height,
        scale: width / 21.0,
        font,
        title_font,
    };
    match template {
        "frame" => cover.frame(),
        "overview" => cover.overview(),
        "notebook" => cover.notebook(),
        "panel" => cover.panel(),
        "waves" => cover.waves(),
        "tiles" => cover.tiles(),
        "photo" => cover.photo(),
        "poster" => cover.poster(),
        _ => cover.assignment(layout),
    }
}

impl Cover<'_> {
    /// A length given for A4.
    fn cm(&self, v: f64) -> String {
        format!("{:.3}cm", v * self.scale)
    }

    fn pt(&self, v: f64) -> String {
        format!("{:.2}pt", v * self.scale)
    }

    fn page(&self, margin: &str, background: &str, body: &str) -> String {
        format!(
            "#page(header: none, footer: none, numbering: none, columns: 1, margin: {margin}, background: {{ {background} }})[\n#set par(justify: false, first-line-indent: 0pt, leading: 0.6em, spacing: 0.9em)\n#set text({}size: {}, hyphenate: false, fill: {INK})\n{body}]\n#counter(page).update(1)\n",
            self.font,
            self.pt(11.5),
        )
    }

    /// Text of a field with the given size and extras, after a gap (cm).
    /// Nothing if the field is empty.
    fn text(&self, text: &str, gap: f64, size: f64, extra: &str) -> String {
        if text.trim().is_empty() {
            return String::new();
        }
        self.markup(&m(text), gap, size, extra)
    }

    fn markup(&self, markup: &str, gap: f64, size: f64, extra: &str) -> String {
        if markup.is_empty() {
            return String::new();
        }
        format!(
            "#v({}, weak: true)\n#text(size: {}{}{extra})[{markup}]\n",
            self.cm(gap),
            self.pt(size),
            if extra.is_empty() { "" } else { ", " },
        )
    }

    /// The kind of document in spaced capitals.
    fn kind(&self, gap: f64, extra: &str) -> String {
        if self.f.kind.is_empty() {
            return String::new();
        }
        self.markup(
            &format!("#upper[{}]", m(&self.f.kind)),
            gap,
            11.0,
            &format!("tracking: 0.12em, weight: \"semibold\", {extra}"),
        )
    }

    /// The title, as large as fits: at most `size` pt and `height` cm, and
    /// no word wider than the line.
    fn title(&self, gap: f64, size: f64, height: f64, extra: &str) -> String {
        if self.f.title.is_empty() {
            return String::new();
        }
        let words: String = self
            .f
            .title
            .split_whitespace()
            .fold(String::new(), |s, x| s + &format!("[{}], ", escape(x)));
        format!(
            "#v({gap}, weak: true)\n#layout(room => {{\n  let set-in(size, it) = text({font}size: size, {extra}, par(leading: 0.38em, it))\n  let size = {size}\n  let title = [{title}]\n  while size > 13pt and (measure(set-in(size, title), width: room.width).height > {height} or ({words}).any(w => measure(set-in(size, w)).width > room.width)) {{ size -= 1pt }}\n  block(width: 100%, set-in(size, title))\n}})\n",
            gap = self.cm(gap),
            font = self.title_font,
            size = self.pt(size),
            height = self.cm(height),
            title = m(&self.f.title),
        )
    }

    /// Supervisors, date and other details, a line each.
    fn details(&self) -> String {
        [
            supervisors(self.f, self.w),
            m(&self.f.date),
            m(&self.f.note),
        ]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" \\ ")
    }

    /// The logo on a line of its own at the top.
    fn logo_line(&self, default: &str, on_colour: bool) -> String {
        let Some(l) = self.logo(1.9, on_colour) else {
            return String::new();
        };
        let at = match self.f.logo_place.as_str() {
            p @ ("left" | "right" | "center") => p,
            _ => default,
        };
        format!("#align({at}, {l})\n")
    }

    /// The logo; on a colour it gets a white ground, as most are made for.
    fn logo(&self, height: f64, on_colour: bool) -> Option<String> {
        let l = logo(self.f, &self.cm(height))?;
        Some(if on_colour {
            format!(
                "box(fill: white, inset: {}, radius: 2pt, {l})",
                self.cm(0.25)
            )
        } else {
            l
        })
    }

    fn has_picture(&self) -> bool {
        safe_src(&self.f.image).is_some()
    }

    /// The picture in the space that is left, smaller if there is little of
    /// it and left out if there is none. Without a picture, just the space.
    fn middle(&self, max_height: f64, after: &str) -> String {
        let Some(src) = safe_src(&self.f.image) else {
            return format!("#v({after})\n");
        };
        format!(
            "#v({gap}, weak: true)\n#block(width: 100%, height: 1fr, layout(room => {{\n  let im = image({src}, width: {width})\n  let most = calc.min({max}, room.height)\n  if most > 1cm {{ align(center + horizon, if measure(im, width: room.width).height > most {{ image({src}, height: most) }} else {{ im }}) }}\n}}))\n#v({gap}, weak: true)\n",
            gap = self.cm(0.6),
            src = string_literal(src),
            width = image_width(&self.f.image_size),
            max = self.cm(max_height),
        )
    }

    /// Details to the left and the logo at the bottom right.
    fn foot(&self, left: &str) -> String {
        format!(
            "#grid(columns: (1fr, auto), column-gutter: 0.6cm, align: bottom, [\n{left}], {})\n",
            self.logo(1.9, false).unwrap_or_else(|| "[]".into())
        )
    }

    /// A double frame with corner pieces, everything centred.
    fn frame(&self) -> String {
        let f = self.f;
        let (c, a) = (&self.c, &self.a);
        let mut art = String::new();
        for (inset, stroke) in [(1.2, 2.2), (1.45, 0.6)] {
            let _ = write!(
                art,
                "place(center + horizon, rect(width: 100% - {0}, height: 100% - {0}, stroke: {1} + {2})); ",
                self.cm(inset * 2.0),
                self.pt(stroke),
                c.fill
            );
        }
        // A square and a smaller one inside it on every corner.
        for (corner, sx, sy) in [
            ("top + left", 1.0, 1.0),
            ("top + right", -1.0, 1.0),
            ("bottom + left", 1.0, -1.0),
            ("bottom + right", -1.0, -1.0),
        ] {
            for (at, size, fill) in [
                (0.8, 1.3, "white"),
                (0.95, 1.0, &*c.fill),
                (1.2, 0.5, &*a.fill),
            ] {
                let _ = write!(
                    art,
                    "place({corner}, dx: {}, dy: {}, square(size: {}, fill: {fill})); ",
                    self.cm(at * sx),
                    self.cm(at * sy),
                    self.cm(size)
                );
            }
        }
        let ornament = format!(
            "#v({gap}, weak: true)\n#grid(columns: 3, column-gutter: {g}, align: horizon, line(length: {l}, stroke: 0.8pt + {a}), rotate(45deg, square(size: {d}, fill: {a})), line(length: {l}, stroke: 0.8pt + {a}))\n",
            gap = self.cm(0.9),
            g = self.cm(0.3),
            l = self.cm(2.4),
            d = self.cm(0.22),
            a = a.fill
        );
        let body = format!(
            "#set align(center)\n{logo}{inst}#v({lift})\n{kind}{title}{ornament}{sub}{authors}{middle}{details}",
            logo = self.logo_line("center", false),
            inst = if f.institution.is_empty() {
                String::new()
            } else {
                self.markup(
                    &format!("#smallcaps[{}]", m(&f.institution)),
                    0.6,
                    13.5,
                    "tracking: 0.04em",
                )
            },
            lift = if self.has_picture() { "0.2fr" } else { "1fr" },
            kind = self.kind(0.9, &format!("fill: {}", a.text)),
            title = self.title(
                0.7,
                36.0,
                6.5,
                &format!("weight: \"bold\", fill: {}", c.text)
            ),
            sub = self.text(&f.subtitle, 0.9, 15.0, "style: \"italic\""),
            authors = self.text(&f.authors, 1.5, 15.0, ""),
            middle = self.middle(6.5, "1.3fr"),
            details = self.markup(&self.details(), 0.4, 11.0, ""),
        );
        self.page(
            &format!("(x: {}, y: {})", self.cm(3.2), self.cm(2.9)),
            &art,
            &body,
        )
    }

    /// The title at the top and the details in a ruled list at the bottom.
    fn overview(&self) -> String {
        let f = self.f;
        let w = self.w;
        let (c, a) = (&self.c, &self.a);
        let art = format!(
            "place(top + left, rect(width: 100%, height: {}, fill: {})); place(top + left, dx: {}, rect(width: {}, height: {}, fill: {}))",
            self.cm(0.55),
            c.fill,
            self.cm(2.4),
            self.cm(3.2),
            self.cm(1.0),
            a.fill
        );
        let lines = |text: &str| text.lines().filter(|l| !l.trim().is_empty()).count();
        let one_or = |text: &str, one: &'static str, many: &'static str| {
            if lines(text) > 1 { many } else { one }
        };
        let mut rows: Vec<(&str, &str)> =
            vec![(one_or(&f.authors, w.author, w.authors), f.authors.as_str())];
        if f.show_supervisors {
            rows.push((
                one_or(&f.supervisor, w.supervisor, w.supervisors),
                &f.supervisor,
            ));
            rows.push((
                one_or(&f.cosupervisor, w.cosupervisor, w.cosupervisors),
                &f.cosupervisor,
            ));
        }
        rows.push((w.institution, &f.institution));
        rows.push((w.date, &f.date));
        rows.push((w.details, &f.note));
        let mut cells = String::new();
        for (label, text) in rows {
            if !text.is_empty() {
                let _ = writeln!(
                    cells,
                    "  text(fill: {}, weight: \"semibold\")[{label}], [{}],",
                    a.text,
                    m(text)
                );
            }
        }
        let list = if cells.is_empty() {
            String::new()
        } else {
            format!(
                "#grid(columns: ({}, 1fr), inset: (x: 0pt, y: {}), stroke: (top: 0.7pt + {}),\n{cells})\n",
                self.cm(4.2),
                self.cm(0.27),
                c.fill
            )
        };
        let body = format!(
            "{logo}{kind}{title}{sub}{middle}{list}",
            logo = self.logo_line("right", false),
            kind = self.kind(0.9, &format!("fill: {}", a.text)),
            title = self.title(
                0.6,
                46.0,
                8.0,
                &format!("weight: \"bold\", fill: {}", c.text)
            ),
            sub = self.text(&f.subtitle, 0.8, 18.0, "fill: luma(30%)"),
            middle = self.middle(7.0, "1fr"),
        );
        self.page(
            &format!(
                "(x: {}, top: {}, bottom: {})",
                self.cm(2.4),
                self.cm(2.6),
                self.cm(2.2)
            ),
            &art,
            &body,
        )
    }

    /// The cover of a notebook: a dotted colour, a spine and a label.
    fn notebook(&self) -> String {
        let f = self.f;
        let (c, a) = (&self.c, &self.a);
        let step = self.cm(0.6);
        let art = format!(
            "place(top + left, rect(width: 100%, height: 100%, fill: {fill})); place(top + left, rect(width: 100%, height: 100%, fill: tiling(size: ({step}, {step}), place(center + horizon, circle(radius: {dot}, fill: {on}.transparentize(72%)))))); place(top + left, rect(width: {spine}, height: 100%, fill: {accent})); place(top + left, dx: {spine}, line(angle: 90deg, length: 100%, stroke: (paint: {on}.transparentize(35%), thickness: {thick}, dash: \"dashed\")))",
            fill = c.fill,
            on = c.on,
            dot = self.cm(0.055),
            spine = self.cm(1.7),
            accent = a.fill,
            thick = self.pt(1.4),
        );
        let label = format!(
            "#set align(center)\n{logo}{inst}{kind}{title}{sub}#v({gap}, weak: true)\n#line(length: 35%, stroke: 1.2pt + {rule})\n{authors}{pic}{details}",
            logo = self
                .logo(1.7, false)
                .map(|l| format!("#{l}\n"))
                .unwrap_or_default(),
            inst = self.text(&f.institution, 0.5, 11.5, "fill: luma(30%)"),
            kind = self.kind(1.1, &format!("fill: {}", c.text)),
            title = self.title(
                0.6,
                32.0,
                if self.has_picture() { 3.8 } else { 6.5 },
                "weight: \"bold\""
            ),
            sub = self.text(&f.subtitle, 0.6, 14.0, "style: \"italic\""),
            gap = self.cm(0.9),
            rule = c.fill,
            authors = self.text(&f.authors, 0.9, 14.0, ""),
            pic = picture(f, &self.cm(4.5))
                .map(|p| format!("#v({}, weak: true)\n{p}\n", self.cm(0.9)))
                .unwrap_or_default(),
            details = self.markup(&self.details(), 0.9, 10.5, "fill: luma(30%)"),
        );
        // A label too tall for the page is made smaller.
        let paper = "rgb(\"#fffdf6\")";
        let body = format!(
            "#v(1fr)\n#layout(room => {{\n  let label = block(width: 100%, fill: {paper}, radius: {r}, inset: {i})[#block(width: 100%, stroke: 1pt + {c}, radius: {r2}, inset: (x: {x}, y: {y}))[\n{label}]]\n  let tall = measure(label, width: room.width).height\n  if tall > room.height {{ align(center, scale(room.height / tall * 99%, reflow: true, block(width: room.width, label))) }} else {{ label }}\n}})\n#v(1.7fr)\n",
            r = self.cm(0.25),
            r2 = self.cm(0.12),
            i = self.cm(0.25),
            c = c.fill,
            x = self.cm(1.0),
            y = self.cm(1.1),
        );
        self.page(
            &format!(
                "(left: {}, right: {}, y: {})",
                self.cm(4.0),
                self.cm(2.3),
                self.cm(1.5)
            ),
            &art,
            &body,
        )
    }

    /// A coloured panel with the details beside a large title.
    fn panel(&self) -> String {
        let f = self.f;
        let (c, a) = (&self.c, &self.a);
        let side = 6.8;
        let r = 3.1;
        // Two half circles on the edge of the panel.
        let art = format!(
            "place(top + left, rect(width: {side}, height: 100%, fill: {c})); place(top + left, dx: {x}, dy: {y}, circle(radius: {r}, fill: {a})); place(top + left, dx: {x}, dy: {y}, block(width: {r}, height: {d}, clip: true, place(top + left, circle(radius: {r}, fill: {c}.mix({a})))))",
            side = self.cm(side),
            c = c.fill,
            a = a.fill,
            x = self.cm(side - r),
            y = self.cm(3.7),
            r = self.cm(r),
            d = self.cm(r * 2.0),
        );
        let mut left = String::new();
        let _ = write!(
            left,
            "#set text(fill: {})\n{}#v(1fr)\n{}{}",
            c.on,
            self.logo(1.7, true)
                .map(|l| format!("#{l}\n"))
                .unwrap_or_default(),
            self.text(&f.institution, 0.0, 11.5, "weight: \"semibold\""),
            self.markup(&self.details(), 0.8, 10.5, ""),
        );
        let right = format!(
            "#v({top})\n{kind}{title}{sub}{authors}{middle}",
            top = self.cm(9.4),
            kind = self.kind(0.0, &format!("fill: {}", c.text)),
            title = self.title(0.6, 42.0, 8.0, "weight: \"bold\""),
            sub = self.text(&f.subtitle, 0.7, 16.0, "fill: luma(30%)"),
            authors = self.text(&f.authors, 1.4, 15.0, "weight: \"semibold\""),
            middle = self.middle(6.0, "1fr"),
        );
        let body = format!(
            "#grid(columns: ({side}, 1fr), rows: 100%, block(width: 100%, height: 100%, inset: (left: {e}, right: {i}, top: {t}, bottom: {b}))[\n{left}], block(width: 100%, height: 100%, inset: (left: {l}, right: {e2}, top: {t}, bottom: {b}))[\n{right}])\n",
            side = self.cm(side),
            e = self.cm(1.2),
            i = self.cm(0.7),
            l = self.cm(1.2),
            e2 = self.cm(1.8),
            t = self.cm(1.2),
            b = self.cm(1.8),
        );
        self.page("0pt", &art, &body)
    }

    /// The title over layered waves; the details are on the lowest one.
    fn waves(&self) -> String {
        let f = self.f;
        let (c, a) = (&self.c, &self.a);
        let (w, h) = (self.width / self.scale, self.height / self.scale);
        // Distance from the bottom, height, length and phase of each wave,
        // and how much of the main colour it has.
        let layers = [
            (12.4, 1.1, 1.0, 0.4, "20%", 55),
            (10.9, 0.9, 1.35, 2.3, "0%", 0),
            (9.3, 1.0, 0.9, 4.2, "50%", 0),
            (7.4, 0.7, 1.2, 0.9, "100%", 0),
        ];
        let mut art = String::new();
        for (up, amp, freq, phase, main, light) in layers {
            let mut points = String::new();
            let steps = 60;
            for i in 0..=steps {
                let x = w * i as f64 / steps as f64;
                let y = h - up
                    + amp * (x / w * std::f64::consts::TAU * freq + phase).sin()
                    + 0.3 * amp * (x / w * std::f64::consts::TAU * freq * 2.1 + phase).sin();
                let _ = write!(
                    points,
                    "curve.{}(({}, {})), ",
                    if i == 0 { "move" } else { "line" },
                    self.cm(x),
                    self.cm(y)
                );
            }
            let _ = write!(
                art,
                "place(top + left, curve(fill: color.mix(({}, {main}), ({}, 100% - {main})).lighten({light}%), {points}curve.line(({}, {})), curve.line((0cm, {})), curve.close())); ",
                c.fill,
                a.fill,
                self.cm(w),
                self.cm(h),
                self.cm(h),
            );
        }
        let body = format!(
            "{logo}{kind}{title}{sub}{authors}{inst}{middle}#block(width: 100%)[\n#set text(fill: {on})\n{details}]\n",
            logo = self.logo_line("right", false),
            kind = self.kind(0.8, &format!("fill: {}", a.text)),
            title = self.title(
                0.6,
                46.0,
                6.0,
                &format!("weight: \"bold\", fill: {}", c.text)
            ),
            sub = self.text(&f.subtitle, 0.7, 18.0, "fill: luma(30%)"),
            authors = self.text(&f.authors, 1.2, 15.0, "weight: \"semibold\""),
            inst = self.text(&f.institution, 0.4, 11.5, "fill: luma(30%)"),
            middle = self.middle(6.0, "1fr"),
            on = c.on,
            details = self.markup(&self.details(), 0.0, 11.5, ""),
        );
        self.page(
            &format!(
                "(x: {}, top: {}, bottom: {})",
                self.cm(2.3),
                self.cm(2.3),
                self.cm(2.0)
            ),
            &art,
            &body,
        )
    }

    /// A pattern of geometric tiles above the title.
    fn tiles(&self) -> String {
        let f = self.f;
        let (c, a) = (&self.c, &self.a);
        // Each tile: shape, its colour and the ground's. Shapes: 1–4 a
        // quarter circle around a corner, o a disc, / and \ a triangle,
        // = stripes, . nothing. Colours: c and a, C and A light, w white.
        const TILES: [[&str; 6]; 4] = [
            ["1cA", "oaC", "3cw", ".cc", "2aC", "/cA"],
            ["=cw", "4ac", "1Cc", "oCa", "\\cC", "3aw"],
            ["2cC", "/aw", "oAc", "4cA", "=aw", "1ac"],
            [".aa", "3Cc", "2aA", "1cw", "ocA", "4Ca"],
        ];
        let rows = if self.has_picture() { 2 } else { 4 };
        let side = 21.0 / 6.0;
        let paint = |k: char| match k {
            'c' => c.fill.clone(),
            'a' => a.fill.clone(),
            'C' => format!("{}.lighten(82%)", c.fill),
            'A' => format!("{}.lighten(72%)", a.fill),
            _ => "white".into(),
        };
        let mut art = String::new();
        for (y, row) in TILES.iter().take(rows).enumerate() {
            for (x, tile) in row.iter().enumerate() {
                let k: Vec<char> = tile.chars().collect();
                let (fill, ground) = (paint(k[1]), paint(k[2]));
                let s = self.cm(side);
                let quarter = |dx: f64, dy: f64| {
                    format!(
                        "place(top + left, dx: {}, dy: {}, circle(radius: {s}, fill: {fill}))",
                        self.cm(dx * side),
                        self.cm(dy * side)
                    )
                };
                let shape = match k[0] {
                    '1' => quarter(-1.0, -1.0),
                    '2' => quarter(0.0, -1.0),
                    '3' => quarter(0.0, 0.0),
                    '4' => quarter(-1.0, 0.0),
                    'o' => format!(
                        "place(center + horizon, circle(radius: {}, fill: {fill}))",
                        self.cm(side * 0.34)
                    ),
                    '/' => format!(
                        "place(top + left, polygon(fill: {fill}, (0cm, {s}), ({s}, 0cm), ({s}, {s})))"
                    ),
                    '\\' => format!(
                        "place(top + left, polygon(fill: {fill}, (0cm, 0cm), ({s}, {s}), (0cm, {s})))"
                    ),
                    '=' => (0..4)
                        .map(|i| {
                            format!(
                                "place(top + left, dy: {}, rect(width: 100%, height: {}, fill: {fill}))",
                                self.cm(side * i as f64 / 4.0),
                                self.cm(side / 8.0)
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("; "),
                    _ => "none".into(),
                };
                let _ = write!(
                    art,
                    "place(top + left, dx: {}, dy: {}, block(width: {over}, height: {over}, fill: {ground}, clip: true, {{ {shape} }})); ",
                    self.cm(x as f64 * side),
                    self.cm(y as f64 * side),
                    // A little overlap, so no seams show between tiles.
                    over = self.cm(side + 0.02)
                );
            }
        }
        let body = format!(
            "{kind}{title}{sub}{middle}{foot}",
            kind = self.kind(0.0, &format!("fill: {}", a.text)),
            title = self.title(
                0.5,
                40.0,
                5.0,
                &format!("weight: \"bold\", fill: {}", c.text)
            ),
            sub = self.text(&f.subtitle, 0.6, 17.0, "fill: luma(30%)"),
            middle = self.middle(6.0, "1fr"),
            foot = self.foot(&self.who(11.5)),
        );
        self.page(
            &format!(
                "(x: {}, top: {}, bottom: {})",
                self.cm(2.2),
                self.cm(rows as f64 * side + 1.3),
                self.cm(1.9)
            ),
            &art,
            &body,
        )
    }

    /// Authors, institution and details, one after the other.
    fn who(&self, size: f64) -> String {
        format!(
            "{}{}{}",
            self.text(&self.f.authors, 0.0, size + 3.0, "weight: \"semibold\""),
            self.text(&self.f.institution, 0.35, size, ""),
            self.markup(&self.details(), 0.5, size - 0.5, "fill: luma(30%)"),
        )
    }

    /// The picture across the top with the title on a panel over its edge.
    /// Without a picture there is a drawn landscape.
    fn photo(&self) -> String {
        let f = self.f;
        let (c, a) = (&self.c, &self.a);
        let h = self.height / self.scale;
        let share = match f.image_size.as_str() {
            "small" => 0.38,
            "large" => 0.55,
            _ => 0.48,
        };
        // Room below for a long title and many details, also on Letter.
        let high = (h * share).min(h - 13.9);
        let inside = match safe_src(&f.image) {
            Some(src) => format!(
                "image({}, width: 100%, height: 100%, fit: \"cover\")",
                string_literal(src)
            ),
            None => {
                let ridge = |fill: String, points: &[(f64, f64)]| {
                    let p: String = points.iter().fold(String::new(), |s, (x, y)| {
                        s + &format!("({:.1}%, {:.1}%), ", x, y)
                    });
                    format!("place(top + left, polygon(fill: {fill}, {p}(100%, 100%), (0%, 100%)))")
                };
                [
                    format!(
                        "place(top + left, dx: 62%, dy: 14%, circle(radius: {}, fill: {}))",
                        self.cm(1.9),
                        a.fill
                    ),
                    ridge(
                        format!("{}.lighten(55%)", c.fill),
                        &[
                            (0.0, 62.0),
                            (16.0, 40.0),
                            (30.0, 58.0),
                            (49.0, 26.0),
                            (68.0, 55.0),
                            (82.0, 42.0),
                            (100.0, 64.0),
                        ],
                    ),
                    ridge(
                        format!("{}.lighten(28%)", c.fill),
                        &[
                            (0.0, 78.0),
                            (22.0, 57.0),
                            (38.0, 74.0),
                            (64.0, 48.0),
                            (86.0, 72.0),
                            (100.0, 60.0),
                        ],
                    ),
                ]
                .join("; ")
            }
        };
        let art = format!(
            "place(top + left, block(width: 100%, height: {}, clip: true, fill: {}.lighten(80%), {{ {inside} }}))",
            self.cm(high),
            a.fill
        );
        let title = format!(
            "#block(width: 88%, fill: {c}, inset: (x: {x}, y: {y}), stroke: (left: {bar} + {a}))[\n#set text(fill: {on})\n{kind}{title}{sub}]\n",
            c = c.fill,
            x = self.cm(1.1),
            y = self.cm(1.1),
            bar = self.cm(0.3),
            a = a.fill,
            on = c.on,
            kind = self.kind(0.0, ""),
            title = self.title(
                0.5,
                36.0,
                if f.image_size == "large" { 4.0 } else { 5.5 },
                "weight: \"bold\""
            ),
            sub = self.text(&f.subtitle, 0.6, 15.5, ""),
        );
        let body = format!("{title}#v(1fr)\n{}", self.foot(&self.who(11.5)));
        self.page(
            &format!(
                "(x: {}, top: {}, bottom: {})",
                self.cm(2.0),
                self.cm(high - 2.6),
                self.cm(1.9)
            ),
            &art,
            &body,
        )
    }

    /// The whole page in colour with a very large title.
    fn poster(&self) -> String {
        let f = self.f;
        let (c, a) = (&self.c, &self.a);
        // Rings running out of the page at the bottom right.
        let mut art = format!(
            "place(top + left, rect(width: 100%, height: 100%, fill: {})); ",
            c.fill
        );
        for r in [9.0, 6.6, 4.2] {
            let _ = write!(
                art,
                "place(bottom + right, dx: {0}, dy: {0}, circle(radius: {1}, stroke: {2} + {3})); ",
                self.cm(r - 1.0),
                self.cm(r),
                self.cm(1.1),
                a.fill
            );
        }
        let kind = if f.kind.is_empty() {
            String::new()
        } else {
            format!(
                "#v({}, weak: true)\n#box(fill: {}, inset: (x: {}, y: {}))[#text(size: {}, weight: \"bold\", fill: {})[{}]]\n",
                self.cm(0.8),
                a.fill,
                self.cm(0.35),
                self.cm(0.25),
                self.pt(13.0),
                a.on,
                m(&f.kind)
            )
        };
        let who = format!(
            "{}{}{}",
            self.text(&f.authors, 0.0, 17.0, "weight: \"bold\""),
            self.text(&f.institution, 0.35, 12.0, ""),
            self.markup(&self.details(), 0.6, 11.5, ""),
        );
        let body = format!(
            "#set text(fill: {on})\n{logo}{kind}{title}{sub}{middle}#block(width: 50%)[\n{who}]\n",
            on = c.on,
            logo = self.logo_line("left", true),
            title = self.title(
                0.8,
                72.0,
                if self.has_picture() { 8.0 } else { 12.0 },
                "weight: \"bold\""
            ),
            sub = self.text(&f.subtitle, 0.9, 20.0, ""),
            middle = self.middle(6.0, "1fr"),
        );
        self.page(
            &format!("(x: {}, y: {})", self.cm(1.9), self.cm(1.9)),
            &art,
            &body,
        )
    }

    /// A heading for a short paper, on the first page above the text.
    fn assignment(&self, layout: &Layout) -> String {
        debug_assert!(!own_page("assignment"));
        let f = self.f;
        let (c, a) = (&self.c, &self.a);
        let size = |text: String, size: &str, extra: &str| {
            if text.is_empty() {
                String::new()
            } else {
                format!("#text(size: {size}, {extra})[{text}]")
            }
        };
        let or_empty = |s: &str| {
            if s.is_empty() {
                "[]".to_string()
            } else {
                format!("[{s}]")
            }
        };
        let mut b = String::new();
        let logo = logo(f, "1.2cm");
        if logo.is_some() || !f.institution.is_empty() || !f.date.is_empty() {
            let _ = writeln!(
                b,
                "#grid(columns: (1fr, auto), column-gutter: 0.6cm, align: (left + bottom, right + bottom), {}, {})\n#v(0.5em, weak: true)",
                or_empty(&size(m(&f.institution), "0.9em", "fill: luma(30%)")),
                match &logo {
                    Some(l) => l.clone(),
                    None => or_empty(&size(m(&f.date), "0.9em", "fill: luma(30%)")),
                }
            );
        }
        let _ = writeln!(
            b,
            "#grid(columns: (3cm, 1fr), rows: 3pt, rect(width: 100%, height: 100%, fill: {}), rect(width: 100%, height: 100%, fill: {}))",
            a.fill, c.fill
        );
        if !f.kind.is_empty() {
            let _ = writeln!(
                b,
                "#v(1.8em, weak: true)\n{}",
                size(
                    m(&f.kind),
                    "1em",
                    &format!("weight: \"bold\", fill: {}", a.text)
                )
            );
        }
        if !f.title.is_empty() {
            let _ = writeln!(
                b,
                "#v(1.2em, weak: true)\n#text({}size: 1.9em, weight: \"bold\", fill: {}, par(leading: 0.4em)[{}])",
                self.title_font,
                c.text,
                m(&f.title)
            );
        }
        if !f.subtitle.is_empty() {
            let _ = writeln!(
                b,
                "#v(1.1em, weak: true)\n#text(size: 1.2em)[{}]",
                m(&f.subtitle)
            );
        }
        // The date is beside the institution unless a logo is there.
        let right = [
            supervisors(f, self.w),
            if logo.is_some() {
                m(&f.date)
            } else {
                String::new()
            },
            m(&f.note),
        ]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" \\ ");
        if !f.authors.is_empty() || !right.is_empty() {
            let _ = writeln!(
                b,
                "#v(1.8em, weak: true)\n#grid(columns: (1fr, 1fr), column-gutter: 0.6cm, align: (left, right), {}, {})",
                or_empty(&size(m(&f.authors), "1.05em", "weight: \"bold\"")),
                or_empty(&size(right, "0.9em", "fill: luma(30%)")),
            );
        }
        if let Some(p) = picture(f, "6cm") {
            let _ = writeln!(b, "#v(1em, weak: true)\n{p}");
        }
        super::title_block(
            layout,
            &format!("{b}#v(1.2em, weak: true)\n#line(length: 100%, stroke: 0.5pt + luma(60%))\n"),
            "left",
        )
    }
}
