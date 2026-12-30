//! Showcase: the game to play stays on top with its art, name and Play while the games scroll under
//! it. A press on a game puts that one on top. The top shrinks to a slim bar on the way down, and is one from
//! the start in a low window. On a phone held upright it scrolls away, and the slim bar comes in at the foot,
//! where a thumb reaches it.

use super::slides::{self, Lead, PLAY_OVER, PLAY_SIZE, Seats, WORD_GAP};
use super::*;

/// Play, and the buttons beside it, in the slim bar.
const SLIM_PLAY: f32 = 52.0;
const SLIM_SIDE: f32 = 44.0;
const SLIM_GAP: f32 = 8.0;
/// What the slim bar has under the row with the PC and Search.
const SLIM_H: f32 = 68.0;
/// The slim bar at a phone's foot, the air around it, and how far the page scrolls while it comes.
const FOOT_BAR: f32 = 64.0;
const FOOT_AIR: f32 = 8.0;
const FOOT_COMES: f32 = 56.0;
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

/// The game on top as it stands in this frame.
struct Top {
    /// Its room, which scrolls away on a phone, and how high that is at the page's start.
    place: Rect,
    whole: f32,
    /// How far it has become the slim bar.
    shut: f32,
    /// Where that bar is at a phone's foot.
    foot: Option<Rect>,
}

impl Launcher {
    /// Whether Home keeps its game on top.
    pub(in crate::ui) fn pins_game(&self) -> bool {
        self.showcase() && self.screen == Screen::Home && self.work_host.is_none()
    }

    /// Whether its top is over the page all the way down.
    pub(in crate::ui) fn top_stays(&self, ctx: &egui::Context) -> bool {
        let phone = frame::Form::of(ctx) == frame::Form::Phone;
        self.on_top.is_some() && self.pins_game() && !phone
    }

    /// A press on a game of such a Home puts it on top; one with a key goes on to Play. False where it opens the
    /// game's page.
    pub(super) fn puts_on_top(&mut self, ctx: &egui::Context, item: &CoverItem<'_>) -> bool {
        let puts = self.on_top.is_some() && self.pins_game();
        if puts {
            self.follow = Follow::on(Hero {
                host: item.host,
                app: item.app,
                title: item.title.to_owned(),
            });
            if self.input_source != crate::input_source::InputSource::None {
                self.pinned_from = Some(item.key.clone());
                self.slides_play = true;
                self.slides_buttons();
            }
            ctx.request_repaint();
        }
        puts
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
        let at_foot = form == frame::Form::Phone;
        let whole = if low { slim } else { room.max(least) };
        self.slides_row = (whole - slim).max(1.0);
        let shut = if low {
            1.0
        } else if at_foot {
            // The bar is there before Play is gone under the window's top.
            let gone = whole - under + PLAY_OVER - safe_area::safe_area(&ctx).top;
            ((scrolled - gone) / FOOT_COMES + 1.0).clamp(0.0, 1.0)
        } else {
            (scrolled / self.slides_row).clamp(0.0, 1.0)
        };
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
            if wide {
                self.game_card(ui, view, &mine[n], size.x, false, commands);
            } else {
                self.game_cover(ui, view, &mine[n], caption, size.x, false, commands);
            }
        });
        if on(&self.focused_key, slides::MINE) {
            self.slides_left = self.focused_key.clone();
            // Keys bring the start of the page back with the row. A finger has it where it wants it.
            if keys && (self.focused_key != before || self.slides_settles) {
                slides::slide(ui, top + said.min(self.slides_row));
            }
        }
        ui.add_space(ROW_FOOT);
        let second = ui.cursor().top() - slim;
        ui.scope(|ui| {
            if self.tv {
                ui.multiply_opacity((3.0 * shut).min(1.0));
            }
            self.all_games_slide(ui, view, &sorted, &stars, second, commands);
        });

        // Drawn last: it lies over the games.
        let page = ui.max_rect();
        let (from, height) = if at_foot {
            ui.add_space(FOOT_BAR + FOOT_AIR);
            (top, whole)
        } else {
            (window.top(), (whole - scrolled).max(slim))
        };
        let foot = at_foot.then(|| {
            let end = frame::page_rect(&ctx).bottom() - FOOT_AIR;
            let down = (1.0 - shut) * (FOOT_BAR + FOOT_AIR);
            Rect::from_min_max(pos2(page.left(), end - FOOT_BAR), pos2(page.right(), end))
                .expand2(vec2(FOOT_AIR, 0.0))
                .translate(vec2(0.0, down))
        });
        let place = Rect::from_min_size(pos2(window.left(), from), vec2(window.width(), height));
        let mut over = ui.new_child(
            UiBuilder::new()
                .id_salt("home-pinned")
                .max_rect(place.with_min_x(page.left()).with_max_x(page.right()))
                .layout(Layout::top_down(Align::Min)),
        );
        // No touch goes through to a game under it, but a finger scrolls the page from here too.
        let ground = foot.filter(|_| shut > 0.0).unwrap_or(place);
        over.interact(ground, Id::unique("home-pinned-ground"), Sense::CLICK);
        let game = Top {
            place,
            whole,
            shut,
            foot,
        };
        self.pinned_game(
            &mut over,
            view,
            sources,
            hero,
            lead.as_ref(),
            &game,
            commands,
        );
        let comes = on(&self.focused_key, slides::HERO) && !on(&before, slides::HERO);
        if keys && comes && self.pinned_from.is_none() {
            // They stay where they are, so the page does not go to its start by itself.
            slides::slide(ui, top);
        }
        self.phone_row(&mut over, view, from);
        crate::gui::keep_in_place(&ctx, &slides::BUTTONS.map(Id::unique));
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

    #[allow(clippy::too_many_arguments)]
    fn pinned_game(
        &mut self,
        ui: &mut Ui,
        view: &View<'_>,
        sources: &[Source<'_>],
        hero: &Hero,
        lead: Option<&Lead>,
        top: &Top,
        commands: &mut Vec<Command>,
    ) {
        let ctx = ui.ctx().clone();
        let Top {
            place, whole, shut, ..
        } = *top;
        let page = ui.max_rect();
        let picture = lead.map_or(Picture::Plain, |lead| lead.picture.clone());
        let game = Id::unique(("stage", hero.host, hero.app));
        let dark = if top.foot.is_some() { 0.0 } else { shut };
        slides::art_on_top(ui, game, picture, place, whole, dark);
        if let Some(bar) = top.foot.filter(|_| shut > 0.0) {
            let round = t::RADIUS_GROUP;
            // No cut names between it and the tabs.
            let under = Rect::from_x_y_ranges(
                place.x_range(),
                bar.center().y..=frame::page_rect(&ctx).bottom(),
            );
            let ground = frame::canvas(&ctx).gamma_multiply(shut);
            ui.painter().rect_filled(under, 0.0, ground);
            ui.painter().rect_filled(bar, round, *SURFACE_HIGH);
            let line = Stroke::new(1.0, ON_SURFACE_VARIANT.gamma_multiply(0.25));
            ui.painter()
                .rect_stroke(bar, round, line, egui::StrokeKind::Inside);
        } else if shut >= 1.0 {
            let line = Stroke::new(1.0, ON_SURFACE_VARIANT.gamma_multiply(0.2));
            ui.painter()
                .hline(place.x_range(), place.bottom() - 0.5, line);
        }
        // A TV's bar comes over the name, and in the slim bar over all of it.
        let bar = if self.tv { self.bar_shown(&ctx) } else { 0.0 };
        let open = 1.0 - bar;
        if self.tv {
            // There is a bar over it: beside the mark that stands for that.
            let at = pos2(page.left() + 42.0, frame::bar_band(&ctx).center());
            let up = Rect::from_center_size(at, Vec2::splat(slides::MORE));
            let ink = ON_SURFACE_VARIANT.gamma_multiply((1.0 - 2.0 * shut).max(0.0) * open);
            ui.painter().extend(icons::shapes(Icon::Up, up, ink));
        }
        let Some(lead) = lead else { return };

        let (early, late) = (
            (1.0 - 2.5 * shut).max(0.0),
            (2.5 * shut - 1.5).max(0.0) * open,
        );
        let big = pos2(
            place.center().x,
            place.top() + whole - FOOT - t::TYPE_BODY_LINE - WORD_GAP - PLAY_SIZE / 2.0,
        );
        let line = top.foot.map_or_else(
            || place.top() + self.pinned_clear(&ctx) + SLIM_H / 2.0 - 4.0,
            |bar| bar.center().y,
        );
        let small = pos2(page.right() - SLIM_PLAY / 2.0, line);
        // Play goes all the way from the middle to the slim bar's end. What stands beside it changes places
        // while it is on its way. To a phone's foot it does not go: it leaves here and comes there.
        let (at, size) = if top.foot.is_none() {
            let size = egui::lerp(PLAY_SIZE..=SLIM_PLAY, shut);
            (big + (small - big) * shut, size)
        } else if shut < 0.5 {
            (big, PLAY_SIZE)
        } else {
            (small, SLIM_PLAY)
        };
        let shown = if top.foot.is_some() {
            early.max(late)
        } else {
            1.0 - bar * shut
        };
        let seats = if shut < 0.5 {
            Seats {
                sides: early,
                word: early,
                ..Seats::round(at)
            }
            .play(size)
        } else {
            let first = page.right() - SLIM_PLAY - SLIM_GAP - SLIM_SIDE / 2.0;
            let side = |n: f32| {
                let x = first - n * (SLIM_SIDE + SLIM_GAP);
                Rect::from_center_size(pos2(x, at.y), Vec2::splat(SLIM_SIDE))
            };
            Seats {
                play: Rect::from_center_size(at, Vec2::splat(size)),
                star: side(1.0),
                options: side(0.0),
                sides: late,
                word: 0.0,
            }
        };
        if early > 0.0 {
            ui.scope(|ui| {
                ui.multiply_opacity(early * open);
                let foot = at.y - size / 2.0 - PLAY_OVER;
                let name = slides::name_over(ui, &hero.title, lead, foot);
                if shut <= 0.0 {
                    slides::Place {
                        name: name.bottom() - place.top(),
                        play: at.y - place.top(),
                    }
                    .keep(&ctx);
                }
            });
        }
        if late > 0.0 {
            let room = seats.star.left() - SLIM_GAP - page.left();
            slim_name(ui, &hero.title, lead, pos2(page.left(), line), room, late);
        }
        self.slide_actions(
            ui,
            view,
            sources,
            hero,
            lead.problem,
            &seats,
            shown,
            false,
            commands,
        );
    }
}

/// The name in the slim bar with a line over it, `room` wide with their start's middle `at`, as far there as
/// `shown` says.
fn slim_name(ui: &Ui, title: &str, lead: &Lead, at: Pos2, room: f32, shown: f32) {
    let set = |words: &str, font, color: Color32| {
        let ink = color.gamma_multiply(shown);
        let mut job = egui::text::LayoutJob::simple_singleline(words.to_owned(), font, ink);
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

/// The ring around the game that is on top, a faint one with `keys`, whose focus has the bright one.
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
