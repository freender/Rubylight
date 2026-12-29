//! Prototype: a start from a Home that slides. Play stays where it was pressed, with a ring that turns around
//! it, over the game's art. The launcher shows it until the first picture, the launch curtain after that, and a
//! start that failed has its way on in Play's place.

use super::super::*;
use crate::glyphs::{self, Piece};
use crate::ui::home::slides::{self, Name, PLAY_SIZE, Place, Round, WORD_GAP};
use crate::ui::stage::{self, Picture};
use crate::ui::{design_tokens as t, frame, transition};

/// The ring around Play: its air and line, how long a turn takes, and how much of it is drawn.
const RING_AIR: f32 = 3.0;
const RING_LINE: f32 = 4.0;
const TURN_SECONDS: f64 = 1.1;
const RING_PART: f32 = 0.35;
/// From the word under Play to the lines under it, and how much of the page those may take.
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
    /// What happens now, in Play's own place for its word.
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
        let face = Round {
            icon: Icon::Play,
            said: "",
            tone: Tone::Primary,
            working: false,
        };
        let disc = Rect::from_center_size(at, Vec2::splat(PLAY_SIZE));
        slides::paint_disc(ui, disc, &face, true);
        ui.multiply_opacity(come);
        ring(ui, at, self.ring);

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

/// The word under a round button with its middle `at`, and where it ends.
pub(super) fn word(ui: &Ui, at: Pos2, words: &str) -> f32 {
    let top = pos2(at.x, at.y + PLAY_SIZE / 2.0 + WORD_GAP);
    let font = semibold(text::BODY);
    ui.painter()
        .text(top, egui::Align2::CENTER_TOP, words, font, *ON_SURFACE);
    top.y + t::TYPE_BODY_LINE
}

fn ring(ui: &Ui, center: Pos2, ring: Ring) {
    const POINTS: usize = 48;
    const FRAME: std::time::Duration = std::time::Duration::from_nanos(1_000_000_000 / 60);
    use std::f32::consts::{FRAC_PI_2, TAU};
    let ctx = ui.ctx();
    let radius = PLAY_SIZE / 2.0 + RING_AIR + RING_LINE / 2.0;
    let painter = ui.painter();
    let done = match ring {
        Ring::Waits => {
            painter.circle_stroke(center, radius, Stroke::new(RING_LINE, *WARN));
            return;
        }
        Ring::Turning(done) => done,
    };
    let ink = *ON_SURFACE;
    let track = Stroke::new(RING_LINE, ink.gamma_multiply(0.19));
    painter.circle_stroke(center, radius, track);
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
        .map(|n| {
            let turn = from + part * n as f32 / POINTS as f32;
            center + radius * Vec2::angled(turn * TAU - FRAC_PI_2)
        })
        .collect();
    for end in [arc[0], arc[POINTS]] {
        painter.circle_filled(end, RING_LINE / 2.0, ink);
    }
    painter.add(egui::Shape::line(arc, Stroke::new(RING_LINE, ink)));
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
        let response = ui.interact(rect.expand2(vec2(16.0, 6.0)), key.id, Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, key.does));
        if key.pieces.is_empty() {
            // For a finger or a mouse it is a button.
            let around = rect.expand2(vec2(16.0, 6.0));
            let round = around.height() / 2.0;
            ui.painter().rect_filled(around, round, *SURFACE_HIGH);
        }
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
