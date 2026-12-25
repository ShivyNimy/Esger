//! Recognizes common button pictures — a gear, a trash can, a magnifier — for windows that only
//! paint themselves, where the eyes find shapes but no words.
//!
//! A shape is cut out, shrunk to 28x28 black-and-white the same way tools/icons.py made the
//! templates, and compared with every template drawing. It is named only when it matches one
//! well and clearly better than anything else, so a shape we don't know stays unnamed rather
//! than being pressed by mistake.

/// Where the template drawings came from, for `esger2 licences`.
pub const LICENCE: &str = "Button pictures: 28x28 black-and-white copies of drawings from the Material icons fonts \
(Apache License 2.0: see MATERIAL-ICONS-LICENSE.txt) and Font Awesome solid (CC BY 4.0: see \
FONTAWESOME-LICENSE.txt), made by tools/icons.py.";

use crate::eyes::{Place, Picture};
use crate::icon_templates::ICON_TEMPLATES;

pub const GRID: usize = 28;
const CONTENT: usize = 24;
const BYTES: usize = GRID * GRID / 8;
/// How alike a found shape must be to a template, and how clear of the runner-up.
const SURE: f32 = 0.60;
const CLEAR: f32 = 0.05;

#[derive(Clone, Debug)]
pub struct Icon {
    pub name: &'static str,
    pub place: Place,
    pub sure: f32,
}

/// Ink (row by row) shrunk to GRID x GRID bits the way the templates were made: fitted in
/// CONTENT x CONTENT keeping its proportions, area-averaged, a bit set where at least 40%
/// of the little square is ink. Bit i is bit i % 8 of byte i / 8.
pub fn normalize(ink: &[bool], w: usize, h: usize) -> [u8; BYTES] {
    let scale = CONTENT as f32 / (w.max(h)) as f32;
    let (nw, nh) = (((w as f32 * scale).round() as usize).max(1), ((h as f32 * scale).round() as usize).max(1));
    let mut bits = [0u8; BYTES];
    let (oy, ox) = ((GRID - nh) / 2, (GRID - nw) / 2);
    for row in 0..nh {
        let (fy0, fy1) = (row as f32 * h as f32 / nh as f32, (row + 1) as f32 * h as f32 / nh as f32);
        for col in 0..nw {
            let (fx0, fx1) = (col as f32 * w as f32 / nw as f32, (col + 1) as f32 * w as f32 / nw as f32);
            let (mut inked, mut area) = (0f32, 0f32);
            for y in fy0.floor() as usize..=(fy1.ceil() as usize).saturating_sub(1).min(h - 1) {
                let wy = (fy1.min(y as f32 + 1.0) - fy0.max(y as f32)).max(0.0);
                for x in fx0.floor() as usize..=(fx1.ceil() as usize).saturating_sub(1).min(w - 1) {
                    let wx = (fx1.min(x as f32 + 1.0) - fx0.max(x as f32)).max(0.0);
                    area += wx * wy;
                    if ink[y * w + x] {
                        inked += wx * wy;
                    }
                }
            }
            if area > 0.0 && inked / area >= 0.4 {
                let at = (oy + row) * GRID + ox + col;
                bits[at / 8] |= 1 << (at % 8);
            }
        }
    }
    bits
}

fn alike(a: &[u8; BYTES], b: &[u8; BYTES]) -> f32 {
    let (mut both, mut any) = (0usize, 0usize);
    for i in 0..BYTES {
        both += (a[i] & b[i]).count_ones() as usize;
        any += (a[i] | b[i]).count_ones() as usize;
    }
    both as f32 / any.max(1) as f32
}

/// The closest template and the runner-up, whatever their scores.
fn best(bits: &[u8; BYTES]) -> (&'static str, f32, f32) {
    let mut scored: Vec<(&'static str, f32)> = Vec::new();
    for &(name, drawing) in ICON_TEMPLATES {
        let score = alike(bits, &drawing);
        match scored.iter_mut().find(|(n, _)| *n == name) {
            Some(slot) => slot.1 = slot.1.max(score),
            None => scored.push((name, score)),
        }
    }
    scored.sort_unstable_by(|a, b| b.1.total_cmp(&a.1));
    (scored[0].0, scored[0].1, scored[1].1)
}

/// The name of the closest template, if it is close enough and clearly the closest.
pub fn classify(bits: &[u8; BYTES]) -> Option<(&'static str, f32)> {
    let (name, score, second) = best(bits);
    (score >= SURE && score - second >= CLEAR).then_some((name, score))
}

/// The ink of one place: pixels far from the colour around the place, cut to what is inked,
/// with the place of the ink itself.
fn mask(p: &Picture, b: &Place) -> Option<(Vec<bool>, Place)> {
    let (left, top) = (b.left.saturating_sub(2), b.top.saturating_sub(2));
    let (right, bottom) = ((b.right + 2).min(p.w), (b.bottom + 2).min(p.h));
    let (w, h) = (right - left, bottom - top);
    if w < 4 || h < 4 {
        return None;
    }
    let mut rim: Vec<u8> = (0..w).flat_map(|x| [p.px[top * p.w + left + x], p.px[(bottom - 1) * p.w + left + x]])
        .chain((0..h).flat_map(|y| [p.px[(top + y) * p.w + left], p.px[(top + y) * p.w + right - 1]])).collect();
    let mid = rim.len() / 2;
    let ground = *rim.select_nth_unstable(mid).1;
    let far = |x: usize, y: usize| (p.px[(top + y) * p.w + left + x] as i32 - ground as i32).abs() > 36;
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0usize, 0usize);
    for y in 0..h {
        for x in 0..w {
            if far(x, y) {
                x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x + 1); y1 = y1.max(y + 1);
            }
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let (iw, ih) = (x1 - x0, y1 - y0);
    let mut ink = vec![false; iw * ih];
    for y in y0..y1 {
        for x in x0..x1 {
            ink[(y - y0) * iw + x - x0] = far(x, y);
        }
    }
    let filled = ink.iter().filter(|v| **v).count() as f32 / ink.len() as f32;
    (0.05..0.85).contains(&filled).then(|| (ink, Place { left: left + x0, top: top + y0, right: left + x1, bottom: top + y1 }))
}

fn overlap(a: &Place, b: &Place) -> usize {
    let w = a.right.min(b.right).saturating_sub(a.left.max(b.left));
    let h = a.bottom.min(b.bottom).saturating_sub(a.top.max(b.top));
    w * h
}

fn root(parent: &mut [usize], mut a: usize) -> usize {
    while parent[a] != a {
        parent[a] = parent[parent[a]];
        a = parent[a];
    }
    a
}

/// Groups of touching-ish patches. A picture like three dots or a menu is several patches
/// that belong to one drawing; letters of a word also group, and are left out by the caller
/// passing the places of the text lines. Patches that overlap belong together too: the
/// outline of a drawing can come back in overlapping pieces.
fn groups(parts: &[Place]) -> Vec<Place> {
    let mut sorted: Vec<Place> = parts.to_vec();
    sorted.sort_unstable_by_key(|b| (b.top, b.left));
    let mut parent: Vec<usize> = (0..sorted.len()).collect();
    for i in 0..sorted.len() {
        let a = sorted[i];
        let reach = (a.h() / 3).clamp(6, 10);
        for (j, b) in sorted.iter().enumerate().skip(i + 1) {
            if b.top > a.bottom + 10 {
                break;
            }
            if a.left < b.right + reach && b.left < a.right + reach && a.top < b.bottom + reach && b.top < a.bottom + reach {
                let (ra, rb) = (root(&mut parent, i), root(&mut parent, j));
                if ra != rb {
                    parent[rb] = ra;
                }
            }
        }
    }
    let (mut places, mut roots): (Vec<Place>, Vec<usize>) = (Vec::new(), Vec::new());
    for (i, b) in sorted.iter().enumerate() {
        let r = root(&mut parent, i);
        match roots.iter().position(|&x| x == r) {
            Some(k) => {
                let g = &mut places[k];
                *g = Place { left: g.left.min(b.left), top: g.top.min(b.top), right: g.right.max(b.right), bottom: g.bottom.max(b.bottom) };
            }
            None => {
                roots.push(r);
                places.push(*b);
            }
        }
    }
    let mut merged = true;
    while merged {
        merged = false;
        'outer: for i in 0..places.len() {
            for j in (i + 1)..places.len() {
                if overlap(&places[i], &places[j]) > 0 {
                    let (a, b) = (places[i], places[j]);
                    places[i] = Place {
                        left: a.left.min(b.left),
                        top: a.top.min(b.top),
                        right: a.right.max(b.right),
                        bottom: a.bottom.max(b.bottom),
                    };
                    places.remove(j);
                    merged = true;
                    break 'outer;
                }
            }
        }
    }
    places
}

/// One candidate place: too small, too wide, or over text is not a button picture.
fn try_place(p: &Picture, place: &Place, text: &[Place]) -> Option<Icon> {
    let (w, h) = (place.w(), place.h());
    if !(10..=128).contains(&w) || !(10..=128).contains(&h) || !(0.3..=3.2).contains(&(w as f32 / h as f32)) {
        return None;
    }
    let (centre, middle) = ((place.left + place.right) / 2, (place.top + place.bottom) / 2);
    if text.iter().any(|t| overlap(place, t) * 4 > w * h || ((t.left..t.right).contains(&centre) && (t.top..t.bottom).contains(&middle))) {
        return None;
    }
    let (ink, inked) = mask(p, place)?;
    classify(&normalize(&ink, inked.w(), inked.h())).map(|(name, sure)| Icon { name, place: inked, sure })
}

/// Button pictures among the patches, outside the places that already hold text.
pub fn find_icons(p: &Picture, parts: &[Place], text: &[Place]) -> Vec<Icon> {
    let clusters = groups(parts);
    let mut found: Vec<Icon> = clusters.iter().filter_map(|place| try_place(p, place, text)).collect();
    // A drawing whose outline broke where its long sides were taken for borders arrives as
    // pieces stacked on each other (a menu's bars, a house's roof and walls). Try stacks of
    // pieces together too — but only where nothing was already recognized there, so two
    // buttons stacked in a toolbar stay two, and pieces touching a text line never stack,
    // because under a button the words are more likely than another piece of the button.
    let touches_text = |place: &Place| text.iter().any(|t| overlap(place, t) > 0);
    let mut parent: Vec<usize> = (0..clusters.len()).collect();
    for i in 0..clusters.len() {
        for j in (i + 1)..clusters.len() {
            let (a, b) = (clusters[i], clusters[j]);
            let x_shared = a.right.min(b.right).saturating_sub(a.left.max(b.left));
            let y_gap = b.top.max(a.top).saturating_sub(a.bottom.min(b.bottom));
            if x_shared * 5 >= a.w().min(b.w()) * 3 && y_gap <= a.h().min(b.h()).max(6) && !touches_text(&a) && !touches_text(&b) {
                let (ra, rb) = (root(&mut parent, i), root(&mut parent, j));
                if ra != rb {
                    parent[rb] = ra;
                }
            }
        }
    }
    let (mut by_root, mut roots): (Vec<Place>, Vec<usize>) = (Vec::new(), Vec::new());
    for (i, c) in clusters.iter().enumerate() {
        let r = root(&mut parent, i);
        match roots.iter().position(|&x| x == r) {
            Some(k) => {
                let g = &mut by_root[k];
                *g = Place { left: g.left.min(c.left), top: g.top.min(c.top), right: g.right.max(c.right), bottom: g.bottom.max(c.bottom) };
            }
            None => {
                roots.push(r);
                by_root.push(*c);
            }
        }
    }
    for both in by_root {
        if both == clusters[0] || clusters.contains(&both) {
            continue;
        }
        if found.iter().any(|f| overlap(&both, &f.place) > 0) {
            continue;
        }
        if let Some(icon) = try_place(p, &both, text) {
            found.push(icon);
        }
    }
    found.sort_by(|a, b| b.sure.total_cmp(&a.sure));
    let mut kept: Vec<Icon> = Vec::new();
    for icon in found {
        if kept.len() < 64 && kept.iter().all(|k| overlap(&icon.place, &k.place) * 5 < icon.place.w() * icon.place.h()) {
            kept.push(icon);
        }
    }
    kept.sort_unstable_by_key(|k| (k.place.top, k.place.left));
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(w: usize, h: usize) -> Picture {
        Picture { w, h, px: vec![245; w * h] }
    }

    fn rect(p: &mut Picture, l: usize, t: usize, r: usize, b: usize, v: u8) {
        for y in t..b {
            p.px[y * p.w + l..y * p.w + r].fill(v);
        }
    }

    fn segment(p: &mut Picture, a: (f32, f32), b: (f32, f32), thick: f32) {
        let (x0, x1) = ((a.0.min(b.0) - thick) as usize, (a.0.max(b.0) + thick) as usize);
        let (y0, y1) = ((a.1.min(b.1) - thick) as usize, (a.1.max(b.1) + thick) as usize);
        for y in y0..=y1.min(p.h - 1) {
            for x in x0..=x1.min(p.w - 1) {
                let (ex, ey) = (x as f32 - a.0, y as f32 - a.1);
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let at = ((ex * dx + ey * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                let (nx, ny) = (ex - at * dx, ey - at * dy);
                if nx * nx + ny * ny <= thick * thick {
                    p.px[y * p.w + x] = 30;
                }
            }
        }
    }

    fn polygon(p: &mut Picture, pts: &[(f32, f32)], v: u8) {
        let (x0, x1) = (pts.iter().map(|q| q.0).fold(f32::MAX, f32::min) as usize, pts.iter().map(|q| q.0).fold(0.0, f32::max) as usize);
        let (y0, y1) = (pts.iter().map(|q| q.1).fold(f32::MAX, f32::min) as usize, pts.iter().map(|q| q.1).fold(0.0, f32::max) as usize);
        for y in y0..=y1.min(p.h - 1) {
            for x in x0..=x1.min(p.w - 1) {
                let mut inside = false;
                for i in 0..pts.len() {
                    let (ax, ay) = pts[i];
                    let (bx, by) = pts[(i + 1) % pts.len()];
                    if (ay > y as f32) != (by > y as f32) && (x as f32) < (bx - ax) * (y as f32 - ay) / (by - ay) + ax {
                        inside = !inside;
                    }
                }
                if inside {
                    p.px[y * p.w + x] = v;
                }
            }
        }
    }

    fn drawn() -> Picture {
        let mut p = picture(640, 200);
        // plus
        rect(&mut p, 47, 25, 55, 75, 30);
        rect(&mut p, 25, 42, 77, 58, 30);
        // cross
        segment(&mut p, (105.0, 28.0), (155.0, 78.0), 5.0);
        segment(&mut p, (105.0, 78.0), (155.0, 28.0), 5.0);
        // play: a triangle
        polygon(&mut p, &[(218.0, 30.0), (218.0, 74.0), (258.0, 52.0)], 30);
        // house with a door
        polygon(&mut p, &[(350.0, 28.0), (398.0, 74.0), (380.0, 74.0), (380.0, 118.0), (320.0, 118.0), (320.0, 74.0), (302.0, 74.0)], 30);
        rect(&mut p, 339, 90, 361, 118, 245);
        // trash can: lid, handle, tapered bin with two slots
        rect(&mut p, 524, 46, 598, 54, 30);
        rect(&mut p, 553, 38, 569, 45, 30);
        polygon(&mut p, &[(530.0, 60.0), (592.0, 60.0), (582.0, 124.0), (540.0, 124.0)], 30);
        rect(&mut p, 551, 72, 559, 114, 245);
        rect(&mut p, 565, 72, 573, 114, 245);
        p
    }

    #[test]
    fn drawn_buttons_get_their_names() {
        let p = drawn();
        let ink = crate::eyes::edges(&p);
        let parts = crate::eyes::components(&p, &ink);
        let found = find_icons(&p, &parts, &[]);
        let names: Vec<&str> = found.iter().map(|i| i.name).collect();
        assert_eq!(names, ["Close", "Add", "Home", "Play", "Delete"], "{names:?} from {found:?}");
    }

    #[test]
    fn a_blank_screen_and_a_template_itself() {
        let p = picture(200, 120);
        let ink = crate::eyes::edges(&p);
        assert!(find_icons(&p, &crate::eyes::components(&p, &ink), &[]).is_empty());
        let (name, drawing) = &ICON_TEMPLATES[0];
        assert_eq!(classify(drawing).map(|c| c.0), Some(*name));
    }

    #[test]
    fn normalize_fits_to_the_middle() {
        let ink = vec![true; 40 * 40];
        let bits = normalize(&ink, 40, 40);
        let at = |r: usize, c: usize| bits[(r * GRID + c) / 8] >> ((r * GRID + c) % 8) & 1;
        assert_eq!(at(2, 2), 1);
        assert_eq!(at(25, 25), 1);
        assert_eq!(at(0, 0), 0);
        assert_eq!(at(27, 27), 0);
    }
}
