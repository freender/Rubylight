//! Showcase, a Home of three screens that slide. The first is the art of the game to go on with, its
//! name and Play; Down slides up a row of the player's games, whose art and name follow the focus; Down again
//! slides up all games. Up and Back go the same way back.

use super::*;
use crate::config::Favourite;
use crate::ui::stage::{self, Line};
use egui::style::ScrollAnimation;
use rubylight_native_api::library::Game;
use std::borrow::Cow;

/// How long one screen takes to slide to the other.
const SLIDE_SECONDS: f32 = 0.45;
/// How much of the canvas lies over the art behind all games.
pub(in crate::ui) const DIM: f32 = 0.8;
/// Where the row's heading stands on the first screen, as a share of its height: the row starts under it.
const PEEK: f32 = 0.775;
/// Between the name and the row's heading, and between the row and the button hints.
const NAME_GAP: f32 = 4.0;
const ROW_FOOT: f32 = 12.0;
/// A wide card has no words under it to keep its focus ring off the hints.
const WIDE_FOOT: f32 = 22.0;
/// A row's focus keys start with this, all games' with [`GAME`].
pub(super) const MINE: &str = "mine:";
const GAME: &str = "all:game:";
pub(in crate::ui) const HERO: &str = "hero-";
const PLAY: &str = "hero-play";
const OPTIONS: &str = "hero-options";
const MONITOR: &str = "hero-monitor";
pub(in crate::ui) const QUIT: &str = "hero-quit";
/// Play, the buttons beside it, the air between them, and from Play's foot to the word under it.
pub(in crate::ui) const PLAY_SIZE: f32 = 88.0;
const SIDE_SIZE: f32 = 48.0;
const SIDE_GAP: f32 = 28.0;
pub(in crate::ui) const PLAY_OVER: f32 = 16.0;
pub(in crate::ui) const WORD_GAP: f32 = 10.0;
/// Where Play's middle stands on a game's page, as a share of the window's height.
pub(in crate::ui) const PLAY_AT: f32 = 0.648;
/// The room from the name to the row's heading that Play and its word take on the first screen.
const PLAY_ROOM: f32 = PLAY_OVER + PLAY_SIZE + WORD_GAP + 34.0;
/// The most what a PC has to say takes of the first screen's width.
const NOTE_W: f32 = 560.0;
/// How many wide cards stand side by side at most, about how wide one is where fewer do, and the most of a low
/// window's height it takes. A phone shows the next one cut, for a finger to go on to.
const WIDE_CARDS: f32 = 4.0;
const WIDE_CARD: f32 = 270.0;
const WIDE_SHARE: f32 = 0.3;
const WIDE_CARDS_PHONE: f32 = 1.45;

/// The marks that there is more over or under a screen.
pub(in crate::ui) const MORE: f32 = 16.0;

fn on_bar(key: &str) -> bool {
    key.starts_with("top-")
}

/// What the first screen shows of its game.
pub(in crate::ui) struct Lead {
    pub status: Option<Line>,
    pub lines: Vec<Line>,
    pub picture: Picture,
    /// Its PC could not be read: Try again helps.
    pub problem: bool,
}

/// The width of a wide card in a row with `room` from side to side.
pub(super) fn wide_width(ctx: &egui::Context, room: f32) -> f32 {
    let form = frame::Form::of(ctx);
    let cards = match form {
        frame::Form::Tv => WIDE_CARDS,
        frame::Form::Phone => return (room / WIDE_CARDS_PHONE).floor(),
        _ => (room / WIDE_CARD).round().clamp(2.0, WIDE_CARDS),
    };
    let width = (room - POSTER_GAP * (cards - 1.0)) / cards;
    if form == frame::Form::Tv {
        return width.floor();
    }
    let most = ctx.content_rect().height() * WIDE_SHARE * 16.0 / 9.0;
    width.min(most).floor()
}

pub(in crate::ui) fn slide(ui: &Ui, to: f32) {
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

/// The art of `game` over the whole window, `ground` and `veil` dark. Home and a game's page have one between
/// them: it stands while the words over it come in, and turns as dark as the new page wants it on the way.
pub(in crate::ui) fn art(ui: &mut Ui, game: Id, picture: Picture, ground: f32, veil: f32) {
    let ctx = ui.ctx().clone();
    let id = Id::unique("home-slides");
    let seconds = if transition::is_arriving(&ctx) {
        spring::GLIDE_SECONDS
    } else {
        0.0
    };
    let ground = ctx.animate_value_with_time(id.with("ground"), ground, seconds);
    let veil = ctx.animate_value_with_time(id.with("veil"), veil, seconds);
    let from = transition::Mark::here(ui);
    transition::standing(ui, |ui| {
        let window = ctx.content_rect();
        stage::backdrop_whole(ui, id, game, picture, window, ground);
        let ink = frame::canvas(&ctx).gamma_multiply(veil);
        ui.painter().rect_filled(window, 0.0, ink);
    });
    transition::stands(&ctx, from.to_here(ui));
}

/// [`art`] for a page with its game on top: over what `ui` shows, `whole` high where it is not `shut`.
pub(super) fn art_on_top(ui: &mut Ui, game: Id, picture: Picture, whole: f32, shut: f32) {
    let ctx = ui.ctx().clone();
    let from = transition::Mark::here(ui);
    transition::standing(ui, |ui| {
        let place = ui.clip_rect();
        let ink = frame::canvas(&ctx);
        ui.painter().rect_filled(place, 0.0, ink);
        let art = place.with_max_y(place.top() + whole);
        stage::backdrop_top(ui, Id::unique("home-slides"), game, picture, art);
        ui.painter()
            .rect_filled(place, 0.0, ink.gamma_multiply(DIM * shut));
    });
    transition::stands(&ctx, from.to_here(ui));
}

/// Where a game's buttons stand, and how far those beside Play and the word under it are there.
pub(in crate::ui) struct Seats {
    pub play: Rect,
    pub star: Rect,
    pub options: Rect,
    pub sides: f32,
    pub word: f32,
}

impl Seats {
    /// Side by side with Play's middle `at`.
    pub(in crate::ui) fn round(at: Pos2) -> Self {
        let off = PLAY_SIZE / 2.0 + SIDE_GAP + SIDE_SIZE / 2.0;
        let side = |x| Rect::from_center_size(at + vec2(x, 0.0), Vec2::splat(SIDE_SIZE));
        Self {
            play: Rect::from_center_size(at, Vec2::splat(PLAY_SIZE)),
            star: side(-off),
            options: side(off),
            sides: 1.0,
            word: 1.0,
        }
    }

    pub(super) fn play(self, size: f32) -> Self {
        let play = Rect::from_center_size(self.play.center(), Vec2::splat(size));
        Self { play, ..self }
    }

    /// The `n`th place from Play: at its start side below 0, else at its end side.
    fn side(&self, n: f32) -> Rect {
        let first = if n < 0.0 { self.star } else { self.options };
        let more = n.signum() * (n.abs() - 1.0) * (SIDE_SIZE + SIDE_GAP / 2.0);
        first.translate(vec2(more, 0.0))
    }
}

/// Where the name ends and the middle of Play is, from the window's top. A start leaves both where they were.
#[derive(Clone, Copy)]
pub(in crate::ui) struct Place {
    pub name: f32,
    pub play: f32,
}

impl Place {
    fn id() -> Id {
        Id::unique("home-slides-place")
    }

    pub(in crate::ui) fn keep(self, ctx: &egui::Context) {
        ctx.data_mut(|d| d.insert_temp(Self::id(), self));
    }

    /// The last one kept, else that of a game's page.
    pub(in crate::ui) fn last(ctx: &egui::Context) -> Self {
        ctx.data(|d| d.get_temp(Self::id())).unwrap_or_else(|| {
            let play = ctx.content_rect().height() * PLAY_AT;
            Self {
                name: play - PLAY_SIZE / 2.0 - PLAY_OVER,
                play,
            }
        })
    }
}

impl Launcher {
    /// Whether this device has the Showcase layout: all but an LG TV.
    pub(in crate::ui) fn offers_showcase(&self) -> bool {
        self.apple_tv || !self.tv
    }

    /// Home's layout on this device.
    pub(in crate::ui) fn home_layout(&self) -> HomeLayout {
        match self.settings.home_layout {
            HomeLayout::Showcase if !self.offers_showcase() => HomeLayout::Rows,
            layout => layout,
        }
    }

    /// Whether Home, a game's page and a start are Showcase's.
    pub(in crate::ui) fn showcase(&self) -> bool {
        self.home_layout() == HomeLayout::Showcase
    }

    /// Whether Steam's favourites count here, beside the ones starred on this device.
    fn takes_steam_stars(&self) -> bool {
        self.showcase() && self.settings.steam_favourites
    }

    /// The favourites to show, never to save.
    pub(in crate::ui) fn stars(&self, sources: &[Source<'_>]) -> Cow<'_, [Favourite]> {
        if self.takes_steam_stars() {
            console::with_steam(sources, &self.favourites, &self.steam_stars_off)
        } else {
            Cow::Borrowed(&self.favourites)
        }
    }

    pub(in crate::ui) fn is_starred(&self, source: &Source<'_>, game: &Game) -> bool {
        console::is_starred(source, game, &self.favourites)
            || self.takes_steam_stars()
                && console::in_steam(source, game)
                && !console::is_starred(source, game, &self.steam_stars_off)
    }

    /// Stars a game or takes its star, as [`Command::ToggleFavourite`] asks.
    pub fn toggle_star(&mut self, star: Favourite, hosts: &[Host]) {
        let in_steam = self.takes_steam_stars()
            && hosts
                .iter()
                .filter(|host| host.record.unique_id == star.host)
                .any(|host| {
                    let source = Source::of(host);
                    let mut games = source.library.iter().flat_map(|library| &library.games);
                    games.any(|game| {
                        console::in_steam(&source, game)
                            && console::favourite_of(&source, game)
                                .is_some_and(|of| of.same_game(&star))
                    })
                });
        nightjar_policy::console::steam_stars::toggle(
            &mut self.favourites,
            &mut self.steam_stars_off,
            star,
            in_steam,
        );
    }

    /// Your games for the Top Shelf, the PC and the app of each, or none where it has the last played ones.
    /// Those that the library does not show are left out: hidden, or of a PC without its list.
    pub fn shelf_row(&self, hosts: &[Host]) -> Option<Vec<(u64, u32)>> {
        if !self.apple_tv || !self.showcase() || !self.settings.top_shelf_your_games {
            return None;
        }
        let sources: Vec<_> = hosts.iter().map(Source::of).collect();
        let data = HomeData::gather(self, &sources);
        let mine = my_games(&data, &starred_games(&data));
        let known = mine.iter().filter(|item| item.entry.is_some());
        Some(known.map(|item| (item.host, item.app)).collect())
    }

    /// Whether Home is on the screen as Showcase, with its View in the bar.
    pub(in crate::ui) fn showcase_shows(&self) -> bool {
        self.showcase()
            && self.screen == Screen::Home
            && self.work_host.is_none()
            && self.slides_row > 0.0
    }

    /// Whether the bar is out of the window until the focus goes up to it: on a TV's Showcase Home and
    /// game pages. A pointer has no way to bring it.
    pub(in crate::ui) fn bar_waits(&self) -> bool {
        self.tv && (self.showcase_shows() || self.game_slides())
    }

    /// The focus on the bar brings it, and a menu opened there keeps it.
    pub(in crate::ui) fn keep_bar_up(&mut self) {
        let goes = self.restore_key.as_deref().is_some_and(on_bar);
        let menu = self.bar_up && !matches!(self.dialog, Dialog::None);
        self.bar_up = goes || menu || self.on_bar();
    }

    fn on_bar(&self) -> bool {
        self.focused_key.as_deref().is_some_and(on_bar)
    }

    /// How much of the bar is in the window, 0 to 1.
    pub(in crate::ui) fn bar_shown(&self, ctx: &egui::Context) -> f32 {
        let up = self.bar_up || !self.bar_waits();
        spring::glide(ctx, Id::unique("bar-shown"), f32::from(u8::from(up)))
    }

    /// How much of the bar's logo shows: whole on the first screen, elsewhere as much as of the bar.
    pub(in crate::ui) fn logo_shown(&self, ctx: &egui::Context) -> f32 {
        let slide = if self.screen == Screen::Home {
            self.slides_row
        } else {
            ctx.content_rect().height()
        };
        let first = 1.0 - (self.page_scrolled / slide.max(1.0)).clamp(0.0, 1.0);
        self.bar_shown(ctx).max(first)
    }

    /// The way between the bar and the buttons under it. Up goes to the current destination, for the bar is
    /// not there yet to choose from; Down goes to Play, for what lies straight below may be a game.
    pub(in crate::ui) fn bar_moves(&mut self, ui: &Ui) {
        let on_buttons = self
            .focused_key
            .as_deref()
            .is_some_and(|key| key.starts_with(HERO));
        if self.on_bar() && self.slides_go(ui, Key::ArrowDown) {
            self.slides_buttons();
        } else if on_buttons && self.slides_go(ui, Key::ArrowUp) {
            self.restore_key = Some(chrome::Place::Games.focus_key());
        }
    }

    /// Back on the bar of such a page. False where the focus is not there.
    pub(in crate::ui) fn bar_back(&mut self) -> bool {
        let there = self.bar_waits() && self.on_bar();
        if there {
            self.slides_buttons();
        }
        there
    }

    /// The mark at the window's top for the bar over it, as far there as `shown` says.
    pub(in crate::ui) fn bar_mark(&self, ui: &Ui, shown: f32) {
        let ctx = ui.ctx();
        let window = ctx.content_rect();
        let at = pos2(
            window.center().x,
            window.top() + frame::bar_band(ctx).min + MORE / 2.0,
        );
        let rect = Rect::from_center_size(at, Vec2::splat(MORE));
        let ink = ON_SURFACE_VARIANT.gamma_multiply(shown * (1.0 - self.bar_shown(ctx)));
        ui.painter().extend(icons::shapes(Icon::Up, rect, ink));
    }

    /// Whether Home slides: in Showcase, with a game to show.
    pub(super) fn home_slides(&self, data: &HomeData) -> bool {
        self.showcase() && data.hero.is_some() && !data.library.shown().is_empty()
    }

    /// The View menu gives the focus back to its button, which is another one after a change to or from
    /// Showcase.
    pub(super) fn keep_view_focus(&mut self, showcase: bool) {
        let (gone, here) = if showcase {
            ("home-view", chrome::TOP_VIEW)
        } else {
            (chrome::TOP_VIEW, "home-view")
        };
        if self.restore_key.as_deref() == Some(gone) {
            self.restore_key = Some(here.into());
        }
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
        if self.pins_game(&ctx) {
            return self.pinned_home(ui, view, sources, data, commands);
        }
        self.on_top = None;
        let window = ctx.content_rect();
        let top = ui.cursor().top();

        let hero = data.hero.as_ref().expect("home_slides saw one");
        let lead = self.lead(ui, view, sources, data, commands);

        let entries = data.library.shown();
        let sorted = cached_home_rows(
            &ctx,
            &data.library,
            sources,
            &self.settings,
            HomeGroup::None,
            &self.recents,
        );
        let sorted = sorted.rows.iter().flat_map(|row| &row.game_indices);
        let sorted: Vec<&console::Entry> = sorted.map(|&n| &entries[n]).collect();
        let stars = starred_games(data);
        let mine = my_games(data, &stars);
        self.keep_row_focus(ui, &mine);
        let caption = Caption::for_row(mine.iter().map(|item| item.badge));
        let wide = self.settings.home_wide_cards;
        let cover = CoverGrid::on(ui, self.grid_cover(&ctx)).width;
        let cover = vec2(cover, cover_height(cover) + caption.height());
        let size = if wide {
            let width = wide_width(&ctx, ui.available_width());
            vec2(width, wide_height(width))
        } else {
            cover
        };
        // Where the heading of the row stands in the window: on its own screen, and on the first one.
        let foot = if wide { WIDE_FOOT } else { ROW_FOOT };
        let page = frame::page_rect(&ctx).height() - shelves::HEAD_H;
        let rests = page - foot - size.y;
        let peeks = (window.height() * PEEK).max(rests + 1.0);
        // The name stays in the window until all games push it out.
        // It is where covers have room for it, so the choice of cards does not move it.
        let over_covers = page - ROW_FOOT - cover.y;
        let name_foot = (rests.min(over_covers) - NAME_GAP).min(peeks - PLAY_ROOM);
        // What a PC has to say stands under Play, where the row peeks in: that is a screen further down then.
        let notes = self.slides_notes(ui, view, window.top() - top);
        let notes_foot = if frame::runs_under_hints(&ctx) {
            window.height() - safe_area::safe_area(&ctx).bottom
        } else {
            frame::page_rect(&ctx).height()
        };
        // They end in air for a shelf under them.
        let notes_top = notes_foot + space::S - notes.y;
        let noted = notes.y > 0.0;
        let peeks = if noted { window.height() } else { peeks };
        let raised = if noted {
            (name_foot - (notes_top - PLAY_ROOM)).max(0.0)
        } else {
            0.0
        };
        self.slides_row = peeks - rests;
        let row = top + self.slides_row;
        let second = row + window.height();
        let scrolled = window.top() - top;
        // From the first screen to the row, and from the row to all games.
        let to_row = (scrolled / self.slides_row).clamp(0.0, 1.0);
        let past_row = (scrolled - self.slides_row).max(0.0);
        let along = (past_row / window.height()).min(1.0);

        // The art stays where it is while the page slides over it.
        let picture = lead.as_ref().map(|lead| lead.picture.clone());
        let game = Id::unique(("stage", hero.host, hero.app));
        art(
            ui,
            game,
            picture.unwrap_or(Picture::Plain),
            to_row,
            DIM * along,
        );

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

        // Down from the first screen goes to the game it shows.
        let shown = game_key(data, hero.host, hero.app);
        let below = mine.iter().find(|item| item.game == shown);
        let below = below.or(mine.first()).map(|item| item.key.clone());
        let on_note = self.on_note();
        let note = self.note_key(view).filter(|_| noted);
        self.bar_moves(ui);
        if on(&before, HERO) && self.slides_go(ui, Key::ArrowDown) {
            self.restore_key = note.map(str::to_owned).or(below);
        } else if on_note && self.leaves_card && self.slides_go(ui, Key::ArrowDown) {
            self.restore_key = below;
        } else if on_note && self.slides_go(ui, Key::ArrowUp) {
            self.slides_buttons();
        } else if on(&before, MINE) && self.slides_go(ui, Key::ArrowUp) {
            // Play is for the game the row was left from.
            self.follow.turn();
            self.slides_buttons();
        }

        let foot = window.top() + name_foot - raised * (1.0 - to_row) - past_row;
        ui.scope(|ui| {
            ui.multiply_opacity(1.0 - along);
            if let Some(lead) = &lead {
                let name = name_over(ui, &hero.title, lead, foot);
                if to_row <= 0.0 {
                    Place {
                        name: name.bottom() - window.top(),
                        play: foot + PLAY_OVER + PLAY_SIZE / 2.0 - window.top(),
                    }
                    .keep(&ctx);
                }
            }
        });
        self.bar_mark(ui, 1.0 - to_row);
        let buttons = lead.is_some() && {
            let problem = lead.as_ref().is_some_and(|lead| lead.problem);
            let at = pos2(window.center().x, foot + PLAY_OVER + PLAY_SIZE / 2.0);
            let down = self.slides_down();
            let shown = 1.0 - to_row;
            let seats = Seats::round(at);
            self.slide_actions(
                ui, view, sources, hero, problem, &seats, shown, down, commands,
            )
        };
        if on(&self.focused_key, HERO) && self.focused_key != before {
            slide(ui, top);
        }

        ui.add_space(top + peeks - ui.cursor().top());
        ui.scope(|ui| {
            ui.multiply_opacity(1.0 - along);
            heading(ui, tr("Your games"), None);
            let mut pinned = vec![0];
            for key in [&self.restore_key, &self.focused_key, &self.slides_left] {
                let at = key
                    .as_ref()
                    .and_then(|key| mine.iter().position(|i| i.key == *key));
                push_pinned_row(&mut pinned, at);
            }
            let id = Id::unique("home-slides-row");
            shelves::row_of_covers(ui, id, mine.len(), size, &pinned, |ui, n| {
                let first = n == 0 && !buttons;
                if wide {
                    self.game_card(ui, view, &mine[n], size.x, first, commands);
                } else {
                    self.game_cover(ui, view, &mine[n], caption, size.x, first, commands);
                }
            });
        });
        if on(&self.focused_key, MINE) {
            self.slides_left = self.focused_key.clone();
            if self.focused_key != before || self.slides_settles {
                slide(ui, row);
            }
        }

        // All games leave the art as it is.
        let follow = self.follow.clone();
        ui.add_space(second - ui.cursor().top());
        self.all_games_slide(ui, view, &sorted, &stars, second, commands);
        if on(&self.focused_key, GAME) {
            self.follow = follow;
        }

        if to_row < 1.0 {
            if noted {
                frame::unshade_hints(&ctx, 1.0 - to_row);
            }
            self.draw_notes(ui, view, top + notes_top, 1.0 - to_row, commands);
        }
        if self.on_note() && (self.focused_key != before || self.slides_settles) {
            slide(ui, top);
        }
    }

    /// The room for what a PC or another device has to say. It changes only while the first screen shows, or
    /// the row would move under the player, and stays while a menu hides the tip.
    fn slides_notes(&mut self, ui: &Ui, view: &View<'_>, scrolled: f32) -> Vec2 {
        let failed = |host: &Host| host.native.error.is_some();
        let some = self.note_key(view).is_some() || view.hosts.list.iter().any(failed);
        if scrolled <= 0.5 && matches!(self.dialog, Dialog::None) {
            if !some {
                self.slides_notes = Vec2::ZERO;
            } else if self.slides_notes == Vec2::ZERO {
                // Drawn once unseen for its size.
                self.slides_notes = vec2(1.0, 1.0);
                ui.ctx().request_repaint();
            }
        }
        self.slides_notes
    }

    /// Draws them in the middle of the page with their top at `y`, as far there as `shown` says.
    fn draw_notes(
        &mut self,
        ui: &mut Ui,
        view: &View<'_>,
        y: f32,
        shown: f32,
        commands: &mut Vec<Command>,
    ) {
        let size = self.slides_notes;
        if size == Vec2::ZERO {
            return;
        }
        let page = ui.available_rect_before_wrap();
        let left = page.center().x - size.x / 2.0;
        let room = Rect::from_min_size(pos2(left, y), vec2(NOTE_W.min(page.width()), size.y));
        let mut inside = ui.new_child(
            UiBuilder::new()
                .id_salt("home-notes")
                .max_rect(room)
                .layout(Layout::top_down(Align::Min)),
        );
        inside.spacing_mut().item_spacing.y = 0.0;
        let measured = size.y > 1.0;
        inside.multiply_opacity(if measured { shown } else { 0.0 });
        self.home_notes(&mut inside, view, commands);
        let drawn = inside.min_rect().size();
        if drawn.y > 1.0 && (drawn - size).abs().max_elem() > 0.5 {
            self.slides_notes = drawn;
            ui.ctx().request_repaint();
        }
    }

    pub(super) fn all_games_slide(
        &mut self,
        ui: &mut Ui,
        view: &View<'_>,
        entries: &[&console::Entry],
        stars: &Stars<'_>,
        second: f32,
        commands: &mut Vec<Command>,
    ) {
        let ctx = ui.ctx().clone();
        if !self.pins_game(&ctx) {
            ui.add_space(frame::room_top(&ctx));
        }
        heading(ui, tr("All games"), Some(entries.len()));

        let grid = CoverGrid::on(ui, self.grid_cover(&ctx));
        let count = entries.len();
        let caption = |line: usize| {
            Caption::for_row(entries[grid.row(line, count)].iter().map(|e| badge_of(e)))
        };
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
                    let mut item = CoverItem::of(entry, format!("{GAME}{}", entry.key));
                    item.star = star_of(stars, &entry.key);
                    item.starred = item.star.is_some();
                    here |= self.focused_key.as_ref() == Some(&item.key);
                    self.game_cover(ui, view, &item, caption(line), grid.width, false, commands);
                    here |= self.focused_key.as_ref() == Some(&item.key);
                }
            });
            if line == 0 {
                left = here;
                if self.focused_key != was || here && self.slides_settles {
                    slide(ui, second);
                }
            } else {
                let was = was.filter(|_| !(here && self.slides_settles));
                self.centre_line(ui, was.as_deref(), None);
            }
        });
        // A few games leave room for the page to slide up whole.
        let end = second + frame::page_rect(&ctx).height();
        ui.add_space((end - ui.cursor().top()).max(0.0));
        self.slides_first_line = left;
        frame::ends_in_names(&ctx, true);
    }
}

impl Launcher {
    /// A game of the row as a wide card: its wide art, else its cover, else its title's tile.
    pub(super) fn game_card(
        &mut self,
        ui: &mut Ui,
        view: &View<'_>,
        item: &CoverItem<'_>,
        width: f32,
        first: bool,
        commands: &mut Vec<Command>,
    ) {
        let app = item.app as i32;
        let pc = view.hosts.get(item.host);
        let asked = pc.and_then(|pc| pc.card_request(app, view.hosts.art_offered()));
        let wide = pc.and_then(|pc| pc.card_art.art.get(&app));
        let wide = wide.filter(|art| !matches!(art, Art::Missing));
        // The cover stands in only for a game known to have no wide art, or it would flash first.
        let stand_in = wide.is_none() && asked.is_none();
        let cover = item.cover(view.hosts).filter(|_| stand_in);
        let art = match cover {
            Some(c) => shown_cover_art(view, c.host, c.app, true),
            None if asked.is_some() => Some(&Art::Loading),
            None => wide,
        };
        let (host, of) = cover.map_or((item.host, item.app), |c| (c.host, c.app));
        let id = Id::unique(("card-in", host, of, stand_in));
        let response = wide_card(
            ui,
            &item.key,
            id,
            item.title,
            art,
            item.badge,
            item.starred,
            width,
        );
        if ui.is_rect_visible(response.rect) {
            if let Some(version) = asked {
                commands.push(Command::RequestCardArt {
                    host: item.host,
                    app,
                    version,
                });
            } else if stand_in {
                let own = cover.is_some_and(|c| c.own);
                request_listed_cover(ui, view, host, of, own, commands);
            }
        }
        self.card_answers(ui, item, &response, response.rect, first, commands);
    }

    /// A game that got or lost its star has moved in the row or left it: the focus stays on it, or goes to the
    /// one after it, else the one before.
    pub(super) fn keep_row_focus(&mut self, ui: &Ui, mine: &[CoverItem<'_>]) {
        let order: Vec<String> = mine.iter().map(|item| item.key.clone()).collect();
        let stays = |key: &String| {
            if !key.starts_with(MINE) || order.contains(key) {
                return key.clone();
            }
            let was = &self.slides_order;
            let at = was.iter().position(|k| k == key).unwrap_or(0);
            let (before, after) = was.split_at(at);
            let mut near = after.iter().chain(before.iter().rev());
            let near = near.find(|k| order.contains(k)).or(order.first());
            near.unwrap_or(key).clone()
        };
        let mut restore = self.restore_key.as_ref().map(&stays);
        if restore.is_none() && order != self.slides_order && ui.memory(|m| m.focused().is_some()) {
            let on_row = self.focused_key.as_ref().filter(|k| k.starts_with(MINE));
            restore = on_row.map(&stays);
        }
        let left = self.slides_left.as_ref().map(&stays);
        // A card that gets the focus back scrolls the page to itself, also a frame later: the page slides to its
        // place again in both.
        let gives = restore.is_some();
        self.slides_settles = gives || self.slides_gave;
        self.slides_gave = gives;
        self.restore_key = restore;
        self.slides_left = left;
        self.slides_order = order;
    }

    /// To the first screen, with the game to go on with.
    fn slides_home(&mut self) {
        self.follow = Follow::default();
        self.slides_buttons();
    }

    /// Takes a press of `key` for a move from one screen to another. An open menu keeps it.
    pub(in crate::ui) fn slides_go(&self, ui: &Ui, key: Key) -> bool {
        let taken = matches!(self.dialog, Dialog::None)
            && !egui::Popup::is_any_open(ui.ctx())
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key));
        if taken {
            ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        }
        taken
    }

    /// To Play, or to the button beside it while Play is off.
    pub(in crate::ui) fn slides_buttons(&mut self) {
        self.restore_key = Some(if self.slides_play { PLAY } else { OPTIONS }.into());
    }

    /// Back on a Home that slides: from all games to the row, from there to the first screen. False where
    /// nothing is left to go back to.
    pub(in crate::ui) fn slides_back(&mut self) -> bool {
        if self.bar_back() {
            return true;
        }
        let on = |part: &str| {
            let key = self.focused_key.as_deref();
            key.is_some_and(|key| key.starts_with(part))
        };
        if on(GAME) && self.slides_left.is_some() {
            self.restore_key = self.slides_left.clone();
        } else if on(GAME) || on(MINE) {
            self.slides_home();
        } else {
            return false;
        }
        true
    }

    /// Whether the focus is on a screen of a sliding Home that Back leaves for the one before it.
    pub(in crate::ui) fn slides_down(&self) -> bool {
        self.slides_row > 0.0
            && self.screen == Screen::Home
            && self
                .focused_key
                .as_deref()
                .is_some_and(|key| key.starts_with(GAME) || key.starts_with(MINE))
    }

    /// Favourite, Play or Resume and Options, round and in their `seats`, and the word of
    /// the one in focus under it. A game's page also has the monitor it starts on there, where that is a choice,
    /// and Quit game while it runs. They are there as far as `shown` says, and take the focus only while what is
    /// `down` the page has not got it. False where the game is gone.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::ui) fn slide_actions(
        &mut self,
        ui: &mut Ui,
        view: &View<'_>,
        sources: &[Source<'_>],
        hero: &Hero,
        problem: bool,
        seats: &Seats,
        shown: f32,
        down: bool,
        commands: &mut Vec<Command>,
    ) -> bool {
        let Some(host) = view.hosts.get(hero.host) else {
            return false;
        };
        let Some((source, game)) = sources.iter().find(|s| s.id == hero.host).and_then(|s| {
            let game = s.library?.games.iter().find(|g| g.app_id == hero.app)?;
            Some((s, game))
        }) else {
            return false;
        };
        let state = self.play_state(host, source, game);
        // Play starts from the PC's app list: read it while the player is here, not on the press.
        if state.detail.can_start && matches!(host.apps, Apps::NotLoaded) {
            commands.push(Command::LoadApps(host.id));
        }
        let main = self.main_action(ui, host, game, &state, f32::INFINITY);
        self.slides_play = main.enabled;
        let wanted = |key: &Option<String>| key.as_deref().is_some_and(|k| k.starts_with(HERO));
        // The focus is on Play a frame before its key says so.
        let ids = [PLAY, "hero-star", OPTIONS, MONITOR, "hero-retry", QUIT];
        let has_focus = ids
            .iter()
            .any(|id| ui.memory(|m| m.has_focus(Id::unique(id))));
        // A finger or a wheel leaves the screen without moving the focus: Play takes no press unseen.
        let keys = self.tv || self.input_source != crate::input_source::InputSource::None;
        let seen = keys || shown > 0.5;
        let live = seen && (has_focus || !down) || wanted(&self.restore_key);
        if !live && shown <= 0.0 {
            return true;
        }
        let (mut has_monitor, mut has_quit) = (false, false);
        ui.scope(|ui| {
            ui.multiply_opacity(shown);
            let side = |n: f32| seats.side(n);
            let menu = || hero.menu();
            let mut said = (seats.play.center().x, main.label.to_owned());

            let rect = seats.play;
            let face = Round {
                icon: main.icon,
                said: main.label,
                tone: Tone::Primary,
                working: main.working,
            };
            let play = disc(ui, rect, Id::unique(PLAY), face, main.enabled, live);
            self.focus_item(&play, PLAY, main.enabled && live);
            if game_action_clicked(&play, host, game, main.label, main.working) {
                self.press_main(ui.ctx(), host, game, &state, &main, commands);
            }
            if main.needs.is_none()
                && let Some(anchor) = menu_request_going(ui, &play, None, main.said)
            {
                self.open_menu(menu(), anchor, PLAY.into());
            }

            // They are not there to press while they change places.
            ui.multiply_opacity(seats.sides);
            let live = live && seats.sides > 0.3;
            let star = console::favourite_of(source, game);
            let starred = self.is_starred(source, game);
            let does = if starred {
                en("Remove from favourites")
            } else {
                en("Add to favourites")
            };
            let face = Round::quiet(if starred { Icon::StarOn } else { Icon::Star }, tr(does));
            let id = Id::unique("hero-star");
            let button = disc(ui, side(-1.0), id, face, star.is_some(), live);
            self.focus_item(&button, "hero-star", false);
            if button.has_focus() || button.hovered() {
                said = (side(-1.0).center().x, tr(does).to_owned());
            }
            if button.clicked()
                && let Some(star) = star
            {
                commands.push(Command::ToggleFavourite(star));
            }
            if let Some(anchor) = menu_request_going(ui, &button, None, does) {
                self.open_menu(menu(), anchor, "hero-star".into());
            }

            let face = Round::quiet(Icon::Sliders, tr("Options"));
            let button = disc(ui, side(1.0), Id::unique(OPTIONS), face, true, live);
            self.focus_item(&button, OPTIONS, !main.enabled && live);
            if button.has_focus() || button.hovered() {
                said = (side(1.0).center().x, tr("Options").to_owned());
            }
            let asked = menu_request_going(ui, &button, None, en("Options"));
            let pressed = button.clicked().then_some(Anchor::Below(side(1.0)));
            if let Some(anchor) = asked.or(pressed) {
                self.open_menu(menu(), anchor, OPTIONS.into());
            }

            let on_page = matches!(self.screen, Screen::Game { .. });
            let target = GameTarget::Library {
                app: game.app_id,
                favourite: false,
            };
            let monitors = if state.can_play && on_page {
                self.monitors_for(host, target)
            } else {
                &[]
            };
            has_monitor = !monitors.is_empty();
            if has_monitor {
                let picked = host.record.launch_monitor.as_deref();
                let pill = crate::ui::game::monitor::pill(ui, monitors, picked);
                let rect = side(-2.0);
                let face = Round::quiet(Icon::Monitor, &pill.said);
                let button = disc(ui, rect, Id::unique(MONITOR), face, true, live);
                self.focus_item(&button, MONITOR, false);
                if button.has_focus() || button.hovered() {
                    said = (rect.center().x, trf("Monitor: {}", &[&pill.words]));
                }
                if button.clicked() {
                    let menu = Dialog::MonitorMenu {
                        host: host.id,
                        game: target,
                        play: false,
                    };
                    self.open_menu(menu, Anchor::Under(rect), MONITOR.into());
                }
            }

            let mut next = 2.0;
            let asks = on_page.then(|| self.end_game_prompt(host, target));
            if let Some(asks) = asks.flatten() {
                has_quit = true;
                let face = Round {
                    tone: Tone::Danger,
                    ..Round::quiet(Icon::Power, tr("Quit game"))
                };
                let button = disc(ui, side(next), Id::unique(QUIT), face, true, live);
                self.focus_item(&button, QUIT, false);
                if button.has_focus() || button.hovered() {
                    said = (side(next).center().x, tr("Quit game").to_owned());
                }
                if button.clicked() {
                    self.focused_key = Some(QUIT.into());
                    self.dialog = asks;
                    self.focus_dialog = true;
                }
                next += 1.0;
                // A phone has no room for a third one at that side.
                if frame::Form::of(ui.ctx()) == frame::Form::Phone && !has_monitor {
                    next = -2.0;
                }
            }

            if problem && seats.word > 0.0 {
                let face = Round::quiet(Icon::Refresh, tr("Try again"));
                let id = Id::unique("hero-retry");
                let button = disc(ui, side(next), id, face, true, live);
                self.focus_item(&button, "hero-retry", false);
                if button.has_focus() || button.hovered() {
                    said = (side(next).center().x, tr("Try again").to_owned());
                }
                if button.clicked() {
                    commands.push(Command::ReadAppsAgain(host.id));
                }
            }

            let (x, words) = said;
            if seats.word <= 0.0 {
                return;
            }
            let word = pos2(x, seats.play.bottom() + WORD_GAP);
            let font = semibold(text::BODY);
            ui.painter()
                .text(word, egui::Align2::CENTER_TOP, words, font, *ON_SURFACE);
        });
        // A game that was quit takes its button along: the focus goes to Play.
        let gone = |key: &Option<String>| match key.as_deref() {
            Some(QUIT) => !has_quit,
            Some(MONITOR) => !has_monitor,
            _ => false,
        };
        let lost = match &self.restore_key {
            None => gone(&self.focused_key),
            wanted => gone(wanted),
        };
        if lost && matches!(self.dialog, Dialog::None) {
            self.slides_buttons();
        }
        true
    }
}

/// What a round button shows.
pub(in crate::ui) struct Round<'a> {
    pub icon: Icon,
    pub said: &'a str,
    pub tone: Tone,
    pub working: bool,
}

impl<'a> Round<'a> {
    fn quiet(icon: Icon, said: &'a str) -> Self {
        Self {
            icon,
            said,
            tone: Tone::Quiet,
            working: false,
        }
    }
}

/// A round button that fills `rect`. One that is not `live` is only a picture: the focus passes it by.
pub(in crate::ui) fn disc(
    ui: &Ui,
    rect: Rect,
    id: Id,
    face: Round<'_>,
    enabled: bool,
    live: bool,
) -> Response {
    let sense = if enabled && live {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, id, sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, face.said));
    paint_disc(ui, rect, &face, enabled);
    focus_ring(ui, rect, &response, (rect.width() / 2.0) as u8);
    response
}

/// [`disc`] without the button.
pub(in crate::ui) fn paint_disc(ui: &Ui, rect: Rect, face: &Round<'_>, enabled: bool) {
    let ctx = ui.ctx();
    let main = face.tone == Tone::Primary && enabled;
    let r = rect.width() / 2.0;
    let danger = face.tone == Tone::Danger && enabled;
    let mut shapes = Vec::new();
    if danger {
        face.tone.paint(&mut shapes, ctx, rect, r);
    } else {
        let fill = if main {
            *crate::theme::MOON
        } else {
            *SURFACE_HIGH
        };
        crate::ui::glass::solid(&mut shapes, ctx, rect, r, fill);
    }
    let ink = match (enabled, main) {
        (false, _) => *OUTLINE,
        (true, true) => Tone::Primary.ink(false),
        (true, false) => face.tone.ink(false),
    };
    let glyph = Rect::from_center_size(rect.center(), Vec2::splat((rect.width() * 0.46).round()));
    if face.working {
        shapes.push(ink_spinner(ctx, glyph.center(), glyph.width() / 2.0, ink));
    } else {
        shapes.extend(icons::shapes(face.icon, glyph, ink));
    }
    ui.painter().extend(shapes);
}

/// The name of a screen's games, in the room of a shelf's heading.
pub(super) fn heading(ui: &mut Ui, words: &str, count: Option<usize>) {
    let room = vec2(ui.available_width(), shelves::HEAD_H);
    let (head, _) = ui.allocate_exact_size(room, Sense::hover());
    let size = if count.is_some() {
        t::TYPE_LARGE_TITLE_SIZE
    } else {
        t::TYPE_SECTION_SIZE
    };
    let name = ui.painter().text(
        head.left_center(),
        egui::Align2::LEFT_CENTER,
        words,
        bold(size),
        *ON_SURFACE,
    );
    if let Some(count) = count {
        ui.painter().text(
            pos2(name.right() + 10.0, head.center().y + 2.0),
            egui::Align2::LEFT_CENTER,
            count,
            regular(t::TYPE_SECTION_SIZE),
            *ON_SURFACE_VARIANT,
        );
    }
}

/// The favourites, each with the game it is in the library.
pub(super) type Stars<'a> = Vec<(String, &'a crate::config::Favourite)>;

pub(super) fn starred_games(data: &HomeData) -> Stars<'_> {
    let game = |s: &console::Starred| game_key(data, s.host, s.app_id);
    let starred = data.slices.starred.iter();
    starred.map(|s| (game(s), &s.favourite)).collect()
}

fn star_of<'a>(stars: &Stars<'a>, game: &str) -> Option<&'a crate::config::Favourite> {
    stars
        .iter()
        .find(|(of, _)| of == game)
        .map(|(_, star)| *star)
}

/// What a game is known by here, the same for every copy of it.
pub(super) fn game_key(data: &HomeData, host: u64, app: u32) -> String {
    let entry = data.library.shown_entry_for(host, app);
    entry.map_or_else(|| format!("{host}:{app}"), |e| e.key.clone())
}

/// The player's own games: what runs or was played last, then favourites, then what else was played.
/// Each game once.
pub(super) fn my_games<'a>(data: &'a HomeData, stars: &Stars<'a>) -> Vec<CoverItem<'a>> {
    let HomeData {
        library, slices, ..
    } = data;
    let playing = slices.playing.iter().map(|p| {
        let badge = match p.playing {
            console::Playing::Running => Badge::Running,
            console::Playing::Suspended => Badge::Suspended,
        };
        (p.host, p.app_id, &p.title, Some(badge))
    });
    let recent = slices
        .recent
        .iter()
        .map(|r| (r.host, r.app_id, &r.title, None));
    let mut played: Vec<_> = playing.chain(recent).collect();
    let others = played.split_off(played.len().min(1));
    let starred = slices
        .starred
        .iter()
        .map(|s| (s.host, s.app_id, &s.title, None));
    let mut items: Vec<CoverItem<'a>> = Vec::new();
    for (host, app, title, badge) in played.into_iter().chain(starred).chain(others) {
        let entry = library.shown_entry_for(host, app);
        let game = game_key(data, host, app);
        if items.iter().any(|item| item.game == game) {
            continue;
        }
        let star = star_of(stars, &game);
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
            starred: star.is_some(),
        });
    }
    // Nothing played and no favourites yet: the library's own start.
    if items.is_empty() {
        let first = library.shown().iter().take(RECENTS);
        items.extend(first.map(|e| CoverItem::of(e, format!("{MINE}{}", e.key))));
    }
    items
}

/// The words of the game in focus, in the middle of the page and ending at `foot`. Where its title stands.
pub(in crate::ui) fn name_over(ui: &Ui, title: &str, lead: &Lead, foot: f32) -> Rect {
    Name::set(ui, title, lead.status.as_ref(), &lead.lines).paint(ui, foot)
}

/// A title with a line over it and lines under it, all in the middle of the page.
pub(in crate::ui) struct Name<'a> {
    status: Option<(&'a Line, std::sync::Arc<egui::Galley>)>,
    title: std::sync::Arc<egui::Galley>,
    lines: Vec<(&'a Line, std::sync::Arc<egui::Galley>)>,
    pub height: f32,
}

impl<'a> Name<'a> {
    const GAP: f32 = 6.0;

    pub(in crate::ui) fn set(
        ui: &Ui,
        title: &str,
        status: Option<&'a Line>,
        lines: &'a [Line],
    ) -> Self {
        let share = if frame::Form::of(ui.ctx()) == frame::Form::Phone {
            1.0
        } else {
            0.6
        };
        let width = ui.available_rect_before_wrap().width() * share;
        let title = stage::title(ui, title, width);
        let line = |line| (line, stage::line_galley(ui, line, width));
        let status = status.map(line);
        let lines: Vec<_> = lines.iter().map(line).collect();
        let words = status.iter().chain(&lines);
        let height = title.size().y + words.map(|(_, g)| g.size().y + Self::GAP).sum::<f32>();
        Self {
            status,
            title,
            lines,
            height,
        }
    }

    /// Ends at `foot`. Where the title stands.
    pub(in crate::ui) fn paint(self, ui: &Ui, foot: f32) -> Rect {
        self.paint_coming(ui, foot, 1.0)
    }

    /// [`Self::paint`] with the lines around the title only as far there as `come` says.
    pub(in crate::ui) fn paint_coming(self, ui: &Ui, foot: f32, come: f32) -> Rect {
        let mut around = ui.painter().clone();
        around.multiply_opacity(come);
        let middle = ui.available_rect_before_wrap().center().x;
        let left = |wide: f32| middle - wide / 2.0;
        let mut y = foot - self.height;
        if let Some((line, galley)) = self.status {
            let h = galley.size().y;
            let x = left(stage::line_width(line, &galley));
            stage::paint_line(&around, pos2(x, y), line, galley);
            y += h + Self::GAP;
        }
        let title = self.title;
        let h = title.size().y;
        let place = Rect::from_min_size(pos2(left(title.size().x), y), title.size());
        // Rows of a long name line up at their start: the widest one stands in the middle.
        ui.painter().galley(place.min, title, *ON_SURFACE);
        y += h;
        for (line, galley) in self.lines {
            y += Self::GAP;
            let h = galley.size().y;
            let x = left(stage::line_width(line, &galley));
            stage::paint_line(&around, pos2(x, y), line, galley);
            y += h;
        }
        place
    }
}
