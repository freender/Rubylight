//! The swipe back on an iPhone or iPad: the page follows the finger, and the page Back leads to shows
//! beneath it. Only what is painted moves. The page beneath is its last picture, since the launcher draws one
//! page at a time; without one there is plain ground. Back itself runs as the finger lifts, and what is left of
//! the old page slides away over the new one, which can be used at once.

use std::sync::Arc;

use egui::emath::TSTransform;
use egui::epaint::{ClippedShape, Mesh};
use egui::{Color32, Context, Rect, Shape, TextureId, Ui, Vec2, pos2, vec2};

use super::transition::{self, Mark};
use super::{Dialog, Launcher, Screen, frame, numpad, spring};

/// How long a page takes to its place, or off the screen, once the finger has gone.
const SETTLE_SECONDS: f64 = 0.25;
/// How far the page beneath starts off its place, as a share of the window's width.
const BENEATH: f32 = 0.3;
/// How much the page beneath is dimmed at first.
const DIM: f32 = 0.25;
/// The shadow a page casts on the one beneath it.
const SHADOW: f32 = 16.0;
/// How many pages keep a picture.
const PICTURES: usize = 8;

/// What the finger does. A share of the window's width is negative for a swipe from the right edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EdgeSwipe {
    Moved(f32),
    /// It lifted far enough in, or with a flick.
    Back,
    /// It lifted too early, or something else took it.
    Stays,
}

/// A page as the player tells it from another: the same screen can hold two of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Page {
    screen: Screen,
    section: bool,
    searching: bool,
}

/// What a page looked like last.
#[derive(Clone)]
struct Picture {
    page: Page,
    screen: Rect,
    ppp: f32,
    shapes: Arc<Vec<ClippedShape>>,
}

#[derive(Default)]
enum Step {
    #[default]
    Rest,
    Held(f32),
    /// Back to its place, from where the finger left it.
    Returns {
        from: f32,
        since: f64,
    },
    /// Back has run: the page it left slides off the new one.
    Leaves {
        picture: Picture,
        from: f32,
        since: f64,
    },
}

#[derive(Default)]
pub(super) struct PageSwipe {
    told: Option<EdgeSwipe>,
    step: Step,
    /// This frame's Back is the swipe's.
    back: bool,
    last: Option<Picture>,
    /// The pages left, the latest at the end.
    pictures: Vec<Picture>,
}

/// From 0 to 1 since `since`, slowing down.
fn eased(now: f64, since: f64) -> f32 {
    let t = ((now - since) / SETTLE_SECONDS).clamp(0.0, 1.0) as f32;
    1.0 - (1.0 - t).powi(3)
}

impl PageSwipe {
    /// How far the page on top is off its place, and whether that is the page left behind.
    fn along(&self, now: f64) -> Option<(f32, bool)> {
        match &self.step {
            Step::Rest => None,
            Step::Held(along) => Some((*along, false)),
            Step::Returns { from, since } => Some((from * (1.0 - eased(now, *since)), false)),
            Step::Leaves { from, since, .. } => {
                let side = if *from < 0.0 { -1.0 } else { 1.0 };
                Some((egui::lerp(*from..=side, eased(now, *since)), true))
            }
        }
    }

    fn done(&self, now: f64) -> bool {
        match &self.step {
            Step::Returns { since, .. } | Step::Leaves { since, .. } => {
                now - since >= SETTLE_SECONDS
            }
            _ => false,
        }
    }

    /// Lets go of the page where it is.
    fn release(&mut self, now: f64) {
        if let Step::Held(from) = self.step {
            self.step = Step::Returns { from, since: now };
        }
    }

    fn keep(&mut self, picture: Picture) {
        self.pictures.retain(|old| old.page != picture.page);
        if self.pictures.len() >= PICTURES {
            self.pictures.remove(0);
        }
        self.pictures.push(picture);
    }
}

impl Picture {
    /// Paints it `by` points off its place, on ground of its own. A window of another size gets the ground only.
    fn paint(&self, ui: &Ui, by: f32) {
        let ctx = ui.ctx();
        let by = vec2(by, 0.0);
        ground(ui, by);
        if self.screen != ctx.content_rect() || self.ppp != ctx.pixels_per_point() {
            return;
        }
        let mut painter = ctx.layer_painter(ui.layer_id());
        for clipped in self.shapes.iter() {
            if let Some(mut shape) = renewed(ctx, &clipped.shape) {
                shape.transform(TSTransform::from_translation(by));
                painter.set_clip_rect(clipped.clip_rect.translate(by));
                painter.add(shape);
            }
        }
    }
}

/// A kept shape as it can be painted now: the glyphs may have moved in their texture since, and a cover may
/// have been dropped.
fn renewed(ctx: &Context, shape: &Shape) -> Option<Shape> {
    match shape {
        Shape::Vec(shapes) => Some(Shape::Vec(
            shapes.iter().filter_map(|s| renewed(ctx, s)).collect(),
        )),
        Shape::Text(text) => {
            let mut text = text.clone();
            let job = (*text.galley.job).clone();
            text.galley = ctx.fonts_mut(|f| f.layout_job(job));
            Some(Shape::Text(text))
        }
        Shape::Callback(_) => None,
        other => {
            let id = other.texture_id();
            let there =
                matches!(id, TextureId::Managed(_)) && ctx.tex_manager().read().meta(id).is_some();
            there.then(|| other.clone())
        }
    }
}

fn ground(ui: &Ui, by: Vec2) {
    let ctx = ui.ctx();
    let screen = ctx.content_rect().translate(by);
    ctx.layer_painter(ui.layer_id())
        .rect_filled(screen, 0.0, frame::canvas(ctx));
}

/// Where the page beneath stands while the one on top is `along` off its place.
fn beneath(along: f32) -> f32 {
    -along.signum() * BENEATH * (1.0 - along.abs())
}

/// Dims the page beneath, and the shadow of the one on top at its edge.
fn shade(ui: &Ui, along: f32) {
    let ctx = ui.ctx();
    let screen = ctx.content_rect();
    let left = 1.0 - along.abs();
    let painter = ctx.layer_painter(ui.layer_id());
    let black = |alpha: f32| Color32::from_black_alpha((alpha * 255.0) as u8);
    painter.rect_filled(screen, 0.0, black(DIM * left));
    let edge = if along < 0.0 {
        screen.right()
    } else {
        screen.left()
    } + along * screen.width();
    let mut shadow = Mesh::default();
    for (x, color) in [
        (edge, black(DIM * left)),
        (edge - along.signum() * SHADOW, Color32::TRANSPARENT),
    ] {
        shadow.colored_vertex(pos2(x, screen.top()), color);
        shadow.colored_vertex(pos2(x, screen.bottom()), color);
    }
    shadow.add_triangle(0, 1, 2);
    shadow.add_triangle(1, 3, 2);
    painter.add(shadow);
}

impl Launcher {
    /// Whether the page has a way back, on this screen or to the one before.
    pub fn leads_back(&self, ctx: &Context) -> bool {
        self.section_over_list() || self.has_back(ctx)
    }

    /// Whether a swipe moves the page. Otherwise it is Escape as it ends: with reduced motion, and with
    /// something open that Escape closes first.
    pub fn follows_swipe(&self, ctx: &Context) -> bool {
        spring::motion(ctx)
            && self.screen != Screen::HdrCalibration
            && !self.swipe_covered(ctx)
            && self.leads_back(ctx)
    }

    /// What the finger does now, None without one.
    pub fn edge_swipe(&mut self, swipe: Option<EdgeSwipe>) {
        let held = matches!(self.page_swipe.step, Step::Held(_));
        self.page_swipe.told = swipe.or(held.then_some(EdgeSwipe::Stays));
    }

    fn swipe_covered(&self, ctx: &Context) -> bool {
        !matches!(self.dialog, Dialog::None)
            || egui::Popup::is_any_open(ctx)
            || self.library_popover.is_some()
            || self.split_pick.is_some()
            || numpad::is_open(ctx)
            || self.work_ui.has_open_dialog()
    }

    fn page(&self) -> Page {
        Page {
            screen: self.screen,
            section: self.section_over_list(),
            searching: self.searching(),
        }
    }

    /// The last picture of the page Back leads to.
    fn page_beneath(&self) -> Option<&Picture> {
        let page = self.page();
        let stays = (page.section && !self.settings_view.page_linked)
            || (page.searching && !self.search_pushed);
        let above = self.page_above();
        self.page_swipe.pictures.iter().rev().find(|p| {
            if stays {
                p.page.screen == page.screen && !p.page.section && !p.page.searching
            } else {
                p.page.screen == above
            }
        })
    }

    /// Before the page is drawn: takes the finger's news, and paints what shows beneath the page.
    pub(super) fn start_swipe(&mut self, ui: &mut Ui, blocked: bool) -> (Page, Mark) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let page = self.page();
        let follows = !blocked && self.follows_swipe(&ctx);
        let swipe = &mut self.page_swipe;
        if swipe.last.as_ref().is_some_and(|last| last.page != page)
            && let Some(left) = swipe.last.take()
        {
            swipe.keep(left);
        }
        if swipe.done(now) {
            swipe.step = Step::Rest;
        }
        swipe.back = false;
        match swipe.told.take() {
            Some(EdgeSwipe::Moved(along)) if follows => {
                swipe.step = Step::Held(along.clamp(-1.0, 1.0));
            }
            Some(EdgeSwipe::Back) if follows => {
                if !matches!(swipe.step, Step::Held(_)) {
                    swipe.step = Step::Held(0.0);
                }
                swipe.back = true;
                self.back_pressed = true;
            }
            Some(_) => swipe.release(now),
            None if !follows => swipe.release(now),
            None => {}
        }
        if let Some((along, false)) = self.page_swipe.along(now) {
            let width = ctx.content_rect().width();
            if let Some(picture) = self.page_beneath() {
                picture.paint(ui, beneath(along) * width);
            }
            shade(ui, along);
            ground(ui, vec2(along * width, 0.0));
        }
        (page, Mark::here(ui))
    }

    /// Back for the swipe: a settings section closes for its list first. True when that was all.
    pub(super) fn swipe_leaves_section(&mut self) -> bool {
        self.page_swipe.back && self.section_over_list() && self.escape_search()
    }

    /// After the page is drawn: moves it to where the finger has it, and keeps its picture.
    pub(super) fn end_swipe(&mut self, ui: &mut Ui, drawn: (Page, Mark), blocked: bool) {
        let ctx = ui.ctx().clone();
        if !self.ios || !spring::motion(&ctx) {
            self.page_swipe = PageSwipe::default();
            return;
        }
        let (page, from) = drawn;
        let painted = from.to_here(ui);
        if !blocked {
            self.page_swipe.last = Some(Picture {
                page,
                screen: ctx.content_rect(),
                ppp: ctx.pixels_per_point(),
                shapes: Arc::new(painted.shapes(&ctx)),
            });
        }
        let now = ctx.input(|i| i.time);
        if let Some((along, left)) = self.page_swipe.along(now) {
            let width = ctx.content_rect().width();
            let off = if left { beneath(along) } else { along };
            painted.shift(&ctx, vec2(off * width, 0.0));
            if let Step::Leaves { picture, .. } = &self.page_swipe.step {
                shade(ui, along);
                picture.paint(ui, along * width);
            }
            ctx.request_repaint();
        }
        if !std::mem::take(&mut self.page_swipe.back) {
            return;
        }
        // Back may have asked something instead, and the page stays.
        let turned = self.page() != page;
        let swipe = &mut self.page_swipe;
        if let (true, Step::Held(from), Some(picture)) = (turned, &swipe.step, &swipe.last) {
            swipe.step = Step::Leaves {
                picture: picture.clone(),
                from: *from,
                since: now,
            };
            transition::forget(&ctx, super::page_turn_id());
        } else {
            swipe.release(now);
        }
    }
}
