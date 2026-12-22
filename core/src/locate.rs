//! Click the preview to jump to the text: what was typeset at a point on a
//! page. The window then finds those words in the editor.

use serde::Serialize;
use typst::foundations::{Label, Value};
use typst::introspection::{MetadataElem, Tag};
use typst::layout::{Abs, Frame, FrameItem, Point, Transform};
use typst::text::TextItem;

use crate::Compiled;

/// What is at a point on a page.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Hit {
    /// The top-level block (its index in the document) being typeset there.
    pub block: Option<usize>,
    /// The run of text at the point, usually a line; empty on a picture.
    pub text: String,
    /// Where in `text` the point is, in characters.
    pub offset: usize,
    /// Characters of the block typeset before `text`, to tell words that
    /// occur more than once apart.
    pub before: usize,
    /// The point is on a picture or drawing.
    pub picture: bool,
}

struct Search {
    label: Label,
    /// The page being walked is the one clicked, at this point.
    at: Option<Point>,
    block: Option<usize>,
    before: usize,
    /// The nearest text so far and its distance from the point.
    best: Option<(f64, Hit)>,
    picture: Option<Hit>,
}

/// What is at (`x`, `y`) on `page` (from 1); both are shares of the page's
/// width and height, 0 to 1. `None` if the page is not there or empty.
pub fn hit(compiled: &Compiled, page: usize, x: f64, y: f64) -> Option<Hit> {
    let pages = compiled.document.pages();
    let clicked = &pages.get(page.checked_sub(1)?)?.frame;
    let at = Point::new(
        clicked.width() * x.clamp(0.0, 1.0),
        clicked.height() * y.clamp(0.0, 1.0),
    );
    let mut s = Search {
        label: Label::new(typst::utils::PicoStr::intern("td-block"))?,
        at: None,
        block: None,
        before: 0,
        best: None,
        picture: None,
    };
    for (i, p) in pages.iter().take(page).enumerate() {
        s.at = (i + 1 == page).then_some(at);
        s.walk(&p.frame, Transform::identity());
    }
    // Text right at the point wins over a picture behind it; otherwise the
    // picture wins over text that only happens to be near.
    match (s.best, s.picture) {
        (Some((d, text)), Some(_)) if d <= 1.0 => Some(text),
        (_, Some(picture)) => Some(picture),
        (Some((_, text)), None) => Some(text),
        (None, None) => None,
    }
}

impl Search {
    fn walk(&mut self, frame: &Frame, ts: Transform) {
        for (pos, item) in frame.items() {
            let here = ts.pre_concat(Transform::translate(pos.x, pos.y));
            match item {
                FrameItem::Group(g) => self.walk(&g.frame, here.pre_concat(g.transform)),
                FrameItem::Text(t) => self.text(t, here),
                FrameItem::Image(_, size, _) => {
                    let inside = self
                        .at
                        .zip(here.invert())
                        .map(|(p, inv)| p.transform(inv))
                        .is_some_and(|p| {
                            p.x >= Abs::zero()
                                && p.y >= Abs::zero()
                                && p.x <= size.x
                                && p.y <= size.y
                        });
                    if inside {
                        self.picture = Some(Hit {
                            block: self.block,
                            picture: true,
                            ..Hit::default()
                        });
                    }
                }
                FrameItem::Tag(Tag::Start(elem, _)) if elem.label() == Some(self.label) => {
                    if let Some(meta) = elem.to_packed::<MetadataElem>()
                        && let Value::Int(i) = meta.value
                    {
                        self.block = usize::try_from(i).ok();
                        self.before = 0;
                    }
                }
                _ => {}
            }
        }
    }

    fn text(&mut self, item: &TextItem, ts: Transform) {
        let before = self.before;
        self.before += item.text.chars().count();
        let Some(p) = self
            .at
            .zip(ts.invert())
            .map(|(p, inverse)| p.transform(inverse))
        else {
            return;
        };
        let (x, y) = (p.x.to_pt(), p.y.to_pt());
        let (width, size) = (item.width().to_pt(), item.size.to_pt());
        // The line's box: from the top of its capitals to its descenders.
        let dx = (-x).max(x - width).max(0.0);
        let dy = (-size * 0.8 - y).max(y - size * 0.25).max(0.0);
        // Going up or down a line counts more than going along it, so a
        // click after the end of a short line stays on that line.
        let d = dx + dy * 8.0;
        if self.best.as_ref().is_some_and(|(b, _)| *b <= d) {
            return;
        }
        let mut offset = item.text.chars().count();
        let mut right = 0.0;
        for g in &item.glyphs {
            right += g.x_advance.at(item.size).to_pt();
            if x < right {
                let byte = g.range().start.min(item.text.len());
                offset = item
                    .text
                    .char_indices()
                    .take_while(|(i, _)| *i < byte)
                    .count();
                break;
            }
        }
        self.best = Some((
            d,
            Hit {
                block: self.block,
                text: item.text.to_string(),
                offset,
                before,
                picture: false,
            },
        ));
    }
}
