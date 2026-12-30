//! Showcase: the game to play is on top with its art, name and Play, and the games are under it. A press on a
//! game of the row under Play puts that one on top. Where Play is not in sight, as in all games, the press
//! brings a Play onto the game's own cover, and the next one starts it.

use super::slides::{self, Lead, PLAY_OVER, PLAY_SIZE, Round, Seats, WORD_GAP};
use super::*;

/// Play, and the buttons beside it, in the slim top of a low window.
const SLIM_PLAY: f32 = 52.0;
const SLIM_SIDE: f32 = 44.0;
const SLIM_GAP: f32 = 8.0;
/// What the slim top has under the row with the PC and Search.
const SLIM_H: f32 = 68.0;
/// Play on a cover: its share of the cover's short side, its limits, the button for the options in the corner,
/// how dark the cover is under them, and how long they take to come.
const COVER_PLAY: f32 = 0.55;
const COVER_PLAY_SIZE: std::ops::RangeInclusive<f32> = 44.0..=72.0;
const COVER_SIDE: f32 = 36.0;
const COVER_DARK: f32 = 0.45;
const COVER_SECONDS: f64 = 0.14;
/// Between the word under Play and the end of the top.
const FOOT: f32 = 6.0;
/// Under the row, and how much of the next heading shows that there is more.
const ROW_FOOT: f32 = 14.0;
const PEEK: f32 = 40.0;
/// The room for the name over Play, and for the line under it, which a low window goes without.
const NAME_ROOM: f32 = 74.0;
const LINE_ROOM: f32 = 28.0;
/// How far a TV's name goes up into the overscan: its line height is air.
const TV_AIR: f32 = 10.0;

/// The game with Play on its cover.
pub(in crate::ui) struct CoverPlay {
    key: String,
    host: u64,
    app: u32,
    /// The cover as it was drawn last, and in which pass.
    pub(in crate::ui) image: Rect,
    pass: u64,
    since: f64,
    /// It was pressed again in this pass.
    pressed: bool,
}

impl Launcher {
    /// Whether Home keeps its game on top.
    pub(in crate::ui) fn pins_game(&self) -> bool {
        self.showcase() && self.screen == Screen::Home && self.work_host.is_none()
    }

    /// A press on a game of such a Home puts it on top; one with a key goes on to Play. Where that Play is not
    /// in sight, one comes on the cover, which the next press starts. False where a press opens the game's page.
    pub(super) fn puts_on_top(&mut self, ctx: &egui::Context, item: &CoverItem<'_>) -> bool {
        if self.on_top.is_none() || !self.pins_game() {
            return false;
        }
        if let Some(play) = self.cover_play.as_mut().filter(|play| play.key == item.key) {
            play.pressed = true;
            return true;
        }
        self.follow = Follow::on(Hero {
            host: item.host,
            app: item.app,
            title: item.title.to_owned(),
        });
        self.cover_play = None;
        if item.key.starts_with(slides::GAME) || !self.top_play_seen {
            self.cover_play = Some(CoverPlay {
                key: item.key.clone(),
                host: item.host,
                app: item.app,
                image: Rect::NOTHING,
                pass: ctx.cumulative_pass_nr(),
                since: ctx.input(|i| i.time),
                pressed: false,
            });
        } else if self.input_source != crate::input_source::InputSource::None {
            self.pinned_from = Some(item.key.clone());
            self.slides_play = true;
            self.slides_buttons();
        }
        ctx.request_repaint();
        true
    }

    /// Whether `key`'s game has Play on its cover, which now stands at `image`.
    pub(super) fn plays_on_cover(&mut self, ctx: &egui::Context, key: &str, image: Rect) -> bool {
        let play = self.cover_play.as_mut().filter(|play| play.key == key);
        play.is_some_and(|play| {
            play.image = image;
            play.pass = ctx.cumulative_pass_nr();
            true
        })
    }

    /// Play on the cover of the game that was pressed, over what `ui` shows.
    fn cover_play(
        &mut self,
        ui: &mut Ui,
        view: &View<'_>,
        sources: &[Source<'_>],
        commands: &mut Vec<Command>,
    ) {
        let ctx = ui.ctx().clone();
        let Some(mut play) = self.cover_play.take() else {
            return;
        };
        // Its card is gone, or the page was left.
        if play.pass + 2 < ctx.cumulative_pass_nr() {
            return;
        }
        let game = sources.iter().find(|s| s.id == play.host).and_then(|s| {
            let game = s.library?.games.iter().find(|g| g.app_id == play.app)?;
            Some((s, game))
        });
        let (Some(host), Some((source, game))) = (view.hosts.get(play.host), game) else {
            return;
        };
        let state = self.play_state(host, source, game);
        if state.detail.can_start && matches!(host.apps, Apps::NotLoaded) {
            commands.push(Command::LoadApps(host.id));
        }
        let main = self.main_action(ui, host, game, &state, f32::INFINITY);
        if std::mem::take(&mut play.pressed) && !main.working {
            if main.enabled {
                self.press_main(&ctx, host, game, &state, &main, commands);
            } else {
                // Its page says why it does not start.
                stage::selected(&ctx, play.host, play.app, play.image);
                self.open(Screen::Game {
                    host: play.host,
                    app: play.app,
                });
                return;
            }
        }
        if play.image.is_positive() && ui.is_rect_visible(play.image) {
            let still = ctx.global_style().animation_time <= 0.0;
            let gone = ctx.input(|i| i.time) - play.since;
            let there = if still {
                1.0
            } else {
                (gone / COVER_SECONDS).clamp(0.0, 1.0) as f32
            };
            if there < 1.0 {
                ctx.request_repaint();
            }
            let image = play.image;
            let options = ui.scope(|ui| {
                ui.multiply_opacity(there);
                let dark = frame::canvas(&ctx).gamma_multiply(COVER_DARK);
                ui.painter().rect_filled(image, t::RADIUS_COVER, dark);
                let size = image.size().min_elem() * COVER_PLAY;
                let size = size.clamp(*COVER_PLAY_SIZE.start(), *COVER_PLAY_SIZE.end());
                let face = Round {
                    icon: main.icon,
                    said: main.label,
                    tone: Tone::Primary,
                    working: main.working,
                };
                let at = Rect::from_center_size(image.center(), Vec2::splat(size));
                slides::paint_disc(ui, at, &face, main.enabled);
                // A pointer has the cover's own button for them, and keys and a remote have theirs.
                safe_area::is_touch_device(&ctx).then(|| {
                    let corner = image.right_top() + vec2(-6.0 - COVER_SIDE, 6.0);
                    let at = Rect::from_min_size(corner, Vec2::splat(COVER_SIDE));
                    let face = Round::quiet(Icon::Sliders, tr("Options"));
                    slides::disc(ui, at, Id::unique("cover-options"), face, true, true)
                })
            });
            if let Some(options) = options.inner.filter(Response::clicked) {
                let menu = Dialog::GameMenu {
                    host: play.host,
                    game: GameTarget::Library {
                        app: play.app,
                        favourite: false,
                    },
                };
                self.open_menu(menu, Anchor::Below(options.rect), play.key.clone());
            }
        }
        self.cover_play = Some(play);
    }

    /// Where the game on top may start, from the window's top: under the bar, but a TV's is not there until
    /// the focus goes up to it.
    fn pinned_clear(&self, ctx: &egui::Context) -> f32 {
        if self.tv {
            frame::bar_band(ctx).min - TV_AIR
        } else {
            frame::bar_end(ctx)
        }
    }

    pub(super) fn pinned_home(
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
        let scrolled = (window.top() - top).max(0.0);
        // The focus went on to another game.
        if self.input_source != crate::input_source::InputSource::None
            && matches!(self.dialog, Dialog::None)
        {
            let here = self.focused_key.clone();
            self.cover_play
                .take_if(|play| Some(&play.key) != here.as_ref());
        }
        let hero = data.hero.as_ref().expect("home_slides saw one");
        let mut lead = self.lead(ui, view, sources, data, commands);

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
        let stars = slides::starred_games(data);
        let mine = slides::my_games(data, &stars);
        self.back_to_cover(&sorted);
        self.keep_row_focus(ui, &mine);
        let caption = Caption::for_row(mine.iter().map(|item| item.badge));
        let wide = self.settings.home_wide_cards;
        let size = if wide {
            let width = slides::wide_width(&ctx, ui.available_width());
            vec2(width, wide_height(width))
        } else {
            let width = CoverGrid::on(ui, self.grid_cover(&ctx)).width;
            vec2(width, cover_height(width) + caption.height())
        };

        // The top takes what the row leaves of the window.
        let clear = self.pinned_clear(&ctx);
        let slim = clear + SLIM_H;
        let row = shelves::HEAD_H + size.y + ROW_FOOT;
        // A TV's button hints stand where all games would show.
        let peek = if self.tv { 0.0 } else { PEEK };
        let room = frame::page_rect(&ctx).height() - row - peek;
        let under = PLAY_OVER + PLAY_SIZE + WORD_GAP + t::TYPE_BODY_LINE + FOOT;
        let least = clear + NAME_ROOM + under;
        if room < least + LINE_ROOM
            && let Some(lead) = lead.as_mut().filter(|lead| !lead.problem)
        {
            lead.lines.clear();
        }
        // A window held sideways is too low for it.
        let form = frame::Form::of(&ctx);
        let low = form == frame::Form::Handheld;
        let whole = if low { slim } else { room.max(least) };
        let shown = slides::game_key(data, hero.host, hero.app);
        self.on_top = Some(shown.clone());

        let before = self.focused_key.clone();
        let on = |key: &Option<String>, part: &str| {
            key.as_deref().is_some_and(|key| key.starts_with(part))
        };
        let keys = self.input_source != crate::input_source::InputSource::None;
        let on_games = |key: &Option<String>| on(key, slides::MINE) || on(key, slides::GAME);
        if !keys || on_games(&before) && before != self.pinned_from {
            self.pinned_from = None;
        }
        // Up from the first line goes back to the game it was left from, not to the nearest one.
        if self.slides_first_line && on(&before, slides::GAME) && self.slides_go(ui, Key::ArrowUp) {
            let left = self.slides_left.clone();
            let left = left.filter(|key| mine.iter().any(|item| item.key == *key));
            self.restore_key = left.or_else(|| mine.first().map(|item| item.key.clone()));
        }
        // Down goes back to the game that was put on top, else to the one that is, by way of what a PC says.
        let below = mine.iter().find(|item| item.game == shown);
        let below = below.or(mine.first()).map(|item| item.key.clone());
        let notes = self.notes_wait(view, scrolled, keys && on_games(&before));
        let note = self.note_key(view).filter(|_| notes).map(str::to_owned);
        let on_note = self.on_note();
        self.bar_moves(ui);
        if on(&before, slides::HERO) && self.slides_go(ui, Key::ArrowDown) {
            self.restore_key = self.pinned_from.take().or(note).or(below);
        } else if on_note && self.leaves_card && self.slides_go(ui, Key::ArrowDown) {
            self.restore_key = below;
        } else if on_note && self.slides_go(ui, Key::ArrowUp) {
            self.slides_buttons();
        } else if on(&before, slides::MINE) && self.slides_go(ui, Key::ArrowUp) {
            self.follow.turn();
            self.slides_buttons();
        }

        ui.add_space(whole);
        if notes {
            self.home_notes(ui, view, commands);
        }
        let said = ui.cursor().top() - top - whole;
        if keys && self.on_note() && self.focused_key != before {
            slides::slide(ui, top);
        }
        slides::heading(ui, tr("Your games"), None);
        let mut pinned = vec![0];
        for key in [&self.restore_key, &self.focused_key, &self.slides_left] {
            let at = key
                .as_ref()
                .and_then(|key| mine.iter().position(|i| i.key == *key));
            push_pinned_row(&mut pinned, at);
        }
        let id = Id::unique("home-slides-row");
        shelves::row_of_covers(ui, id, mine.len(), size, &pinned, |ui, n| {
            // Left and Right go through the games at once, but a TV starts on Play.
            let first = n == 0 && !self.tv;
            if wide {
                self.game_card(ui, view, &mine[n], size.x, first, commands);
            } else {
                self.game_cover(ui, view, &mine[n], caption, size.x, first, commands);
            }
        });
        if on(&self.focused_key, slides::MINE) {
            self.slides_left = self.focused_key.clone();
            // Keys bring the start of the page back with the row. A finger has it where it wants it.
            if keys && (self.focused_key != before || self.slides_settles) {
                slides::slide(ui, top + said);
            }
        }
        ui.add_space(ROW_FOOT);
        // All games stand under the bar once the page is there. A TV's is not there, and what is over them is off
        // its screen.
        let mut second = ui.cursor().top();
        if self.tv {
            ui.add_space(clear);
        } else {
            second -= clear;
        }
        self.slides_row = (second - top).max(1.0);
        let there = (scrolled / self.slides_row).clamp(0.0, 1.0);
        ui.scope(|ui| {
            if self.tv {
                ui.multiply_opacity((3.0 * there).min(1.0));
            }
            self.all_games_slide(ui, view, &sorted, &stars, second, commands);
        });
        self.cover_play(ui, view, sources, commands);

        let page = ui.max_rect();
        let place = Rect::from_min_size(pos2(window.left(), top), vec2(window.width(), whole));
        let mut over = ui.new_child(
            UiBuilder::new()
                .id_salt("home-pinned")
                .max_rect(place.with_min_x(page.left()).with_max_x(page.right()))
                .layout(Layout::top_down(Align::Min)),
        );
        // A finger scrolls the page from here too.
        over.interact(place, Id::unique("home-pinned-ground"), Sense::CLICK);
        let lead = lead.as_ref();
        let play = self.pinned_game(&mut over, view, sources, hero, lead, low, commands);
        let sight = frame::page_rect(&ctx);
        let sight = sight.with_min_y(sight.top().max(window.top()));
        self.top_play_seen = sight.contains_rect(play);
        let comes = on(&self.focused_key, slides::HERO) && !on(&before, slides::HERO);
        if keys && comes {
            // Play comes with all that is around it.
            slides::slide(ui, top);
        }
        self.phone_row(&mut over, view, top);
        crate::gui::keep_in_place(&ctx, &slides::BUTTONS.map(Id::unique));
    }

    /// After a stream or a dialog the focus goes to the page's first item. A game of all games that had it
    /// gets it back, so the player goes on where the game was started.
    fn back_to_cover(&mut self, all: &[&console::Entry]) {
        let keys = self.tv || self.input_source != crate::input_source::InputSource::None;
        if !keys || !self.focus_screen || self.restore_key.is_some() {
            return;
        }
        let game = self.focused_key.as_deref();
        let game = game.and_then(|key| key.strip_prefix(slides::GAME));
        if game.is_some_and(|game| all.iter().any(|entry| entry.key == game)) {
            self.restore_key = self.focused_key.clone();
        }
    }

    /// Whether what a PC has to say shows. It comes only while the page is at its start and the keys are not
    /// at the games, or those would move under the player. It stays while a menu hides the tip.
    fn notes_wait(&mut self, view: &View<'_>, scrolled: f32, at_games: bool) -> bool {
        if matches!(self.dialog, Dialog::None) {
            let failed = |host: &Host| host.native.error.is_some();
            let some = self.note_key(view).is_some() || view.hosts.list.iter().any(failed);
            self.slides_notes = some && (self.slides_notes || scrolled <= 0.5 && !at_games);
        }
        self.slides_notes
    }

    /// The game on top, which fills `ui`: slim where the window is `low`. Where its Play is.
    #[allow(clippy::too_many_arguments)]
    fn pinned_game(
        &mut self,
        ui: &mut Ui,
        view: &View<'_>,
        sources: &[Source<'_>],
        hero: &Hero,
        lead: Option<&Lead>,
        low: bool,
        commands: &mut Vec<Command>,
    ) -> Rect {
        let ctx = ui.ctx().clone();
        let page = ui.max_rect();
        let place = Rect::from_x_y_ranges(ctx.content_rect().x_range(), page.y_range());
        let picture = lead.map_or(Picture::Plain, |lead| lead.picture.clone());
        let game = Id::unique(("stage", hero.host, hero.app));
        slides::art_on_top(ui, game, picture, place, if low { 1.0 } else { 0.0 });
        // A TV's bar comes over the name.
        let open = if self.tv {
            1.0 - self.bar_shown(&ctx)
        } else {
            1.0
        };
        if self.tv {
            // There is a bar over it: beside the mark that stands for that.
            let at = pos2(
                page.left() + 42.0,
                place.top() + frame::bar_band(&ctx).center(),
            );
            let up = Rect::from_center_size(at, Vec2::splat(slides::MORE));
            let ink = ON_SURFACE_VARIANT.gamma_multiply(open);
            ui.painter().extend(icons::shapes(Icon::Up, up, ink));
        }
        let Some(lead) = lead else {
            return Rect::NOTHING;
        };
        let seats = if low {
            let line = place.top() + self.pinned_clear(&ctx) + SLIM_H / 2.0 - 4.0;
            let first = page.right() - SLIM_PLAY - SLIM_GAP - SLIM_SIDE / 2.0;
            let side = |n: f32| {
                let x = first - n * (SLIM_SIDE + SLIM_GAP);
                Rect::from_center_size(pos2(x, line), Vec2::splat(SLIM_SIDE))
            };
            let at = pos2(page.right() - SLIM_PLAY / 2.0, line);
            let seats = Seats {
                play: Rect::from_center_size(at, Vec2::splat(SLIM_PLAY)),
                star: side(1.0),
                options: side(0.0),
                sides: 1.0,
                word: 0.0,
            };
            let room = seats.star.left() - SLIM_GAP - page.left();
            slim_name(ui, &hero.title, lead, pos2(page.left(), line), room);
            seats
        } else {
            let foot = place.bottom() - FOOT - t::TYPE_BODY_LINE - WORD_GAP;
            let seats = Seats::round(pos2(place.center().x, foot - PLAY_SIZE / 2.0));
            ui.scope(|ui| {
                ui.multiply_opacity(open);
                let name = slides::name_over(ui, &hero.title, lead, seats.play.top() - PLAY_OVER);
                slides::Place {
                    name: name.bottom() - place.top(),
                    play: seats.play.center().y - place.top(),
                }
                .keep(&ctx);
            });
            seats
        };
        let problem = lead.problem;
        self.slide_actions(
            ui, view, sources, hero, problem, &seats, 1.0, false, commands,
        );
        seats.play
    }
}

/// The name in the slim top with a line over it, `room` wide with their start's middle `at`.
fn slim_name(ui: &Ui, title: &str, lead: &Lead, at: Pos2, room: f32) {
    let set = |words: &str, font, color: Color32| {
        let mut job = egui::text::LayoutJob::simple_singleline(words.to_owned(), font, color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(room);
        ui.painter().layout_job(job)
    };
    let title = set(title, bold(t::TYPE_SECTION_SIZE), *ON_SURFACE);
    let words = lead.status.as_ref().or(lead.lines.first());
    let words = words.map(|line| {
        let font = regular(t::TYPE_CAPTION_SIZE);
        set(&line.words, font, *ON_SURFACE_VARIANT)
    });
    let height = title.size().y + words.as_ref().map_or(0.0, |words| words.size().y);
    let mut y = at.y - height / 2.0;
    if let Some(words) = words {
        let h = words.size().y;
        ui.painter().galley(pos2(at.x, y), words, *ON_SURFACE);
        y += h;
    }
    ui.painter().galley(pos2(at.x, y), title, *ON_SURFACE);
}

/// The ring around the game that was picked, a faint one with `keys`, whose focus has the bright one.
pub(super) fn mark_on_top(ui: &Ui, image: Rect, keys: bool) {
    let ink = if keys {
        ON_SURFACE_VARIANT.gamma_multiply(0.45)
    } else {
        *ON_SURFACE
    };
    let ring = Stroke::new(2.5, ink);
    let round = t::RADIUS_COVER + 4.0;
    ui.painter()
        .rect_stroke(image.expand(3.0), round, ring, egui::StrokeKind::Outside);
}
