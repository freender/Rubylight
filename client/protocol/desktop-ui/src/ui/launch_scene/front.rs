//! Prototype: a start on a TV whose Home slides. Play stays where it was pressed, with a ring that turns around
//! it, over the game's art. The launcher shows it until the first picture, the launch curtain after that, and a
//! start that failed has its way on in Play's place.

use super::super::*;
use crate::glyphs::{self, Piece};
use crate::ui::control_center::tile::RADIUS;
use crate::ui::home::slides::{self, Face, Name, PLAY_TILE, Place, WORD_GAP};
use crate::ui::stage::{self, Picture};
use crate::ui::{design_tokens as t, frame, transition};

/// The ring around Play: its air and line, how long a turn takes, and how much of it is drawn.
const RING_AIR: f32 = 3.0;
const RING_LINE: f32 = 4.0;
const TURN_SECONDS: f64 = 1.1;
const RING_PART: f32 = 0.35;
/// From that word to the lines under it, and how much of the page those may take.
const LINES_GAP: f32 = 2.0;
const LINES_SHARE: f32 = 0.84;
/// The keys stand here, as a share of the window's height, and at least this far under the lines.
const KEYS_AT: f32 = 0.864;
const KEYS_GAP: f32 = 22.0;
const KEYS_H: f32 = 32.0;
const KEYS_BETWEEN: f32 = 24.0;
const CAP_GAP: f32 = 8.0;

/// What the ring says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) enum Ring {
    /// The start is under way. Without motion the ring is drawn as far as the start has come, where that is
    /// known.
    Turning(Option<f32>),
    /// It waits for the player.
    Waits,
}

/// What can be done, on the key that does it. A pointer or a screen reader presses it here.
pub(in crate::ui) struct KeyHint<'a> {
    pub id: Id,
    pub pieces: &'a [Piece],
    pub does: &'a str,
}

/// A line under the word. It is left out where it does not fit.
pub(in crate::ui) struct Under<'a> {
    pub words: &'a str,
    pub ink: Color32,
    pub rows: usize,
}

pub(in crate::ui) struct Start<'a> {
    pub game: Id,
    pub picture: Picture,
    pub status: stage::Line,
    pub title: &'a str,
    /// What happens now, under Play.
    pub word: &'a str,
    pub lines: Vec<Under<'a>>,
    pub ring: Ring,
    pub keys: &'a [KeyHint<'a>],
}

/// The page's room from side to side, as every page of the launcher has it.
fn page(ctx: &egui::Context) -> Rect {
    let window = ctx.content_rect();
    let (left, right) = frame::margins(ctx);
    window
        .with_min_x(window.left() + left)
        .with_max_x(window.right() - right)
}

impl Start<'_> {
    /// Draws the start over the whole window. The key that was pressed on the screen.
    pub(in crate::ui) fn show(self, ui: &mut Ui) -> Option<Id> {
        let ctx = ui.ctx().clone();
        let window = ctx.content_rect();
        let page = page(&ctx);
        slides::art(ui, self.game, self.picture, 0.0, 0.0);
        let place = Place::last(&ctx);
        let come = transition::turned_in(&ctx);
        ui.scope_builder(UiBuilder::new().max_rect(page), |ui| {
            let name = Name::set(ui, self.title, Some(&self.status), &[]);
            name.paint_coming(ui, window.top() + place.name, come);
        });
        let at = pos2(window.center().x, window.top() + place.play);
        let said = slides::play_said(&ctx);
        let face = Face {
            icon: Icon::Play,
            label: &said,
            working: false,
        };
        let tile = Rect::from_center_size(at, PLAY_TILE);
        slides::paint_play(ui, tile, &face, true);
        ui.multiply_opacity(come);
        ring(ui, tile, self.ring);

        let mut y = word(ui, at, self.word) + LINES_GAP;
        for line in &self.lines {
            let format = egui::TextFormat {
                font_id: regular(text::BODY),
                color: line.ink,
                line_height: Some(t::TYPE_BODY_LINE),
                ..Default::default()
            };
            let mut job = egui::text::LayoutJob::single_section(line.words.to_owned(), format);
            job.wrap.max_width = page.width() * LINES_SHARE;
            job.wrap.max_rows = line.rows;
            job.halign = Align::Center;
            let galley = ui.painter().layout_job(job);
            let h = galley.size().y;
            ui.painter().galley(pos2(at.x, y), galley, line.ink);
            y += h;
        }
        let lowest = window.bottom() - safe_area::safe_area(&ctx).bottom - KEYS_H / 2.0;
        let keys = (window.top() + window.height() * KEYS_AT)
            .max(y + KEYS_GAP)
            .min(lowest);
        key_line(ui, pos2(at.x, keys), self.keys)
    }
}

/// What happens now, under Play with its middle `at`, and where that ends.
fn word(ui: &Ui, at: Pos2, words: &str) -> f32 {
    let top = pos2(at.x, at.y + PLAY_TILE.y / 2.0 + WORD_GAP);
    let font = semibold(text::BODY);
    ui.painter()
        .text(top, egui::Align2::CENTER_TOP, words, font, *ON_SURFACE);
    top.y + t::TYPE_BODY_LINE
}

fn ring(ui: &Ui, tile: Rect, ring: Ring) {
    const POINTS: usize = 160;
    const FRAME: std::time::Duration = std::time::Duration::from_nanos(1_000_000_000 / 60);
    let ctx = ui.ctx();
    let off = RING_AIR + RING_LINE / 2.0;
    let (rect, r) = (tile.expand(off), f32::from(RADIUS) + off);
    let painter = ui.painter();
    let whole = |ink| {
        let line = Stroke::new(RING_LINE, ink);
        painter.rect_stroke(rect, r, line, egui::StrokeKind::Middle);
    };
    let done = match ring {
        Ring::Waits => {
            whole(*WARN);
            return;
        }
        Ring::Turning(done) => done,
    };
    let ink = *ON_SURFACE;
    whole(ink.gamma_multiply(0.19));
    let (from, part) = if spring::motion(ctx) {
        ctx.request_repaint_after(FRAME);
        let time = ctx.input(|i| i.time);
        ((time / TURN_SECONDS).fract() as f32, RING_PART)
    } else {
        (0.0, done.unwrap_or(RING_PART))
    };
    if part <= 0.0 {
        return;
    }
    let arc: Vec<Pos2> = (0..=POINTS)
        .map(|n| on_edge(rect, r, from + part * n as f32 / POINTS as f32))
        .collect();
    for end in [arc[0], arc[POINTS]] {
        painter.circle_filled(end, RING_LINE / 2.0, ink);
    }
    painter.add(egui::Shape::line(arc, Stroke::new(RING_LINE, ink)));
}

/// The place on the edge of `rect` with corners `r` that is `share` of the way around, from the middle of its
/// top to the right.
fn on_edge(rect: Rect, r: f32, share: f32) -> Pos2 {
    use std::f32::consts::FRAC_PI_2;
    let inner = rect.shrink(r);
    let (w, h) = (inner.width(), inner.height());
    let bend = r * FRAC_PI_2;
    let mut way = (share.rem_euclid(1.0) * (2.0 * (w + h) + 4.0 * bend)) + w / 2.0;
    let corners = [
        (inner.right_top(), w),
        (inner.right_bottom(), h),
        (inner.left_bottom(), w),
        (inner.left_top(), h),
        (inner.right_top(), w),
    ];
    for (n, (corner, side)) in corners.into_iter().enumerate() {
        let out = n as f32 * FRAC_PI_2 - FRAC_PI_2;
        if way <= side {
            let along = Vec2::angled(out + FRAC_PI_2);
            return corner + r * Vec2::angled(out) - along * (side - way);
        }
        way -= side;
        if way <= bend {
            return corner + r * Vec2::angled(out + way / r);
        }
        way -= bend;
    }
    pos2(rect.center().x, rect.top())
}

/// The keys side by side with their middle `at`.
fn key_line(ui: &Ui, at: Pos2, keys: &[KeyHint<'_>]) -> Option<Id> {
    let ink = *ON_SURFACE_VARIANT;
    let set: Vec<_> = keys
        .iter()
        .map(|key| {
            let font = regular(t::TYPE_SUB_SIZE);
            let does = ui.painter().layout_no_wrap(key.does.to_owned(), font, ink);
            let cap = if key.pieces.is_empty() {
                0.0
            } else {
                glyphs::hint_width(ui, key.pieces) + CAP_GAP
            };
            (key, does, cap)
        })
        .collect();
    let words: f32 = set.iter().map(|(_, does, cap)| does.size().x + cap).sum();
    let mut x = at.x - (words + KEYS_BETWEEN * set.len().saturating_sub(1) as f32) / 2.0;
    let mut pressed = None;
    for (key, does, cap) in set {
        let size = vec2(cap + does.size().x, KEYS_H);
        let rect = Rect::from_min_size(pos2(x, at.y - KEYS_H / 2.0), size);
        let response = ui.interact(rect.expand2(vec2(8.0, 0.0)), key.id, Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, key.does));
        if cap > 0.0 {
            glyphs::paint_hint(ui, pos2(x, at.y), key.pieces);
        }
        let words = pos2(x + cap, at.y - does.size().y / 2.0);
        ui.painter().galley(words, does, ink);
        if response.clicked() {
            pressed = Some(key.id);
        }
        x = rect.right() + KEYS_BETWEEN;
    }
    pressed
}

/// Takes OK away: only Back ends a start here, so a second press of Play does not. A screen reader's press of
/// what has the focus still counts.
pub(super) fn drop_ok(ctx: &egui::Context) {
    ctx.input_mut(|i| {
        i.events.retain(|e| {
            !matches!(
                e,
                egui::Event::Key {
                    key: Key::Enter | Key::Space,
                    pressed: true,
                    ..
                }
            )
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_goes_around_the_tile_to_the_right_and_meets_itself() {
        let rect = Rect::from_center_size(pos2(200.0, 100.0), vec2(186.0, 86.0));
        let at = |share| on_edge(rect, 17.0, share);
        let near = |a: Pos2, b: Pos2| assert!(a.distance(b) < 0.01, "{a:?} {b:?}");
        near(at(0.0), rect.center_top());
        near(at(0.25), rect.right_center());
        near(at(0.5), rect.center_bottom());
        near(at(0.75), rect.left_center());
        near(at(1.0), at(0.0));
        // No jump on the way, and never off the edge.
        for n in 0..1000 {
            let (here, next) = (at(n as f32 / 1000.0), at((n + 1) as f32 / 1000.0));
            assert!(here.distance(next) < 0.6, "{n}");
            assert!(rect.expand(0.01).contains(here));
            assert!(!rect.shrink(5.0).contains(here), "{n}: {here:?}");
        }
    }
}
