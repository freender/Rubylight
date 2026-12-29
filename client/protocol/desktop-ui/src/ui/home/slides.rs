//! Prototype: a TV's Home as two screens that slide. The first is the art of the game in focus with its name
//! over one row of games; Down slides up all games, and Up slides back.

use super::*;
use crate::ui::stage::{self, Line};
use egui::style::ScrollAnimation;

/// How long one screen takes to slide to the other.
const SLIDE_SECONDS: f32 = 0.45;
/// How much of the canvas lies over the art behind all games.
const DIM: f32 = 0.8;
/// Between the name and the row, and between the row and the button hints.
const NAME_GAP: f32 = 18.0;
const ROW_FOOT: f32 = 12.0;
/// A row's focus keys start with this, all games' with [`GAME`].
const MINE: &str = "mine:";
const GAME: &str = "all:game:";

/// What the first screen shows of its game.
pub(super) struct Lead {
    pub status: Option<Line>,
    pub lines: Vec<Line>,
    pub picture: Picture,
}

fn slide(ui: &Ui, to: f32) {
    let style = ui.style().scroll_animation;
    let animation = if style == ScrollAnimation::none() {
        style
    } else {
        ScrollAnimation::duration(SLIDE_SECONDS)
    };
    // egui stops this much short of what it scrolls to.
    let air = ui.ctx().global_style().spacing.item_spacing.y;
    let at = Rect::from_min_size(pos2(ui.cursor().left(), to + air), Vec2::splat(1.0));
    ui.scroll_to_rect_animation(at, Some(Align::TOP), animation);
}

impl Launcher {
    /// Whether Home slides: on a TV with a game to show and no PC that asks for something first.
    pub(super) fn home_slides(&self, view: &View<'_>, data: &HomeData) -> bool {
        self.tv
            && self.slides
            && data.hero.is_some()
            && !data.library.shown().is_empty()
            && view
                .hosts
                .list
                .iter()
                .all(|h| h.waiting_to_pair().is_empty())
    }

    pub(super) fn slides(
        &mut self,
        ui: &mut Ui,
        view: &View<'_>,
        sources: &[Source<'_>],
        data: &HomeData,
        commands: &mut Vec<Command>,
    ) {
        let ctx = ui.ctx().clone();
        let window = ctx.content_rect();
        let top = ui.cursor().top();
        let second = top + window.height();
        // 0 on the first screen, 1 on all games.
        let along = ((window.top() - top) / window.height()).clamp(0.0, 1.0);

        let hero = data.hero.as_ref().expect("home_slides saw one");
        let lead = self.lead(ui, view, sources, data, commands);

        let entries = data.library.shown();
        let mine = my_games(data);
        let caption = Caption::for_row(mine.iter().map(|item| item.badge));
        let width = CoverGrid::on(ui, self.grid_cover(&ctx)).width;
        let size = vec2(width, cover_height(width) + caption.height());
        let row_top = top + frame::page_rect(&ctx).height() - ROW_FOOT - size.y;

        // The art stays where it is while the page slides over it.
        if let Some(lead) = &lead {
            let id = Id::unique("home-slides");
            let game = Id::unique(("stage", hero.host, hero.app));
            stage::backdrop_whole(ui, id, game, lead.picture.clone(), window);
        }
        let veil = frame::canvas(&ctx).gamma_multiply(DIM * along);
        ui.painter().rect_filled(window, 0.0, veil);

        // The focus was on the other Home, which shows until the first game is known.
        if self
            .focused_key
            .as_deref()
            .is_some_and(|key| key.starts_with("hero-"))
        {
            self.focused_key = None;
            self.focus_screen = true;
        }
        let before = self.focused_key.clone();
        let on = |key: &Option<String>, part: &str| {
            key.as_deref().is_some_and(|key| key.starts_with(part))
        };
        // Up from the first line goes back to the game it was left from, not to the nearest one.
        let first_line = self.slides_first_line && on(&before, GAME);
        if first_line && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::ArrowUp)) {
            ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            self.restore_key = self
                .slides_left
                .clone()
                .filter(|key| mine.iter().any(|item| item.key == *key))
                .or_else(|| mine.first().map(|item| item.key.clone()));
        }

        ui.scope(|ui| {
            ui.multiply_opacity(1.0 - along);
            if let Some(lead) = &lead {
                name_over(ui, &hero.title, lead, row_top - NAME_GAP);
            }
            ui.add_space(row_top - top);
            let mut pinned = vec![0];
            for key in [&self.restore_key, &self.focused_key, &self.slides_left] {
                let at = key
                    .as_ref()
                    .and_then(|key| mine.iter().position(|i| i.key == *key));
                push_pinned_row(&mut pinned, at);
            }
            let id = Id::unique("home-slides-row");
            shelves::row_of_covers(ui, id, mine.len(), size, &pinned, |ui, n| {
                self.game_cover(ui, view, &mine[n], caption, width, n == 0, commands);
            });
        });
        if on(&self.focused_key, MINE) {
            self.slides_left = self.focused_key.clone();
            if self.focused_key != before {
                slide(ui, top);
            }
        }

        // All games leave the art as it is.
        let follow = self.follow.clone();
        ui.add_space(second - ui.cursor().top());
        self.all_games_slide(ui, view, entries, second, commands);
        if on(&self.focused_key, GAME) {
            self.follow = follow;
        }
    }

    fn all_games_slide(
        &mut self,
        ui: &mut Ui,
        view: &View<'_>,
        entries: &[console::Entry],
        second: f32,
        commands: &mut Vec<Command>,
    ) {
        let ctx = ui.ctx().clone();
        ui.add_space(frame::room_top(&ctx));
        let (head, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), shelves::HEAD_H), Sense::hover());
        let name = ui.painter().text(
            head.left_center(),
            egui::Align2::LEFT_CENTER,
            tr("All games"),
            bold(t::TYPE_LARGE_TITLE_SIZE),
            *ON_SURFACE,
        );
        ui.painter().text(
            pos2(name.right() + 10.0, head.center().y + 2.0),
            egui::Align2::LEFT_CENTER,
            entries.len(),
            regular(t::TYPE_SECTION_SIZE),
            *ON_SURFACE_VARIANT,
        );

        let grid = CoverGrid::on(ui, self.grid_cover(&ctx));
        let count = entries.len();
        let caption =
            |line: usize| Caption::for_row(entries[grid.row(line, count)].iter().map(badge_of));
        // The first line is always there for Down to go to.
        let mut pinned = vec![0];
        let mut left = false;
        for key in [&self.restore_key, &self.focused_key].into_iter().flatten() {
            if let Some(key) = key.strip_prefix(GAME) {
                let at = entries.iter().position(|entry| entry.key == key);
                push_pinned_row(&mut pinned, at.map(|at| at / grid.columns));
            }
        }
        ui.spacing_mut().item_spacing.y = grid.row_gap;
        let height = |line: usize| cover_height(grid.width) + caption(line).height();
        draw_culled_rows(ui, grid.rows(count), height, &pinned, |ui, line| {
            let was = self.focused_key.clone();
            let mut here = false;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = grid.gap;
                for entry in &entries[grid.row(line, count)] {
                    let item = CoverItem::of(entry, format!("{GAME}{}", entry.key));
                    here |= self.focused_key.as_ref() == Some(&item.key);
                    self.game_cover(ui, view, &item, caption(line), grid.width, false, commands);
                    here |= self.focused_key.as_ref() == Some(&item.key);
                }
            });
            if line == 0 {
                left = here;
                if self.focused_key != was {
                    slide(ui, second);
                }
            } else {
                self.centre_line(ui, was.as_deref(), None);
            }
        });
        self.slides_first_line = left;
        frame::ends_in_names(&ctx, true);
    }
}

/// The row of the first screen: what runs or was played last, then favourites, then what else was played.
/// Each game once.
fn my_games(data: &HomeData) -> Vec<CoverItem<'_>> {
    let HomeData {
        library, slices, ..
    } = data;
    let playing = slices.playing.iter().map(|p| {
        let badge = match p.playing {
            console::Playing::Running => Badge::Running,
            console::Playing::Suspended => Badge::Suspended,
        };
        (p.host, p.app_id, &p.title, Some(badge), None)
    });
    let recent = slices
        .recent
        .iter()
        .map(|r| (r.host, r.app_id, &r.title, None, None));
    let mut played: Vec<_> = playing.chain(recent).collect();
    let others = played.split_off(played.len().min(1));
    let starred = slices
        .starred
        .iter()
        .map(|s| (s.host, s.app_id, &s.title, None, Some(&s.favourite)));
    let mut items: Vec<CoverItem<'_>> = Vec::new();
    for (host, app, title, badge, star) in played.into_iter().chain(starred).chain(others) {
        let entry = library.shown_entry_for(host, app);
        let game = entry.map_or_else(|| format!("{host}:{app}"), |e| e.key.clone());
        if items.iter().any(|item| item.game == game) {
            continue;
        }
        items.push(CoverItem {
            host,
            app,
            title,
            entry,
            this_copy: true,
            badge: badge.unwrap_or_else(|| entry.map_or(Badge::None, badge_of)),
            key: format!("{MINE}{game}"),
            game,
            star,
        });
    }
    // Nothing played and no favourites yet: the library's own start.
    if items.is_empty() {
        let first = library.shown().iter().take(RECENTS);
        items.extend(first.map(|e| CoverItem::of(e, format!("{MINE}{}", e.key))));
    }
    items
}

/// The words of the game in focus, in the middle of the page and ending at `foot`.
fn name_over(ui: &Ui, title: &str, lead: &Lead, foot: f32) {
    const GAP: f32 = 6.0;
    let page = ui.available_rect_before_wrap();
    let width = page.width() * 0.6;
    let title = stage::title(ui, title, width);
    let line = |line| (line, stage::line_galley(ui, line, width));
    let left = |wide: f32| page.center().x - wide / 2.0;
    let status: Vec<_> = lead.status.iter().map(line).collect();
    let lines: Vec<_> = lead.lines.iter().map(line).collect();
    let words = status.iter().chain(&lines);
    let height = title.size().y + words.map(|(_, g)| g.size().y + GAP).sum::<f32>();
    let mut y = foot - height;
    for (line, galley) in status {
        let h = galley.size().y;
        let x = left(stage::line_width(line, &galley));
        stage::paint_line(ui.painter(), pos2(x, y), line, galley);
        y += h + GAP;
    }
    let h = title.size().y;
    // Rows of a long name line up at their start: the widest one stands in the middle.
    ui.painter()
        .galley(pos2(left(title.size().x), y), title, *ON_SURFACE);
    y += h;
    for (line, galley) in lines {
        y += GAP;
        let h = galley.size().y;
        let x = left(stage::line_width(line, &galley));
        stage::paint_line(ui.painter(), pos2(x, y), line, galley);
        y += h;
    }
}
