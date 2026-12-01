use super::cards::{IMAGE_FILTER, paint_cover};
use super::cards::{
    Shelf, catalog_row, grid_card_width, library_card, poster_grid, poster_strip, preview_card,
};
use super::icons::{Icon, append_icon, paint_icon};
use super::widgets::{
    clear_button, column_span, empty, faint, gradient, icon_button, loading_screen, page_title,
    paint_spinner, primary, section,
};
use super::{Page, SEARCH_DEBOUNCE, ViewState, go, open_detail, problem_text};
use crate::i18n::{Text, pt, t};
use crate::theme;
use cineo_core::addon::{ContentType, MetaPreview};
use cineo_core::app::{
    Action, CatalogTarget, LibraryItem, State, continue_watching, discover_genres, featured,
};
use eframe::egui::{
    self, Color32, ComboBox, CornerRadius, FontId, Key, Margin, Rect, RichText, Role, Sense,
    Stroke, StrokeKind, TextEdit, TextFormat, Ui, Vec2, WidgetInfo, pos2, text::LayoutJob, vec2,
};
use std::time::Duration;

pub(super) fn board_page(ui: &mut Ui, state: &State, view: &mut ViewState, out: &mut Vec<Action>) {
    let resume = continue_watching(&state.library, state.settings.watched_at);
    if !resume.is_empty() {
        section(ui, &t!("Continue watching"), |_| {});
        poster_strip(ui, "continue", |ui| {
            for item in resume {
                library_card(ui, theme::CARD_WIDTH, item, Shelf::ContinueWatching, out);
            }
        });
        ui.add_space(theme::SECTION_GAP);
    }
    if state.installed.is_empty() {
        page_title(ui, &t!("Home"), None);
        empty(
            ui,
            &t!("No addons installed. Catalogs show up here once you add one by its manifest URL."),
        );
        if primary(ui, true, &t!("Open Addons")).clicked() {
            go(Page::Addons, state, view, out);
        }
    }
    for (index, row) in state.board.iter().enumerate() {
        catalog_row(ui, ("board", index), row, Some(&mut *view), out);
    }
}

const BANNER_LOGO: Vec2 = vec2(340.0, 120.0);
const BANNER_TURN: f64 = 8.0;
const BANNER_OVERLAP: f32 = 24.0;

#[derive(Clone, Copy, Default)]
struct Carousel {
    index: usize,
    since: f64,
}

pub(super) fn featured_banner(ui: &mut Ui, state: &State, out: &mut Vec<Action>) -> bool {
    let items = featured(&state.board);
    if items.is_empty() {
        return false;
    }
    let width = ui.available_width();
    let height = (width * 0.42).clamp(320.0, 560.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let id = response.id.with("carousel");
    let now = ui.input(|i| i.time);
    let mut carousel = ui.data(|d| d.get_temp::<Carousel>(id)).unwrap_or(Carousel {
        index: 0,
        since: now,
    });
    carousel.index %= items.len();
    if response.contains_pointer() || items.len() == 1 {
        carousel.since = now;
    } else if now - carousel.since >= BANNER_TURN {
        carousel.index = (carousel.index + 1) % items.len();
        carousel.since = now;
    }
    let item = items[carousel.index];
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &item.name));
    let mut open = response.clicked();
    let content = column_span(rect);
    if ui.is_rect_visible(rect) {
        if let Some(background) = &item.background {
            paint_cover(
                ui,
                background.as_str(),
                rect,
                CornerRadius::ZERO,
                theme::BACKDROP_TINT,
                0.25,
                true,
            );
        }
        gradient(
            ui,
            Rect::from_min_max(pos2(rect.min.x, rect.min.y + rect.height() * 0.3), rect.max),
            Color32::TRANSPARENT,
            theme::BG,
            false,
        );
        gradient(
            ui,
            Rect::from_min_max(
                rect.min,
                pos2(content.min + content.span() * 0.65, rect.max.y),
            ),
            theme::BG.gamma_multiply(0.9),
            Color32::TRANSPARENT,
            true,
        );
        let left = content.min;
        let text_width = (content.span() * 0.5).max(1.0);
        let label = t!("Details");
        let mut job = LayoutJob::default();
        append_icon(&mut job, Icon::Named("info-circle"), 16.0, theme::BG);
        job.append(
            &format!(" {label}"),
            0.0,
            TextFormat::simple(theme::strong(), theme::BG),
        );
        let galley = ui.painter().layout_job(job);
        let base = rect.max.y - BANNER_OVERLAP - theme::SECTION_GAP;
        let button =
            Rect::from_min_size(pos2(left, base - 36.0), vec2(galley.size().x + 32.0, 36.0));
        let details = ui
            .interact(button, response.id.with("details"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        details.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
        let fill = if details.hovered() {
            theme::TEXT
        } else {
            theme::TEXT_BRIGHT
        };
        let radius = CornerRadius::same(theme::RADIUS);
        let painter = ui.painter();
        painter.rect_filled(button, radius, fill);
        painter.galley(button.center() - galley.size() / 2.0, galley, theme::BG);
        open |= details.clicked();
        let mut bottom = button.min.y - 16.0;
        if let Some(description) = &item.description {
            let mut job = LayoutJob::simple(
                description.clone(),
                theme::reading(),
                theme::TEXT,
                text_width,
            );
            job.wrap.max_rows = 2;
            let galley = painter.layout_job(job);
            bottom -= galley.size().y;
            painter.galley(pos2(left, bottom), galley, theme::TEXT);
            bottom -= 10.0;
        }
        if let Some(mut facts) = banner_facts(item) {
            facts.wrap.max_width = text_width;
            facts.wrap.max_rows = 1;
            let galley = painter.layout_job(facts);
            bottom -= galley.size().y;
            painter.galley(pos2(left, bottom), galley, theme::TEXT);
            bottom -= 12.0;
        }
        if !banner_logo(ui, item, pos2(left, bottom)) {
            let mut job = LayoutJob::simple(
                item.name.clone(),
                FontId::new(40.0, theme::strong_family()),
                theme::TEXT_BRIGHT,
                text_width,
            );
            job.wrap.max_rows = 2;
            let galley = ui.painter().layout_job(job);
            let top = bottom - galley.size().y;
            ui.painter()
                .galley(pos2(left, top), galley, theme::TEXT_BRIGHT);
        }
        if items.len() > 1 {
            let dots = banner_dots(ui, &items, carousel.index, (content.max, base - 18.0), id);
            if let Some(picked) = dots {
                carousel = Carousel {
                    index: picked,
                    since: now,
                };
            }
        }
    }
    ui.data_mut(|d| d.insert_temp(id, carousel));
    if items.len() > 1 {
        let left = BANNER_TURN - (now - carousel.since);
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(left.max(0.1)));
    }
    if open {
        out.push(open_detail(item));
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.add_space(-BANNER_OVERLAP);
    true
}

fn banner_dots(
    ui: &Ui,
    items: &[&MetaPreview],
    current: usize,
    (right, center_y): (f32, f32),
    id: egui::Id,
) -> Option<usize> {
    const DOT: Vec2 = vec2(28.0, 4.0);
    const HIT: Vec2 = vec2(28.0, 20.0);
    const SPACING: f32 = 6.0;
    let count = items.len() as f32;
    let start = right - count * DOT.x - (count - 1.0) * SPACING;
    let mut picked = None;
    for (index, item) in items.iter().enumerate() {
        let x = start + index as f32 * (DOT.x + SPACING);
        let hit = Rect::from_min_size(pos2(x, center_y - HIT.y / 2.0), HIT);
        let dot = ui
            .interact(hit, id.with(index), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        dot.widget_info(|| WidgetInfo::selected(Role::Button, true, index == current, &item.name));
        let color = if index == current {
            theme::TEXT_BRIGHT
        } else if dot.hovered() {
            theme::TEXT
        } else {
            theme::TEXT_FAINT
        };
        ui.painter().rect_filled(
            Rect::from_center_size(hit.center(), DOT),
            CornerRadius::same(2),
            color,
        );
        if dot.clicked() {
            picked = Some(index);
        }
    }
    picked
}

fn banner_logo(ui: &Ui, item: &MetaPreview, bottom_left: egui::Pos2) -> bool {
    let Some(logo) = &item.logo else {
        return false;
    };
    crate::images::painted(ui.ctx(), logo.as_str());
    let image = egui::Image::new(logo.as_str())
        .texture_options(IMAGE_FILTER)
        .show_loading_spinner(false);
    let Some(size) = image
        .load_for_size(ui.ctx(), BANNER_LOGO)
        .ok()
        .and_then(|poll| poll.size())
        .filter(|size| size.x > 0.0 && size.y > 0.0)
    else {
        return false;
    };
    let scale = (BANNER_LOGO.x / size.x).min(BANNER_LOGO.y / size.y);
    let shown = size * scale;
    image.paint_at(
        ui,
        Rect::from_min_size(pos2(bottom_left.x, bottom_left.y - shown.y), shown),
    );
    true
}

fn banner_facts(item: &MetaPreview) -> Option<LayoutJob> {
    let format = TextFormat {
        font_id: theme::body(),
        color: theme::TEXT,
        valign: egui::Align::Center,
        ..TextFormat::default()
    };
    let mut job = LayoutJob::default();
    let separate = |job: &mut LayoutJob| {
        if !job.text.is_empty() {
            job.append("  ·  ", 0.0, format.clone());
        }
    };
    if let Some(year) = &item.release_info {
        job.append(year, 0.0, format.clone());
    }
    if let Some(rating) = &item.imdb_rating {
        separate(&mut job);
        append_icon(&mut job, Icon::Star, 14.0, theme::ACCENT);
        job.append(
            &format!(" {}", t!("{rating} IMDb", rating = rating.as_str())),
            0.0,
            format.clone(),
        );
    }
    if !item.genres.is_empty() {
        separate(&mut job);
        let genres: Vec<&str> = item.genres.iter().take(2).map(String::as_str).collect();
        job.append(&genres.join("  ·  "), 0.0, format.clone());
    }
    (!job.text.is_empty()).then_some(job)
}

pub(super) fn catalog_page(
    ui: &mut Ui,
    state: &State,
    view: &mut ViewState,
    out: &mut Vec<Action>,
) {
    let discover = &state.discover;
    let (back, _) = ui.allocate_exact_size(vec2(76.0, 30.0), Sense::hover());
    if icon_button(ui, back, Icon::ArrowLeft, &t!("Back")).clicked() {
        view.page = Page::Board;
    }
    ui.add_space(theme::GAP);
    let Some(target) = &discover.target else {
        return;
    };
    page_title(ui, &catalog_title(target), Some(&target.addon_name));
    if let Some((options, required)) = discover_genres(state) {
        ui.horizontal(|ui| {
            let all = t!("All genres");
            let current = discover.genre.as_deref().unwrap_or(&all);
            ComboBox::from_id_salt("genre")
                .icon(|ui, rect, visuals, _open| {
                    paint_icon(
                        ui.painter(),
                        Icon::ChevronDown,
                        rect.center(),
                        16.0,
                        visuals.fg_stroke.color,
                    );
                })
                .selected_text(current)
                .width(200.0)
                .height(420.0)
                .show_ui(ui, |ui| {
                    if !required
                        && ui
                            .selectable_label(discover.genre.is_none(), &*all)
                            .clicked()
                    {
                        out.push(Action::SetDiscoverGenre(None));
                    }
                    for option in options {
                        let selected = discover.genre.as_deref() == Some(option);
                        if ui.selectable_label(selected, option).clicked() && !selected {
                            out.push(Action::SetDiscoverGenre(Some(option.to_owned())));
                        }
                    }
                })
                .response
                .on_hover_cursor(egui::CursorIcon::PointingHand);
        });
        ui.add_space(theme::GAP);
    }
    if let Some(error) = &discover.error {
        ui.label(RichText::new(problem_text(error)).color(theme::DANGER));
    }
    let width = grid_card_width(ui.available_width());
    poster_grid(ui, |ui| {
        for item in &discover.items {
            if preview_card(ui, width, item).clicked() {
                out.push(open_detail(item));
            }
        }
    });
    ui.add_space(theme::GAP);
    let (end, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
    if discover.pending.is_some() && discover.items.is_empty() {
        loading_screen(ui);
    } else if discover.pending.is_some() {
        paint_spinner(ui, end.center(), 24.0, theme::TEXT_DIM);
    } else if discover.next_skip.is_some() && ui.is_rect_visible(end) {
        out.push(Action::LoadMoreDiscover);
    }
}

pub(super) fn search_page(ui: &mut Ui, state: &State, view: &mut ViewState, out: &mut Vec<Action>) {
    page_title(ui, &pt!("page-search", "Search"), None);
    let width = ui.available_width().min(640.0);
    let field = ui.add(
        TextEdit::singleline(&mut view.search_input)
            .id_salt("search")
            .hint_text(t!("Search movies and series"))
            .font(FontId::new(15.0, egui::FontFamily::Proportional))
            .margin(Margin {
                left: 34,
                right: 32,
                top: 7,
                bottom: 7,
            })
            .desired_width(width),
    );
    paint_icon(
        ui.painter(),
        Icon::Search,
        pos2(field.rect.min.x + 17.0, field.rect.center().y),
        16.0,
        if field.has_focus() {
            theme::ACCENT
        } else {
            theme::TEXT_DIM
        },
    );
    if field.has_focus() {
        ui.painter().rect_stroke(
            field.rect,
            CornerRadius::same(theme::RADIUS),
            Stroke::new(1.0, theme::ACCENT),
            StrokeKind::Inside,
        );
    }
    if view.focus_search {
        field.request_focus();
        view.focus_search = false;
    }
    let cleared = clear_button(ui, &field, &mut view.search_input);
    let now = ui.input(|i| i.time);
    if field.changed() {
        view.search_edited_at = Some(now);
    }
    let submitted = cleared || field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    let due = view
        .search_edited_at
        .is_some_and(|edited| now - edited >= SEARCH_DEBOUNCE);
    if submitted || (due && view.search_input.trim() != state.search_query) {
        view.search_edited_at = None;
        out.push(Action::Search(view.search_input.clone()));
    } else if due {
        view.search_edited_at = None;
    } else if let Some(edited) = view.search_edited_at {
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(SEARCH_DEBOUNCE - (now - edited)));
    }
    ui.add_space(theme::SECTION_GAP);
    if state.search_query.is_empty() {
        empty(
            ui,
            &t!("Results come from every installed addon that supports search."),
        );
        return;
    }
    if state.search.is_empty() {
        empty(ui, &t!("No installed addon supports search."));
    }
    for (index, row) in state.search.iter().enumerate() {
        catalog_row(ui, ("search", index), row, None, out);
    }
}

pub(super) fn library_page(ui: &mut Ui, state: &State, out: &mut Vec<Action>) {
    page_title(ui, &t!("Library"), None);
    let mut favorites: Vec<&LibraryItem> =
        state.library.iter().filter(|i| i.is_favorite()).collect();
    favorites.sort_by_key(|i| std::cmp::Reverse(i.favorited));
    let mut rest: Vec<&LibraryItem> = state.library.iter().filter(|i| i.was_played()).collect();
    rest.sort_by_key(|i| std::cmp::Reverse(i.updated_ms));
    if !favorites.is_empty() {
        section(ui, &t!("Favourites"), |ui| {
            ui.label(faint(&t!("Titles: {count}", count = favorites.len())));
        });
        library_grid(ui, "favorites", Shelf::Favorites, &favorites, out);
        ui.add_space(theme::SECTION_GAP);
    }
    section(ui, &t!("Recently played"), |ui| {
        if !rest.is_empty() {
            ui.label(faint(&t!("Titles: {count}", count = rest.len())));
        }
    });
    if rest.is_empty() {
        empty(ui, &t!("Anything you play shows up here."));
        return;
    }
    library_grid(ui, "recent", Shelf::Library, &rest, out);
}

fn library_grid(
    ui: &mut Ui,
    salt: &str,
    shelf: Shelf,
    items: &[&LibraryItem],
    out: &mut Vec<Action>,
) {
    let width = grid_card_width(ui.available_width());
    ui.push_id(salt, |ui| {
        poster_grid(ui, |ui| {
            for item in items {
                library_card(ui, width, item, shelf, out);
            }
        });
    });
}

pub(super) fn catalog_title(target: &CatalogTarget) -> Text {
    let content_type = &target.path.content_type;
    let kind = match content_type.as_str() {
        ContentType::MOVIE => t!("Movies"),
        ContentType::SERIES => t!("Series"),
        ContentType::CHANNEL => t!("Channels"),
        ContentType::TV => t!("TV"),
        other => other.to_owned().into(),
    };
    t!("{name} {kind}", name = target.name.as_str(), kind = kind)
}
