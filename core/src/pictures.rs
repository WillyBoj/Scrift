//! Smaller pictures for the screen. Typst puts each picture into the page's
//! SVG as it is in the file, so a page with a few photos from a phone is tens
//! of megabytes. The preview gets that page again after every pause in the
//! typing, and has to read and draw all of it. Here large photos and bitmaps
//! are exchanged for copies that are still sharp on a screen.
//!
//! Only what is shown in the window goes through here. The PDF, the Word copy
//! and saved figures always get the original files.

use std::collections::{HashMap, VecDeque};
use std::io::Cursor;
use std::sync::{Arc, Mutex, OnceLock};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageEncoder, ImageFormat, ImageReader};
use rayon::prelude::*;

/// Pixels per point of the size a picture has on the page. The preview shows
/// about 1.4 at 100 %, so this is sharp on a high-density screen and zoomed in.
const PER_POINT: f64 = 3.0;
/// The most pixels a copy gets on its longest side.
const MOST: u32 = 1800;
/// The fewest, for pictures in the preview.
pub(crate) const PREVIEW: u32 = 400;
/// The fewest, for the editor's figure cards and the image library: a card
/// can show a picture larger than the thumbnail's own size.
pub(crate) const THUMBNAIL: u32 = 900;

/// Shorter addresses than this are left alone: there is little to gain.
const SMALL: usize = 300_000;
/// How much of the made copies is kept (they are made once per picture).
const KEEP: usize = 96_000_000;

/// The start of a picture's address in an SVG from Typst.
const HREF: &str = "xlink:href=\"";

/// An SVG with its large bitmaps exchanged for copies that fit the size they
/// are shown at, but with at least `least` pixels on the longest side.
pub(crate) fn for_screen(svg: String, least: u32) -> String {
    // The place of each large bitmap's address.
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(i) = svg[at..].find(HREF) {
        let start = at + i + HREF.len();
        let end = svg[start..].find('"').map_or(svg.len(), |n| start + n);
        if end - start > SMALL && bitmap(&svg[start..end]).is_some() {
            found.push(start..end);
        }
        at = end;
    }
    if found.is_empty() {
        return svg;
    }
    let copies: Vec<Option<Arc<str>>> = found
        .par_iter()
        .map(|r| smaller(&svg[r.clone()], pixels(&svg[r.end..], least)))
        .collect();
    let mut out = String::with_capacity(svg.len() / 4);
    let mut from = 0;
    for (range, copy) in found.into_iter().zip(copies) {
        out.push_str(&svg[from..range.start]);
        out.push_str(copy.as_deref().unwrap_or(&svg[range.clone()]));
        from = range.end;
    }
    out.push_str(&svg[from..]);
    out
}

/// The pixels a picture needs on its longest side, from the `width` and
/// `height` (in points) after its address.
fn pixels(after: &str, least: u32) -> u32 {
    let tag = &after[..after.find('>').unwrap_or(after.len())];
    let side = |name: &str| -> f64 {
        tag.split_once(name)
            .and_then(|(_, v)| v.split('"').next()?.parse().ok())
            .unwrap_or(0.0)
    };
    let points = side(" width=\"").max(side(" height=\""));
    if points <= 0.0 {
        return MOST;
    }
    // In steps, so that a small change of size needs no new copy.
    let wanted = (points * PER_POINT / 200.0).ceil() * 200.0;
    (wanted as u32).clamp(least, MOST)
}

/// The format and the base64 data of a `data:` address of a PNG or JPEG.
fn bitmap(address: &str) -> Option<(ImageFormat, &str)> {
    let rest = address.strip_prefix("data:image/")?;
    if let Some(data) = rest.strip_prefix("png;base64,") {
        return Some((ImageFormat::Png, data));
    }
    let data = rest.strip_prefix("jpeg;base64,")?;
    Some((ImageFormat::Jpeg, data))
}

/// The copies made so far, oldest first in `order`. `None`: the original is
/// as good.
#[derive(Default)]
struct Copies {
    made: HashMap<(u128, u32), Option<Arc<str>>>,
    order: VecDeque<(u128, u32)>,
    size: usize,
}

/// The address of a smaller copy, or `None` to keep the original.
fn smaller(address: &str, longest: u32) -> Option<Arc<str>> {
    static COPIES: OnceLock<Mutex<Copies>> = OnceLock::new();
    let copies = COPIES.get_or_init(Default::default);
    let key = (typst::utils::hash128(address), longest);
    if let Some(copy) = copies.lock().unwrap().made.get(&key) {
        return copy.clone();
    }
    // A picture that can't be read here is shown as it is.
    let copy: Option<Arc<str>> = make(address, longest)
        .filter(|c| c.len() < address.len() * 3 / 4)
        .map(Into::into);
    let mut kept = copies.lock().unwrap();
    if kept.made.insert(key, copy.clone()).is_none() {
        kept.order.push_back(key);
        kept.size += copy.as_ref().map_or(0, |c| c.len());
        while kept.size > KEEP
            && let Some(old) = kept.order.pop_front()
        {
            let gone = kept.made.remove(&old).flatten();
            kept.size -= gone.map_or(0, |c| c.len());
        }
    }
    copy
}

fn make(address: &str, longest: u32) -> Option<String> {
    let (format, data) = bitmap(address)?;
    let bytes = STANDARD.decode(data).ok()?;
    let mut decoder = ImageReader::with_format(Cursor::new(&bytes), format)
        .into_decoder()
        .ok()?;
    let icc = decoder.icc_profile().ok().flatten();
    // The colours of a picture made for print would come out wrong.
    if icc.as_ref().is_some_and(|p| p.get(16..20) == Some(b"CMYK")) {
        return None;
    }
    let turned = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    if picture.width().max(picture.height()) > longest {
        picture = picture.thumbnail(longest, longest);
    }
    // The copy has no EXIF data to say which way is up.
    picture.apply_orientation(turned);

    // PNG for plots and screenshots, whose lines JPEG would blur, unless it
    // is a photo saved as PNG.
    let see_through = picture.color().has_alpha();
    if format == ImageFormat::Png {
        let picture = if see_through {
            DynamicImage::from(picture.to_rgba8())
        } else {
            DynamicImage::from(picture.to_rgb8())
        };
        let mut out = Vec::new();
        let mut encoder = PngEncoder::new(&mut out);
        if let Some(icc) = &icc {
            let _ = encoder.set_icc_profile(icc.clone());
        }
        picture.write_with_encoder(encoder).ok()?;
        if see_through || out.len() < 700_000 {
            return Some(format!("data:image/png;base64,{}", STANDARD.encode(&out)));
        }
    }
    let grey = matches!(picture, DynamicImage::ImageLuma8(_));
    let picture = if grey {
        picture
    } else {
        DynamicImage::from(picture.to_rgb8())
    };
    let mut out = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut out, 88);
    if let Some(icc) = icc {
        let _ = encoder.set_icc_profile(icc);
    }
    picture.write_with_encoder(encoder).ok()?;
    Some(format!("data:image/jpeg;base64,{}", STANDARD.encode(&out)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage, Rgba, RgbaImage};

    /// Something with detail, so the file is not tiny.
    fn noise(x: u32, y: u32) -> u8 {
        (x.wrapping_mul(2654435761) ^ y.wrapping_mul(40503)).wrapping_mul(31) as u8
    }

    fn address(picture: DynamicImage, format: ImageFormat) -> String {
        let mut out = Cursor::new(Vec::new());
        picture.write_to(&mut out, format).unwrap();
        format!(
            "data:{};base64,{}",
            format.to_mime_type(),
            STANDARD.encode(out.into_inner())
        )
    }

    fn photo(w: u32, h: u32) -> DynamicImage {
        RgbImage::from_fn(w, h, |x, y| Rgb([noise(x, y), (x / 9) as u8, 90])).into()
    }

    fn open(svg: &str) -> DynamicImage {
        let start = svg.find(HREF).unwrap() + HREF.len();
        let end = start + svg[start..].find('"').unwrap();
        let (format, data) = bitmap(&svg[start..end]).unwrap();
        image::load_from_memory_with_format(&STANDARD.decode(data).unwrap(), format).unwrap()
    }

    #[test]
    fn a_large_photo_gets_a_smaller_copy_and_the_rest_stays() {
        let a = address(photo(2400, 1200), ImageFormat::Jpeg);
        let svg = format!(
            "<svg><path d=\"M0\"/><image {HREF}{a}\" width=\"190\" height=\"95\"/><g/></svg>"
        );
        let out = for_screen(svg.clone(), PREVIEW);
        assert!(out.len() < svg.len() / 4);
        assert!(out.starts_with("<svg><path d=\"M0\"/><image xlink:href=\"data:image/jpeg"));
        assert!(out.ends_with("\" width=\"190\" height=\"95\"/><g/></svg>"));
        let p = open(&out);
        assert_eq!((p.width(), p.height()), (600, 300));
        // The second time from the kept copy: the same.
        assert_eq!(for_screen(svg, PREVIEW), out);
    }

    #[test]
    fn small_pictures_drawings_and_links_are_untouched() {
        let small = address(photo(60, 40), ImageFormat::Png);
        let drawing = format!("data:image/svg+xml;base64,{}", "A".repeat(SMALL * 2));
        let svg = format!(
            "<svg><image {HREF}{small}\"/><image {HREF}{drawing}\"/><a {HREF}https://x.dk\"/></svg>"
        );
        assert_eq!(for_screen(svg.clone(), 600), svg);
        // A picture that can't be read is shown as it was.
        let broken = format!(
            "<image {HREF}data:image/png;base64,{}\"/>",
            "A".repeat(SMALL * 2)
        );
        assert_eq!(for_screen(broken.clone(), 600), broken);
    }

    #[test]
    fn a_see_through_picture_stays_see_through() {
        let p = RgbaImage::from_fn(1500, 1500, |x, y| {
            Rgba([noise(x, y), noise(y, x), 0, if x < 700 { 0 } else { 255 }])
        });
        let a = address(p.into(), ImageFormat::Png);
        let out = for_screen(
            format!("<image {HREF}{a}\" width=\"100\" height=\"100\"/>"),
            500,
        );
        let p = open(&out).to_rgba8();
        assert_eq!(p.get_pixel(10, 10)[3], 0);
        assert_eq!(p.get_pixel(490, 10)[3], 255);
    }

    #[test]
    fn a_photo_taken_with_the_phone_turned_is_the_right_way_up() {
        // EXIF: Orientation (0x0112) = 6, turn a quarter to the right.
        let mut exif =
            b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0".to_vec();
        let a = address(photo(2000, 1000), ImageFormat::Jpeg);
        let mut bytes = STANDARD.decode(bitmap(&a).unwrap().1).unwrap();
        let mut segment = vec![0xff, 0xe1];
        segment.extend(((exif.len() + 2) as u16).to_be_bytes());
        segment.append(&mut exif);
        bytes.splice(2..2, segment);
        let a = format!("data:image/jpeg;base64,{}", STANDARD.encode(&bytes));
        let p = open(&for_screen(
            format!("<image {HREF}{a}\" width=\"100\" height=\"200\"/>"),
            800,
        ));
        assert_eq!((p.width(), p.height()), (400, 800));
    }
}
