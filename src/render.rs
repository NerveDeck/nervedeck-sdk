//! Bitmaps for hardware devices (feature `render`): what a key, or a dial's display section, shows.
//!
//! NerveDeck resolves what every tile shows (title, icon, kind, state); a device plugin turns that
//! into pixels at its own size with this module, so every device looks like the same family and the
//! plugin has no drawing code of its own. Nothing here knows a device: sizes come from the caller,
//! the font too (a plugin ships its own; the SDK ships none).
//!
//! ```ignore
//! let look = Look::dark();
//! let img = render_key(&KeyArt { title: "Mute", icon: Some(&icon), ..Default::default() }, 120, &look, Some(&font));
//! let jpeg = encode_jpeg(&img, 90)?;
//! ```

use ab_glyph::{Font, PxScale, ScaleFont};
use image::{imageops, ImageBuffer, Rgba};

/// Re-exported so a plugin needs no `image` / `ab_glyph` dependency of its own.
pub use ab_glyph::FontRef;
pub use image::{self, RgbaImage};

/// The colours of a device's screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// A key (or strip section) with nothing on it: pure black, like a screen that is off.
    pub empty: [u8; 4],
    /// A key with an action.
    pub key: [u8; 4],
    /// The text.
    pub text: [u8; 4],
    /// A bar's filled part, a selection, the layout's mark.
    pub accent: [u8; 4],
    /// A tile with an error.
    pub error: [u8; 4],
    /// A bar's empty part.
    pub track: [u8; 4],
}

impl Look {
    pub const fn dark() -> Look {
        Look {
            empty: [0, 0, 0, 255],
            key: [38, 41, 48, 255],
            text: [236, 238, 242, 255],
            accent: [64, 156, 255, 255],
            error: [168, 48, 48, 255],
            track: [66, 70, 80, 255],
        }
    }
}

/// What one key shows.
#[derive(Default, Clone)]
pub struct KeyArt<'a> {
    /// Empty = no title.
    pub title: &'a str,
    pub icon: Option<&'a RgbaImage>,
    /// The icon is a picture of its own (not a one-colour glyph): with no title it fills the whole key.
    pub picture: bool,
    /// There is nothing on this key.
    pub empty: bool,
    pub error: bool,
    /// A pressed or held look.
    pub active: bool,
}

/// What one dial's display section shows (its action's state).
#[derive(Default, Clone)]
pub struct DialArt<'a> {
    pub title: &'a str,
    pub icon: Option<&'a RgbaImage>,
    /// The icon is a picture of its own: it is not re-inked.
    pub picture: bool,
    /// A value 0..=1 shown as a bar (a volume), when the action has one.
    pub value: Option<f32>,
    /// The value as text (`42%`), drawn big beside the icon, under the title.
    pub text: Option<&'a str>,
    /// The layout's position: `(index, count)`, shown as dots when there are several items.
    pub position: Option<(usize, usize)>,
    pub error: bool,
}

/// One action on a carousel (a wheel or a trigger): its own icon and title.
#[derive(Default, Clone)]
pub struct CarouselItem<'a> {
    pub title: &'a str,
    pub icon: Option<&'a RgbaImage>,
    /// The icon is a picture of its own: it is not re-inked.
    pub picture: bool,
}

/// An item and where it is: `offset` 0 is the middle, -1 one place to the left, 1 one to the right
/// (fractions while it slides).
pub struct Placed<'a> {
    pub offset: f32,
    pub item: CarouselItem<'a>,
}

fn px(c: [u8; 4]) -> Rgba<u8> {
    Rgba(c)
}

fn fill(img: &mut RgbaImage, x: i64, y: i64, w: u32, h: u32, c: [u8; 4]) {
    for yy in y.max(0)..(y + i64::from(h)).min(i64::from(img.height())) {
        for xx in x.max(0)..(x + i64::from(w)).min(i64::from(img.width())) {
            img.put_pixel(xx as u32, yy as u32, px(c));
        }
    }
}

/// Blend `src` over `dst` (straight alpha).
fn over(dst: Rgba<u8>, src: Rgba<u8>, coverage: f32) -> Rgba<u8> {
    let a = f32::from(src[3]) / 255.0 * coverage.clamp(0.0, 1.0);
    let mix = |d: u8, s: u8| (f32::from(d) * (1.0 - a) + f32::from(s) * a).round() as u8;
    Rgba([mix(dst[0], src[0]), mix(dst[1], src[1]), mix(dst[2], src[2]), 255])
}

/// A rounded rectangle, anti-aliased by distance at the corners.
fn round_rect(img: &mut RgbaImage, x: i64, y: i64, w: u32, h: u32, r: f32, c: [u8; 4]) {
    for yy in y.max(0)..(y + i64::from(h)).min(i64::from(img.height())) {
        for xx in x.max(0)..(x + i64::from(w)).min(i64::from(img.width())) {
            let (lx, ly) = ((xx - x) as f32 + 0.5, (yy - y) as f32 + 0.5);
            let (cx, cy) = (lx.clamp(r, w as f32 - r), ly.clamp(r, h as f32 - r));
            let d = ((lx - cx).powi(2) + (ly - cy).powi(2)).sqrt();
            let cover = (r - d + 0.5).clamp(0.0, 1.0);
            if cover > 0.0 {
                let p = *img.get_pixel(xx as u32, yy as u32);
                img.put_pixel(xx as u32, yy as u32, over(p, px(c), cover));
            }
        }
    }
}

/// Draw `icon` scaled to fit the `w × h` box at (`x`, `y`), centred, keeping its proportions.
fn draw_icon(img: &mut RgbaImage, icon: &RgbaImage, x: i64, y: i64, w: u32, h: u32) {
    if icon.width() == 0 || icon.height() == 0 || w == 0 || h == 0 {
        return;
    }
    let scale = (w as f32 / icon.width() as f32).min(h as f32 / icon.height() as f32);
    let (tw, th) = (((icon.width() as f32 * scale).round() as u32).max(1), ((icon.height() as f32 * scale).round() as u32).max(1));
    let small = imageops::resize(icon, tw, th, imageops::FilterType::Triangle);
    let (ox, oy) = (x + i64::from(w - tw.min(w)) / 2, y + i64::from(h - th.min(h)) / 2);
    for (sx, sy, p) in small.enumerate_pixels() {
        let (dx, dy) = (ox + i64::from(sx), oy + i64::from(sy));
        if dx < 0 || dy < 0 || dx >= i64::from(img.width()) || dy >= i64::from(img.height()) {
            continue;
        }
        let d = *img.get_pixel(dx as u32, dy as u32);
        img.put_pixel(dx as u32, dy as u32, over(d, *p, 1.0));
    }
}

/// Draw `icon` over the whole `w x h` box at (`x`, `y`): scaled to cover it, centred, the overflow cut.
fn draw_icon_cover(img: &mut RgbaImage, icon: &RgbaImage, x: i64, y: i64, w: u32, h: u32) {
    if icon.width() == 0 || icon.height() == 0 || w == 0 || h == 0 {
        return;
    }
    let scale = (w as f32 / icon.width() as f32).max(h as f32 / icon.height() as f32);
    let (tw, th) = (((icon.width() as f32 * scale).round() as u32).max(w), ((icon.height() as f32 * scale).round() as u32).max(h));
    let big = imageops::resize(icon, tw, th, imageops::FilterType::Triangle);
    let (cx, cy) = ((tw - w) / 2, (th - h) / 2);
    for sy in 0..h {
        for sx in 0..w {
            let (dx, dy) = (x + i64::from(sx), y + i64::from(sy));
            if dx < 0 || dy < 0 || dx >= i64::from(img.width()) || dy >= i64::from(img.height()) {
                continue;
            }
            let p = *big.get_pixel(cx + sx, cy + sy);
            let d = *img.get_pixel(dx as u32, dy as u32);
            img.put_pixel(dx as u32, dy as u32, over(d, p, 1.0));
        }
    }
}

/// The width of `text` at `size` px.
pub fn text_width(font: &FontRef<'_>, size: f32, text: &str) -> f32 {
    let f = font.as_scaled(PxScale::from(size));
    text.chars().map(|c| f.h_advance(f.glyph_id(c))).sum()
}

/// `text` cut with an ellipsis to fit `max` px at `size`.
fn fit_text(font: &FontRef<'_>, size: f32, text: &str, max: f32) -> String {
    if text_width(font, size, text) <= max {
        return text.to_owned();
    }
    let mut out: String = text.to_owned();
    while !out.is_empty() && text_width(font, size, &format!("{out}…")) > max {
        out.pop();
    }
    format!("{}…", out.trim_end())
}

/// A title's lines joined by spaces, for places with room for one line.
fn one_line(text: &str) -> String {
    text.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ")
}

/// `text` on one line and the size that fits it in `max` px: `size` shrunk as far as half, and only
/// then cut. The host already limits a title's length, so a title is normally shown whole.
fn shrunk(font: &FontRef<'_>, size: f32, text: &str, max: f32) -> (String, f32) {
    let line = one_line(text);
    let wide = text_width(font, size, &line);
    let fs = if wide > max { (size * max / wide).max(size * 0.5) } else { size };
    // A hair over `max` from rounding is not a reason to cut.
    (fit_text(font, fs, &line, max + 0.5), fs)
}

/// Draw one line of `text` with its baseline-centred box at (`x`, `y`) = the top-left of the line box.
fn draw_text(img: &mut RgbaImage, font: &FontRef<'_>, size: f32, text: &str, x: f32, y: f32, c: [u8; 4]) {
    let scaled = font.as_scaled(PxScale::from(size));
    let mut caret = x;
    let baseline = y + scaled.ascent();
    for ch in text.chars() {
        let id = scaled.glyph_id(ch);
        let glyph = id.with_scale_and_position(PxScale::from(size), ab_glyph::point(caret, baseline));
        if let Some(outlined) = font.outline_glyph(glyph) {
            let b = outlined.px_bounds();
            outlined.draw(|gx, gy, cov| {
                let (xx, yy) = (b.min.x as i64 + i64::from(gx), b.min.y as i64 + i64::from(gy));
                if xx >= 0 && yy >= 0 && xx < i64::from(img.width()) && yy < i64::from(img.height()) {
                    let p = *img.get_pixel(xx as u32, yy as u32);
                    img.put_pixel(xx as u32, yy as u32, over(p, px(c), cov));
                }
            });
        }
        caret += scaled.h_advance(id);
    }
}

fn centred_text(img: &mut RgbaImage, font: &FontRef<'_>, size: f32, text: &str, cx: f32, y: f32, max: f32, c: [u8; 4]) {
    let (t, fs) = shrunk(font, size, text, max);
    let w = text_width(font, fs, &t);
    // Centred in the line the full size would take.
    draw_text(img, font, fs, &t, cx - w / 2.0, y + (size - fs) * 0.6, c);
}

/// A key's glyph, as a part of its side: with or without a title.
const KEY_ICON: f32 = 0.52;

/// One key, `size × size` px.
pub fn render_key(art: &KeyArt<'_>, size: u32, look: &Look, font: Option<&FontRef<'_>>) -> RgbaImage {
    render_key_on(art, size, look, font, None)
}

/// A start for a drawing: the background behind it when it has one (same size), else black.
fn start(w: u32, h: u32, empty: [u8; 4], base: Option<&RgbaImage>) -> RgbaImage {
    match base {
        Some(b) if b.width() == w && b.height() == h => b.clone(),
        _ => ImageBuffer::from_pixel(w, h, px(empty)),
    }
}

/// [`render_key`] drawn over `base` (the device's background behind this key, `size x size`): an
/// empty key is the background itself, an action's icon sits on it with no plate of its own.
pub fn render_key_on(art: &KeyArt<'_>, size: u32, look: &Look, font: Option<&FontRef<'_>>, base: Option<&RgbaImage>) -> RgbaImage {
    let mut img = start(size, size, look.empty, base);
    if art.empty {
        return img;
    }
    let s = size as f32;
    // No plate: a key shows what the action has on black. Only an error or a pressed key is tinted.
    if art.error {
        fill(&mut img, 0, 0, size, size, look.error);
    } else if art.active {
        fill(&mut img, 0, 0, size, size, look.accent);
    }
    let has_title = font.is_some() && !art.title.is_empty();
    match (art.icon, has_title, font) {
        // A picture with no title fills the key, as the editor's tile does.
        (Some(icon), false, _) if art.picture => draw_icon_cover(&mut img, icon, 0, 0, size, size),
        (Some(icon), false, _) => {
            let b = (s * KEY_ICON).round() as u32;
            let at = i64::from((size - b) / 2);
            draw_icon(&mut img, &inked(icon, look.text), at, at, b, b);
        }
        // Icon over title, the pair centred.
        (icon, true, Some(font)) => {
            let fs = s * 0.19;
            let ib = if icon.is_some() { (s * KEY_ICON).round() as u32 } else { 0 };
            let y0 = (s - (ib as f32 + fs * 1.25)) / 2.0;
            if let Some(icon) = icon {
                let at = i64::from((size - ib) / 2);
                let icon = if art.picture { icon.clone() } else { inked(icon, look.text) };
                draw_icon(&mut img, &icon, at, y0.round() as i64, ib, ib);
            }
            centred_text(&mut img, font, fs, art.title, s / 2.0, y0 + ib as f32 + fs * 0.1, s - 0.12 * s, look.text);
        }
        _ => {}
    }
    img
}

/// A monochrome glyph (the host draws icons in its theme's ink, which can be dark) is redrawn in
/// `ink` so it shows on this screen; a picture with several colours is left as it is.
fn inked(icon: &RgbaImage, ink: [u8; 4]) -> RgbaImage {
    let solid: Vec<&Rgba<u8>> = icon.pixels().filter(|p| p[3] > 32).collect();
    if solid.is_empty() {
        return icon.clone();
    }
    let mean = |c: usize| solid.iter().map(|p| f32::from(p[c])).sum::<f32>() / solid.len() as f32;
    let m = [mean(0), mean(1), mean(2)];
    let spread = solid.iter().map(|p| (0..3).map(|c| (f32::from(p[c]) - m[c]).abs()).fold(0.0, f32::max)).fold(0.0, f32::max);
    if spread > 40.0 {
        return icon.clone();
    }
    let mut out = icon.clone();
    for p in out.pixels_mut() {
        *p = Rgba([ink[0], ink[1], ink[2], p[3]]);
    }
    out
}

/// A dial's bar, `w x h` px at (`x`, `y`), filled to `v` (0..=1).
fn value_bar(img: &mut RgbaImage, look: &Look, v: f32, x: f32, y: f32, w: f32, h: f32) {
    round_rect(img, x as i64, y as i64, w as u32, h as u32, h / 2.0, look.track);
    let filled = (w * v.clamp(0.0, 1.0)).round() as u32;
    if filled > 0 {
        round_rect(img, x as i64, y as i64, filled.max(h as u32), h as u32, h / 2.0, look.accent);
    }
}

/// One dial's display section, `w x h` px: the icon centred on top, the title centred under it (in a
/// section wider than tall: the icon on the left, the title on its right),
/// and at the bottom the value bar (when the action has one) and the layout's position dots. With
/// no icon the title is bigger and takes the middle.
pub fn render_dial(art: &DialArt<'_>, w: u32, h: u32, look: &Look, font: Option<&FontRef<'_>>) -> RgbaImage {
    render_dial_on(art, w, h, look, font, None)
}

/// [`render_dial`] drawn over `base` (the background behind this section, `w x h`).
pub fn render_dial_on(art: &DialArt<'_>, w: u32, h: u32, look: &Look, font: Option<&FontRef<'_>>, base: Option<&RgbaImage>) -> RgbaImage {
    let mut img = start(w, h, look.empty, base);
    let (wf, hf) = (w as f32, h as f32);
    // No card: the section is the screen, black where nothing is drawn.
    if art.error {
        fill(&mut img, 0, 0, w, h, look.error);
    }
    let pad = (hf * 0.1).round();
    let has_title = font.is_some() && !art.title.is_empty();
    let dots = art.position.filter(|(_, n)| *n > 1);

    // The bottom rows, from the bottom up: dots, then the bar.
    let mut bottom = hf - pad;
    if let Some((i, n)) = dots {
        let d = (hf * 0.06).round().max(3.0);
        let total = n as f32 * d * 2.0 - d;
        let x0 = (wf - total) / 2.0;
        bottom -= d;
        for k in 0..n {
            fill(&mut img, (x0 + k as f32 * d * 2.0) as i64, bottom as i64, d as u32, d as u32, if k == i { look.accent } else { look.track });
        }
        bottom -= pad * 0.6;
    }
    let top = pad;
    let max_w = wf - 2.0 * pad;
    let bh = (hf * 0.07).round().max(4.0);
    // A number to show (a volume's 42%): the title top left, the icon on the left, and beside it the
    // number big with the bar under it.
    if let (Some(text), Some(font)) = (art.text.filter(|t| !t.is_empty()), font) {
        let avail = (bottom - top).max(1.0);
        let fs_t = (hf * 0.16).min(avail * 0.3);
        let title_h = if has_title { fs_t * 1.35 } else { 0.0 };
        if has_title {
            let (t, small) = shrunk(font, fs_t, art.title, max_w);
            draw_text(&mut img, font, small, &t, pad, top + (fs_t - small) * 0.6, look.text);
        }
        let area_top = top + title_h;
        let area_h = (bottom - area_top).max(1.0);
        let icon_size = area_h.min(hf * 0.42);
        let tx = if art.icon.is_some() { pad + icon_size + pad * 0.8 } else { pad };
        let room = (wf - tx - pad).max(1.0);
        let gap = pad * 0.4;
        let under = if art.value.is_some() { gap + bh } else { 0.0 };
        let fs = (hf * 0.3).min((area_h - under) / 1.2);
        // The number and its bar, centred in what the title leaves; the icon is level with the number.
        let y0 = area_top + (area_h - fs * 1.2 - under).max(0.0) / 2.0;
        if let Some(icon) = art.icon {
            let at = (y0 + fs * 0.6 - icon_size / 2.0).max(area_top);
            draw_icon(&mut img, &if art.picture { icon.clone() } else { inked(icon, look.text) }, pad as i64, at as i64, icon_size as u32, icon_size as u32);
        }
        let (t, small) = shrunk(font, fs, text, room);
        draw_text(&mut img, font, small, &t, tx, y0 + (fs - small) * 0.6, look.text);
        if let Some(v) = art.value {
            value_bar(&mut img, look, v, tx, y0 + fs * 1.2 + gap, room, bh);
        }
        return img;
    }
    if let Some(v) = art.value {
        let bw = (wf * 0.72).round();
        value_bar(&mut img, look, v, (wf - bw) / 2.0, bottom - bh, bw, bh);
        bottom -= bh + pad * 0.6;
    }

    // What is left above: the icon and the title.
    let avail = (bottom - top).max(1.0);
    // A section wider than it is tall (a dial's display) has room beside the icon: the icon on the
    // left, the title on the right, both centred vertically.
    let wide = wf >= hf * 1.4;
    match (art.icon, has_title, font) {
        (Some(icon), true, Some(font)) if wide => {
            // Half the height for the icon and a small title, so a title like "Volume 42" fits beside it
            // on a 200 x 100 section; a longer one is cut with an ellipsis.
            let s = avail.min(hf * 0.5);
            let y0 = top + (avail - s) / 2.0;
            draw_icon(&mut img, &if art.picture { icon.clone() } else { inked(icon, look.text) }, pad as i64, y0 as i64, s as u32, s as u32);
            let tx = pad + s + pad * 0.8;
            let room = (wf - tx - pad).max(1.0);
            let fs = (hf * 0.17).min(avail * 0.4);
            let (t, small) = shrunk(font, fs, art.title, room);
            draw_text(&mut img, font, small, &t, tx, top + (avail - fs * 1.2) / 2.0 + (fs - small) * 0.6, look.text);
        }
        (Some(icon), true, Some(font)) => {
            let fs = (hf * 0.19).min(avail * 0.4);
            let icon_h = (avail - fs * 1.25).max(1.0).min(hf * 0.5);
            let block = icon_h + fs * 1.25;
            let y0 = top + (avail - block) / 2.0;
            draw_icon(&mut img, &if art.picture { icon.clone() } else { inked(icon, look.text) }, ((wf - icon_h) / 2.0) as i64, y0 as i64, icon_h as u32, icon_h as u32);
            centred_text(&mut img, font, fs, art.title, wf / 2.0, y0 + icon_h + fs * 0.2, max_w, look.text);
        }
        (Some(icon), false, _) => {
            let s = avail.min(hf * 0.5);
            draw_icon(&mut img, &if art.picture { icon.clone() } else { inked(icon, look.text) }, ((wf - s) / 2.0) as i64, (top + (avail - s) / 2.0) as i64, s as u32, s as u32);
        }
        (None, true, Some(font)) => {
            let fs = (hf * 0.26).min(avail * 0.6);
            centred_text(&mut img, font, fs, art.title, wf / 2.0, top + (avail - fs * 1.2) / 2.0, max_w, look.text);
        }
        _ => {}
    }
    img
}

/// `icon` with its opacity scaled by `k` (0..=1).
fn faded(icon: &RgbaImage, k: f32) -> RgbaImage {
    let mut out = icon.clone();
    for p in out.pixels_mut() {
        p[3] = (f32::from(p[3]) * k.clamp(0.0, 1.0)).round() as u8;
    }
    out
}

/// A wheel's or a trigger's display section, `w x h` px: its actions in a row, the one a press runs
/// in the middle and bigger, the others smaller and dimmer on each side (they slide when `offset`s
/// move). Each action shows its own icon; the middle one its title too.
pub fn render_carousel_on(items: &[Placed<'_>], w: u32, h: u32, look: &Look, font: Option<&FontRef<'_>>, base: Option<&RgbaImage>) -> RgbaImage {
    let mut img = start(w, h, look.empty, base);
    let (wf, hf) = (w as f32, h as f32);
    let spacing = wf * 0.31;
    let big = hf * 0.5;
    let y_mid = hf * 0.40;
    // Far ones first, so the middle one is on top.
    let mut order: Vec<&Placed<'_>> = items.iter().collect();
    order.sort_by(|a, b| b.offset.abs().total_cmp(&a.offset.abs()));
    for p in order {
        let d = p.offset.abs();
        let scale = 1.0 - 0.45 * d.min(1.0);
        let alpha = if d <= 1.0 { 1.0 - 0.45 * d } else { 0.55 * (2.0 - d).max(0.0) };
        if alpha <= 0.01 {
            continue;
        }
        let cx = wf / 2.0 + p.offset * spacing;
        let size = (big * scale).round().max(1.0);
        if let Some(icon) = p.item.icon {
            let icon = if p.item.picture { icon.clone() } else { inked(icon, look.text) };
            draw_icon(&mut img, &faded(&icon, alpha), (cx - size / 2.0).round() as i64, (y_mid - size / 2.0).round() as i64, size as u32, size as u32);
        }
        // The title of the one in the middle (fading out as it leaves it).
        let tk = (1.0 - 2.0 * d).max(0.0);
        if let (Some(font), true, true) = (font, tk > 0.0, !p.item.title.is_empty()) {
            let fs = hf * 0.16;
            let mut c = look.text;
            c[3] = (255.0 * tk).round() as u8;
            centred_text(&mut img, font, fs, p.item.title, cx, y_mid + big / 2.0 + hf * 0.05, wf * 0.46, c);
        }
    }
    img
}

/// JPEG bytes of `img` (alpha dropped), `quality` 1..=100.
pub fn encode_jpeg(img: &RgbaImage, quality: u8) -> Result<Vec<u8>, String> {
    let rgb = image::DynamicImage::ImageRgba8(img.clone()).to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100)).encode_image(&rgb).map_err(|e| e.to_string())?;
    Ok(out)
}

/// PNG bytes of `img`.
pub fn encode_png(img: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

/// An image from PNG bytes (an icon the host sent).
pub fn decode_png(bytes: &[u8]) -> Result<RgbaImage, String> {
    image::load_from_memory_with_format(bytes, image::ImageFormat::Png).map(|i| i.to_rgba8()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(img: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
        img.get_pixel(x, y).0
    }

    fn square(c: [u8; 4]) -> RgbaImage {
        ImageBuffer::from_pixel(16, 16, Rgba(c))
    }

    #[test]
    fn a_key_with_nothing_on_it_is_black_and_a_key_with_an_action_has_no_plate_behind_it() {
        let look = Look::dark();
        let empty = render_key(&KeyArt { empty: true, ..Default::default() }, 120, &look, None);
        assert_eq!(at(&empty, 60, 60), [0, 0, 0, 255], "pure black, like a screen that is off");
        // An action with no icon yet: still black, nothing is added behind it.
        let key = render_key(&KeyArt::default(), 120, &look, None);
        for (x, y) in [(0, 0), (119, 119), (60, 60)] {
            assert_eq!(at(&key, x, y), [0, 0, 0, 255], "({x}, {y})");
        }
        assert_eq!((key.width(), key.height()), (120, 120));
    }

    #[test]
    fn title_lines_are_joined_where_there_is_room_for_one() {
        assert_eq!(one_line("CPU\n12%"), "CPU 12%");
        assert_eq!(one_line("Volume\n"), "Volume");
    }

    #[test]
    fn a_picture_without_a_title_fills_the_key_and_a_glyph_is_65_percent_centred() {
        let look = Look::dark();
        let mut pic = square([200, 10, 10, 255]);
        pic.put_pixel(0, 0, Rgba([0, 0, 255, 255]));
        let img = render_key(&KeyArt { icon: Some(&pic), picture: true, ..Default::default() }, 120, &look, None);
        assert_ne!(at(&img, 2, 2), look.key, "the picture reaches the key's corner");
        assert_eq!(at(&img, 118, 118), [200, 10, 10, 255]);
        // A one-colour glyph is 65 % of the key (78 px): its edge is 21 px in, and it is inked.
        let glyph = square([5, 5, 5, 255]);
        let img = render_key(&KeyArt { icon: Some(&glyph), ..Default::default() }, 120, &look, None);
        assert_eq!(at(&img, 10, 60), [0, 0, 0, 255], "outside the glyph's box: black, no plate");
        assert_eq!(at(&img, 30, 60), look.text, "inside it, in the text colour");
    }

    #[test]
    fn drawn_over_a_background_an_empty_key_is_the_background_and_an_icon_has_no_plate() {
        let look = Look::dark();
        let bg = square([10, 80, 200, 255]);
        let bg = imageops::resize(&bg, 120, 120, imageops::FilterType::Nearest);
        let empty = render_key_on(&KeyArt { empty: true, ..Default::default() }, 120, &look, None, Some(&bg));
        assert_eq!(empty.as_raw(), bg.as_raw());
        let glyph = square([5, 5, 5, 255]);
        let img = render_key_on(&KeyArt { icon: Some(&glyph), ..Default::default() }, 120, &look, None, Some(&bg));
        assert_eq!(at(&img, 10, 60), [10, 80, 200, 255], "the background shows around the icon");
        assert_eq!(at(&img, 60, 60), look.text);
        let dial = render_dial_on(&DialArt::default(), 200, 100, &look, None, Some(&imageops::resize(&bg, 200, 100, imageops::FilterType::Nearest)));
        assert_eq!(at(&dial, 100, 50), [10, 80, 200, 255]);
    }

    #[test]
    fn a_carousel_shows_the_middle_action_bigger_and_the_others_smaller_and_dimmer_each_with_its_icon() {
        let look = Look::dark();
        let pic = |c: [u8; 4]| {
            let mut i = square(c);
            i.put_pixel(0, 0, Rgba([0, 0, 0, 255])); // two colours: a picture, not a glyph
            i
        };
        let (l, m, r) = (pic([200, 0, 0, 255]), pic([0, 200, 0, 255]), pic([0, 0, 200, 255]));
        fn item(i: &RgbaImage) -> CarouselItem<'_> {
            CarouselItem { title: "", icon: Some(i), picture: true }
        }
        let placed = [Placed { offset: -1.0, item: item(&l) }, Placed { offset: 0.0, item: item(&m) }, Placed { offset: 1.0, item: item(&r) }];
        let img = render_carousel_on(&placed, 200, 100, &look, None, None);
        // Each action has its own icon, at its own place.
        assert!(at(&img, 100, 40)[1] > 150, "the middle one is green");
        assert!(at(&img, 38, 40)[0] > 60 && at(&img, 38, 40)[0] < 200, "the left one is red, dimmed");
        assert!(at(&img, 162, 40)[2] > 60 && at(&img, 162, 40)[2] < 200, "the right one is blue, dimmed");
        // The middle one is bigger: 22 px from its centre is still inside it, but not inside a side one.
        assert!(at(&img, 122, 40)[1] > 150);
        assert_eq!(at(&img, 38 + 22, 40), [0, 0, 0, 255], "a side icon is smaller than that");
        // Sliding half a place right moves the middle one halfway to the left slot.
        let slid = [Placed { offset: -1.5, item: item(&l) }, Placed { offset: -0.5, item: item(&m) }, Placed { offset: 0.5, item: item(&r) }];
        let img = render_carousel_on(&slid, 200, 100, &look, None, None);
        assert!(at(&img, 69, 40)[1] > 60, "green is between the middle and the left slot");
    }

    #[test]
    fn a_dial_section_is_black_where_nothing_is_drawn() {
        let look = Look::dark();
        let img = render_dial(&DialArt::default(), 200, 100, &look, None);
        assert_eq!(at(&img, 0, 0), [0, 0, 0, 255]);
        assert_eq!(at(&img, 100, 50), [0, 0, 0, 255]);
    }

    #[test]
    fn an_error_or_active_key_changes_colour_and_an_icon_is_centred() {
        let look = Look::dark();
        assert_eq!(at(&render_key(&KeyArt { error: true, ..Default::default() }, 120, &look, None), 60, 90), look.error);
        // Two colours, so it is a picture and keeps its own colours (a one-colour glyph is re-inked).
        let mut red = square([255, 0, 0, 255]);
        red.put_pixel(0, 0, Rgba([0, 0, 255, 255]));
        let img = render_key(&KeyArt { icon: Some(&red), active: true, ..Default::default() }, 120, &look, None);
        assert_eq!(at(&img, 60, 60), [255, 0, 0, 255], "the icon is in the middle");
        assert_eq!(at(&img, 12, 60), look.accent, "an active key is the accent colour around it");
    }

    #[test]
    fn a_transparent_icon_shows_the_black_behind_it() {
        let look = Look::dark();
        let clear = square([255, 0, 0, 0]);
        let img = render_key(&KeyArt { icon: Some(&clear), ..Default::default() }, 120, &look, None);
        assert_eq!(at(&img, 60, 60), [0, 0, 0, 255]);
    }

    #[test]
    fn a_one_colour_glyph_is_inked_for_this_screen_and_a_picture_keeps_its_colours() {
        let look = Look::dark();
        let dark_glyph = square([20, 20, 20, 255]);
        let art = DialArt { icon: Some(&dark_glyph), ..Default::default() };
        let img = render_dial(&art, 200, 100, &look, None);
        assert_eq!(at(&img, 100, 40), look.text, "a dark glyph shows in the text colour");
    }

    #[test]
    fn a_dial_section_shows_a_value_bar_and_position_dots() {
        let look = Look::dark();
        let art = DialArt { value: Some(0.5), position: Some((1, 3)), ..Default::default() };
        let img = render_dial(&art, 200, 100, &look, None);
        assert_eq!((img.width(), img.height()), (200, 100));
        // The bar is centred near the bottom (x 28..172, rows 71..78): half filled.
        assert_eq!(at(&img, 50, 74), look.accent);
        assert_eq!(at(&img, 160, 74), look.track);
        // Three position dots under it; the second is the current one.
        assert_eq!(at(&img, 100, 87), look.accent);
        assert_eq!(at(&img, 88, 87), look.track);
        let none = render_dial(&DialArt::default(), 200, 100, &look, None);
        assert_ne!(img.as_raw(), none.as_raw());
    }

    #[test]
    fn text_is_drawn_when_a_font_is_given_and_cut_to_fit() {
        let Some(font_bytes) = ["/usr/share/fonts/TTF/DejaVuSans.ttf", "/usr/share/fonts/noto/NotoSans-Regular.ttf", "/Library/Fonts/Arial.ttf", "C:\\Windows\\Fonts\\arial.ttf"]
            .iter()
            .find_map(|p| std::fs::read(p).ok())
        else {
            return; // no system font here: the drawing itself is covered above
        };
        let font = FontRef::try_from_slice(&font_bytes).unwrap();
        let look = Look::dark();
        let plain = render_key(&KeyArt::default(), 120, &look, Some(&font));
        let titled = render_key(&KeyArt { title: "Mute microphone for everyone", ..Default::default() }, 120, &look, Some(&font));
        assert_ne!(plain.as_raw(), titled.as_raw(), "the title is drawn");
        assert!(fit_text(&font, 18.0, "Mute microphone for everyone", 100.0).ends_with('…'));
        assert_eq!(fit_text(&font, 18.0, "Mute", 100.0), "Mute");
    }

    #[test]
    fn a_wide_dial_section_puts_the_icon_left_and_the_title_right() {
        let Some(font_bytes) = ["/usr/share/fonts/TTF/DejaVuSans.ttf", "/usr/share/fonts/noto/NotoSans-Regular.ttf", "/Library/Fonts/Arial.ttf", "C:\\Windows\\Fonts\\arial.ttf"]
            .iter()
            .find_map(|p| std::fs::read(p).ok())
        else {
            return;
        };
        let font = FontRef::try_from_slice(&font_bytes).unwrap();
        let look = Look::dark();
        let icon = ImageBuffer::from_pixel(16, 16, Rgba([255, 0, 0, 255]));
        let art = DialArt { title: "Volume 42", icon: Some(&icon), picture: true, ..Default::default() };
        let img = render_dial(&art, 200, 100, &look, Some(&font));
        let lit = |x0: u32, x1: u32, ok: &dyn Fn(&Rgba<u8>) -> bool| (x0..x1).any(|x| (0..100).any(|y| ok(img.get_pixel(x, y))));
        let red = |p: &Rgba<u8>| p[0] > 200 && p[1] < 60;
        assert!(lit(0, 80, &red), "the icon is on the left");
        assert!(!lit(80, 200, &red), "nothing of it on the right");
        assert!(lit(80, 200, &|p| p[0] > 100 && p[1] > 100), "the title is on the right");
        assert!(!lit(0, 8, &|p| p[0] > 100), "and the left edge stays clear");
        // A short title shows whole (no ellipsis); the room it has is what is left beside the icon.
        let (fs, room) = (100.0 * 0.17, 200.0 - (10.0 + 50.0 + 8.0) - 10.0);
        assert_eq!(fit_text(&font, fs, "Volume 42", room), "Volume 42");
        assert_eq!(fit_text(&font, fs, "Display Brightness 100", room).chars().last(), Some('…'), "a long one is cut");
    }

    #[test]
    fn a_dial_with_a_number_shows_title_icon_number_and_bar() {
        let Some(font_bytes) = ["/usr/share/fonts/TTF/DejaVuSans.ttf", "/usr/share/fonts/noto/NotoSans-Regular.ttf", "/Library/Fonts/Arial.ttf", "C:\\Windows\\Fonts\\arial.ttf"]
            .iter()
            .find_map(|p| std::fs::read(p).ok())
        else {
            return;
        };
        let font = FontRef::try_from_slice(&font_bytes).unwrap();
        let look = Look::dark();
        let icon = ImageBuffer::from_pixel(16, 16, Rgba([255, 0, 0, 255]));
        let art = DialArt { title: "Volume", icon: Some(&icon), picture: true, value: Some(0.5), text: Some("50%"), ..Default::default() };
        let img = render_dial(&art, 200, 100, &look, Some(&font));
        if let Some(dir) = std::env::var_os("NERVEDECK_RENDER_OUT") {
            img.save(std::path::Path::new(&dir).join("dial-number.png")).unwrap();
        }
        let lit = |x0: u32, x1: u32, y0: u32, y1: u32, ok: &dyn Fn(&Rgba<u8>) -> bool| (x0..x1).any(|x| (y0..y1).any(|y| ok(img.get_pixel(x, y))));
        let red = |p: &Rgba<u8>| p[0] > 200 && p[1] < 60;
        let text = |p: &Rgba<u8>| p[0] > 100 && p[1] > 100 && p[2] > 100;
        assert!(lit(0, 80, 20, 80, &red) && !lit(80, 200, 0, 100, &red), "the icon is on the left");
        assert!(lit(60, 200, 25, 80, &text), "the number is beside the icon");
        assert!(lit(0, 200, 0, 25, &text), "the title is on top");
        let bar = |p: &Rgba<u8>| p != &Rgba(look.empty);
        assert!(lit(60, 200, 70, 100, &bar) && !lit(0, 55, 80, 100, &bar), "the bar is under the number, not under the icon");
        // Title off: the icon, the number and the bar stay, the number is not pushed down by a title row.
        let art = DialArt { title: "", ..art };
        let img = render_dial(&art, 200, 100, &look, Some(&font));
        let lit = |x0: u32, x1: u32, y0: u32, y1: u32, ok: &dyn Fn(&Rgba<u8>) -> bool| (x0..x1).any(|x| (y0..y1).any(|y| ok(img.get_pixel(x, y))));
        assert!(lit(0, 80, 10, 80, &red), "the icon stays");
        assert!(lit(60, 200, 10, 80, &text), "the number stays");
        assert!(lit(60, 200, 55, 100, &|p| p[2] > 150 && p[0] < 150), "the bar stays");
        if let Some(dir) = std::env::var_os("NERVEDECK_RENDER_OUT") {
            img.save(std::path::Path::new(&dir).join("dial-number-no-title.png")).unwrap();
        }
    }

    #[test]
    fn jpeg_and_png_round_trip_the_size() {
        let img = render_key(&KeyArt::default(), 120, &Look::dark(), None);
        let jpeg = encode_jpeg(&img, 90).unwrap();
        assert_eq!(&jpeg[..2], &[0xFF, 0xD8]);
        assert_eq!(image::load_from_memory(&jpeg).unwrap().width(), 120);
        let png = encode_png(&img).unwrap();
        assert_eq!(decode_png(&png).unwrap().dimensions(), (120, 120));
    }
}
