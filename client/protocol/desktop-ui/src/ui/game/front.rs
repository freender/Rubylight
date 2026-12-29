//! Prototype: a game's page that goes with a sliding Home. First its art over the whole window with the name, a
//! round Play and a line of facts; Down slides up what else today's page has, Up and Back go back to Play.

use nightjar_policy::game_info::cache::Facts;

use super::*;
use crate::ui::home::slides::{self, DIM, HERO, Lead, PLAY_AT, PLAY_OVER, PLAY_SIZE, WORD_GAP};

/// From the word under Play to the facts, beside each of them, and the least of that where many are long.
const FACTS_OVER: f32 = 22.0;
const FACT_PAD: f32 = 22.0;
const FACT_PAD_LEAST: f32 = 8.0;
/// About how high they are.
const FACTS_H: f32 = 44.0;

/// What the first screen leaves for the rest of the page to do.
pub(super) struct Front {
    /// Where the screen under it starts.
    pub second: f32,
    /// Down was pressed on its buttons: the first row takes the focus.
    pub enters: bool,
    /// What had the focus before this frame, and whether something got it back just now.
    before: Option<String>,
    settles: bool,
}

/// What a player asks first of a game, each with its name. What is not known is left out.
pub(super) fn short_facts(
    minutes: Option<u64>,
    last_played: Option<u64>,
    facts: Option<&Facts>,
) -> Vec<(String, &'static str)> {
    use nightjar_policy::game_info::library::hours;
    let day = |at| console::played_day(at, home::unix_now(), platform_day());
    let beat = facts.and_then(|f| {
        [f.hastily, f.normally, f.completely]
            .into_iter()
            .find_map(hours)
    });
    let rated = facts.and_then(|f| f.aggregated_rating);
    let year = facts.and_then(|f| f.release_year);
    [
        (minutes.and_then(stage::format_playtime), tr("Play time")),
        (last_played.and_then(day), tr("Last played")),
        (beat.map(|h| trf("{} h", &[&h])), tr("Time to beat")),
        (rated.map(|score| score.to_string()), tr("Critic rating")),
        (year.map(|year| year.to_string()), tr("Released")),
    ]
    .into_iter()
    .filter_map(|(value, name)| Some((value?, name)))
    .collect()
}

fn platform_day() -> fn(u64) -> i64 {
    crate::platform_hooks::hooks().local_day
}

impl Launcher {
    /// Whether a game's page is the one that goes with a sliding Home.
    pub(in crate::ui) fn game_slides(&self) -> bool {
        self.showcase() && matches!(self.screen, Screen::Game { .. })
    }

    /// Back on that page, from what is down there to Play. False on the first screen.
    pub(in crate::ui) fn game_slides_back(&mut self) -> bool {
        if self.bar_back() {
            return true;
        }
        let down = self.game_slides() && self.game_down;
        if down {
            self.slides_buttons();
        }
        down
    }

    /// The first screen of the page.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn game_front(
        &mut self,
        ui: &mut Ui,
        view: &View<'_>,
        sources: &[Source<'_>],
        hero: &home::Hero,
        lead: &Lead,
        facts: &[(String, &'static str)],
        commands: &mut Vec<Command>,
    ) -> Front {
        let ctx = ui.ctx().clone();
        let window = ctx.content_rect();
        let top = ui.cursor().top();
        let second = top + window.height();
        let along = ((window.top() - top) / window.height()).clamp(0.0, 1.0);

        let gives = self.restore_key.is_some();
        let settles = gives || self.slides_gave;
        self.slides_gave = gives;
        let before = self.focused_key.clone();
        let on_buttons = |key: &Option<String>| key.as_deref().is_some_and(|k| k.starts_with(HERO));
        self.bar_moves(ui);
        let enters = on_buttons(&before) && self.slides_go(ui, Key::ArrowDown);
        if self.game_down && self.on_first_row(ui) && self.slides_go(ui, Key::ArrowUp) {
            self.slides_buttons();
        }

        let game = Id::unique(("stage", hero.host, hero.app));
        slides::art(ui, game, lead.picture.clone(), 0.0, DIM * along);

        let at = pos2(window.center().x, top + window.height() * PLAY_AT);
        let shown = 1.0 - along;
        frame::unshade_hints(&ctx, shown);
        ui.scope(|ui| {
            ui.multiply_opacity(shown);
            let foot = at.y - PLAY_SIZE / 2.0 - PLAY_OVER;
            let title = slides::name_over(ui, &hero.title, lead, foot);
            if along <= 0.0 {
                slides::Place {
                    name: title.bottom() - window.top(),
                    play: at.y - window.top(),
                }
                .keep(&ctx);
            }
            ui.interact(title, Id::unique("game-title"), Sense::hover())
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, &hero.title));
            let word = at.y + PLAY_SIZE / 2.0 + WORD_GAP + t::TYPE_BODY_LINE;
            let end = if self.tv {
                second - safe_area::safe_area(&ctx).bottom
            } else {
                top + frame::page_rect(&ctx).height()
            };
            let more = Rect::from_center_size(
                pos2(at.x, end - slides::MORE / 2.0),
                Vec2::splat(slides::MORE),
            );
            let mark = icons::shapes(Icon::Down, more, *ON_SURFACE_VARIANT);
            ui.painter().extend(mark);
            // A low window has no room for them.
            if self.tv || word + FACTS_OVER + FACTS_H <= more.top() {
                facts_line(ui, facts, pos2(at.x, word + FACTS_OVER));
            }
        });
        self.bar_mark(ui, shown);
        self.way_back(ui, view, top);
        let down = self.game_down;
        let problem = lead.problem;
        let seats = slides::Seats::round(at);
        self.slide_actions(
            ui, view, sources, hero, problem, &seats, shown, down, commands,
        );
        if on_buttons(&self.focused_key) {
            self.game_down = false;
            if self.focused_key != before || settles {
                slides::slide(ui, top);
            }
        }
        Front {
            second,
            enters,
            before,
            settles,
        }
    }

    /// Whether the focus is on the first row of one of the columns, which has nothing over it but Play.
    fn on_first_row(&self, ui: &Ui) -> bool {
        focused_rect(ui).is_some_and(|at| {
            self.game_tops
                .iter()
                .any(|first| (at.min - *first).abs().max_elem() < 24.0)
        })
    }

    /// The rows under the first screen are drawn, with the first of each column at `tops`: where one has the
    /// focus, the page slides up whole, unless that leaves the row out of sight.
    pub(super) fn game_rows_slide(&mut self, ui: &Ui, front: &Front, tops: Vec<Pos2>) {
        self.game_tops = tops;
        let Some(at) = focused_rect(ui).filter(|at| at.top() >= front.second) else {
            return;
        };
        let entered = !std::mem::replace(&mut self.game_down, true);
        let keys = self.tv || self.input_source != crate::input_source::InputSource::None;
        let moved = entered || front.settles || self.focused_key != front.before;
        let room = frame::page_rect(ui.ctx()).height() - frame::focus_foot(ui.ctx());
        if keys && moved && at.bottom() - front.second <= room {
            slides::slide(ui, front.second);
        }
    }
}

/// Where what has the focus stands, if that is on the page.
fn focused_rect(ui: &Ui) -> Option<Rect> {
    let id = ui.memory(|m| m.focused())?;
    let at = ui.ctx().read_response(id)?;
    (at.layer_id == ui.layer_id()).then_some(at.rect)
}

/// The facts side by side, each over its name, with their top middle `at`.
fn facts_line(ui: &Ui, facts: &[(String, &'static str)], at: Pos2) {
    let painter = ui.painter();
    let set: Vec<_> = facts
        .iter()
        .map(|(value, name)| {
            let value = painter.layout_no_wrap(value.clone(), bold(20.0), *ON_SURFACE);
            let font = regular(t::TYPE_SUB_SIZE);
            let name = painter.layout_no_wrap((*name).to_owned(), font, *ON_SURFACE_VARIANT);
            (value, name)
        })
        .collect();
    // Those that have no room are left out, the last first.
    let mut set = set;
    let wide: Vec<f32> = set
        .iter()
        .map(|(value, name)| value.size().x.max(name.size().x))
        .collect();
    let mut fits = 0.0;
    let fitting = wide.iter().take_while(|wide| {
        fits += **wide + 2.0 * FACT_PAD_LEAST;
        fits <= ui.available_width()
    });
    let fitting = fitting.count();
    set.truncate(fitting);
    let wide = &wide[..fitting];
    let words: f32 = wide.iter().sum();
    let sides = 2.0 * set.len().max(1) as f32;
    let room = ui.available_width() - words;
    let pad = (room / sides).clamp(FACT_PAD_LEAST, FACT_PAD);
    let mut x = at.x - (words + sides * pad) / 2.0;
    for (n, ((value, name), wide)) in set.into_iter().zip(wide).enumerate() {
        let (value_size, name_size) = (value.size(), name.size());
        let size = vec2(wide + 2.0 * pad, value_size.y + name_size.y);
        let place = Rect::from_min_size(pos2(x, at.y), size);
        let said = format!("{}: {}", facts[n].1, facts[n].0);
        ui.interact(place, Id::unique(("game-fact", n)), Sense::hover())
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
        if n > 0 {
            let line = Stroke::new(1.0, ON_SURFACE_VARIANT.gamma_multiply(0.3));
            painter.vline(x, place.y_range(), line);
        }
        let middle = place.center().x;
        let under = at.y + value_size.y;
        painter.galley(pos2(middle - value_size.x / 2.0, at.y), value, *ON_SURFACE);
        painter.galley(
            pos2(middle - name_size.x / 2.0, under),
            name,
            *ON_SURFACE_VARIANT,
        );
        x = place.right();
    }
}
