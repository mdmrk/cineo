use super::*;

#[test]
fn board_shows_rows_with_independent_failures_and_a_card_opens_the_detail() {
    let mut harness = harness(board_state(), ViewState::default());
    harness.get_by_label("Top Movies Movies");
    harness.get_by_label("Multi-genre Series");
    harness.get_by_label("HTTP status 500");
    harness.get_by_label("Second Example Film");
    harness.get_by_label("First Example Film").click();
    harness.run();
    let actions = &harness.state().2;
    assert!(
        matches!(
            actions.as_slice(),
            [Action::OpenDetail { id, preview: Some(_), .. }] if id == "tt0000001"
        ),
        "{actions:?}"
    );
}

#[test]
fn notices_are_shown_and_can_be_dismissed() {
    let mut state = State::default();
    update(
        &mut state,
        Action::PlaybackFailed("mpv was not found".into()),
    );
    let mut harness = harness(state, ViewState::default());
    harness.get_by_label("mpv was not found");
    harness.get_by_label("Dismiss").click();
    harness.run();
    assert_eq!(harness.state().2, vec![Action::DismissNotice]);
}

#[test]
fn the_clear_button_empties_the_search_and_searches_at_once() {
    let view = ViewState {
        page: Page::Search,
        ..ViewState::default()
    };
    let mut harness = harness(board_state(), view);
    assert!(
        harness.query_by_label("Clear").is_none(),
        "nothing to clear"
    );
    harness.state_mut().1.search_input = "example".into();
    harness.run();
    harness.get_by_label("Clear").click();
    harness.run();
    assert!(harness.state().1.search_input.is_empty());
    assert_eq!(harness.state().2, vec![Action::Search(String::new())]);
    assert!(harness.query_by_label("Clear").is_none());
}

#[test]
fn search_runs_once_typing_pauses() {
    let view = ViewState {
        page: Page::Search,
        ..ViewState::default()
    };
    let mut harness = Harness::builder()
        .with_size([1280.0, 900.0])
        .with_step_dt(0.1)
        .build_ui_state(
            |ui, (state, view, actions): &mut Ui| actions.extend(show(ui, state, view)),
            (board_state(), view, Vec::new()),
        );
    harness
        .get_by_role(eframe::egui::accesskit::Role::TextInput)
        .focus();
    harness.step();
    harness
        .get_by_role(eframe::egui::accesskit::Role::TextInput)
        .type_text("example");
    harness.step();
    assert!(harness.state().2.is_empty(), "no search while typing");
    for _ in 0..10 {
        harness.step();
    }
    assert_eq!(harness.state().2, vec![Action::Search("example".into())]);
}

#[test]
fn ctrl_f_opens_search_from_anywhere() {
    let mut harness = harness(board_state(), ViewState::default());
    harness.key_press_modifiers(Modifiers::COMMAND, Key::F);
    harness.run();
    assert_eq!(harness.state().1.page, Page::Search);
    assert!(harness.state().2.is_empty(), "{:?}", harness.state().2);
}

#[test]
fn escape_leaves_the_detail_page() {
    let mut harness = harness(detail_state(), ViewState::default());
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(harness.state().2, vec![Action::CloseDetail]);
}

#[test]
fn sidebar_switches_pages_and_leaves_the_detail_page() {
    let mut harness = harness(detail_state(), ViewState::default());
    harness.get_by_label("Library").click();
    harness.run();
    assert_eq!(harness.state().1.page, Page::Library);
    assert_eq!(harness.state().2, vec![Action::CloseDetail]);
}

#[test]
fn the_catalog_page_shows_one_catalog_and_goes_back_home() {
    let mut state = board_state();
    let target = cineo_core::app::board_targets(&state.addons)
        .into_iter()
        .next()
        .unwrap();
    update(
        &mut state,
        Action::OpenDiscover {
            addon: target.addon,
            path: target.path,
        },
    );
    let view = ViewState {
        page: Page::Catalog,
        ..ViewState::default()
    };
    let mut harness = harness(state, view);
    harness.get_by_label("Top Movies Movies");
    assert!(harness.query_by_label("Multi-genre Series").is_none());
    harness.get_by_label("Back").click();
    harness.run_steps(2);
    assert_eq!(harness.state().1.page, Page::Board);
    harness.state_mut().1.page = Page::Catalog;
    harness.run_steps(2);
    harness.key_press(Key::Escape);
    harness.run_steps(2);
    assert_eq!(harness.state().1.page, Page::Board);
}

#[test]
fn see_all_opens_the_row_as_a_catalog_page() {
    let mut harness = harness(board_state(), ViewState::default());
    harness.get_all_by_label("See all").next().unwrap().click();
    harness.run();
    assert_eq!(harness.state().1.page, Page::Catalog);
    let actions = &harness.state().2;
    assert!(
        matches!(actions.as_slice(), [Action::OpenDiscover { path, .. }] if path.id == "top"),
        "{actions:?}"
    );
}

#[test]
fn a_newer_release_shows_in_the_sidebar_and_opens_its_page() {
    let mut state = State::default();
    update(&mut state, Action::RestoreSettings(Settings::default()));
    let mut before = harness(state.clone(), ViewState::default());
    before.run();
    assert!(before.query_by_label_contains("available").is_none());

    update(
        &mut state,
        Action::LatestReleaseLoaded(Ok(semver::Version::new(999, 0, 0))),
    );
    let mut harness = harness(state, ViewState::default());
    harness.run();
    harness.get_by_label("v999.0.0 available").click();
    harness.step();
    let opened: Vec<_> = harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|command| match command {
            eframe::egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        opened,
        ["https://github.com/mdmrk/cineo/releases/tag/v999.0.0"]
    );
}

fn self_updating(progress: cineo_core::app::UpdateProgress) -> State {
    let mut state = State {
        self_update: Some(cineo_core::app::UpdateTarget::Windows),
        ..State::default()
    };
    update(&mut state, Action::RestoreSettings(Settings::default()));
    update(
        &mut state,
        Action::LatestReleaseLoaded(Ok(semver::Version::new(999, 0, 0))),
    );
    state.update_progress = progress;
    state
}

#[test]
fn a_copy_that_updates_itself_offers_to_install_the_update() {
    use cineo_core::app::UpdateProgress;
    let mut harness = harness(self_updating(UpdateProgress::Idle), ViewState::default());
    harness.run();
    assert!(harness.query_by_label("v999.0.0 available").is_none());
    harness.get_by_label("Update to v999.0.0").click();
    harness.run();
    assert_eq!(harness.state().2, [Action::InstallUpdate]);
}

#[test]
fn an_update_shows_its_download_and_then_asks_for_a_restart() {
    use cineo_core::app::UpdateProgress;
    for (total, label) in [
        (None, "Downloading v999.0.0…"),
        (Some(50), "Downloading v999.0.0… 42%"),
    ] {
        let mut downloading = harness(
            self_updating(UpdateProgress::Downloading {
                received: 21,
                total,
            }),
            ViewState::default(),
        );
        downloading.run();
        downloading.get_by_label(label).click();
        downloading.run();
        assert!(downloading.state().2.is_empty());
    }

    let mut extracting = harness(
        self_updating(UpdateProgress::Extracting),
        ViewState::default(),
    );
    extracting.run();
    extracting.get_by_label("Extracting v999.0.0…").click();
    extracting.run();
    assert!(extracting.state().2.is_empty());

    let mut ready = harness(self_updating(UpdateProgress::Ready), ViewState::default());
    ready.run();
    ready.get_by_label("Restart to update").click();
    ready.run();
    assert_eq!(ready.state().2, [Action::RestartToUpdate]);
}

#[test]
fn a_failed_update_can_be_tried_again() {
    use cineo_core::app::{UpdateFailure, UpdateProgress};
    let mut harness = harness(
        self_updating(UpdateProgress::Failed(UpdateFailure::Signature)),
        ViewState::default(),
    );
    harness.run();
    harness.get_by_label("Update failed, try again").click();
    harness.run();
    assert_eq!(harness.state().2, [Action::InstallUpdate]);
}

#[test]
fn sidebar_items_do_not_overlap_in_the_smallest_window() {
    use cineo_core::app::UpdateProgress;
    let mut state = self_updating(UpdateProgress::Downloading {
        received: 21,
        total: Some(50),
    });
    state
        .addons_loading
        .push(TransportUrl::parse(BASIC).unwrap());
    let mut harness = Harness::builder().with_size([400.0, 250.0]).build_ui_state(
        |ui, (state, view, actions): &mut Ui| actions.extend(show(ui, state, view)),
        (state, ViewState::default(), Vec::new()),
    );
    harness.run_steps(4);
    let rects: Vec<_> = ["Home", "Search", "Library", "Addons", "Settings"]
        .into_iter()
        .map(|label| harness.get_by_role_and_label(Role::Button, label).rect())
        .collect();
    let rects: Vec<_> = rects
        .into_iter()
        .chain(
            ["Sync: Off", "Remote control: Off"]
                .map(|label| harness.get_by_role_and_label(Role::Button, label).rect()),
        )
        .collect();
    for (i, a) in rects.iter().enumerate() {
        for b in &rects[i + 1..] {
            assert!(
                !a.shrink(0.5).intersects(b.shrink(0.5)),
                "{a:?} overlaps {b:?}"
            );
        }
    }
}

#[test]
fn row_arrows_show_centered_on_a_row_scrolled_into_view() {
    let mut state = board_state();
    let Loadable::Ready(items) = &mut state.board[0].items else {
        panic!("the first row is loaded");
    };
    let base = items[0].clone();
    *items = (0..30)
        .map(|i| MetaPreview {
            id: format!("tt{i}"),
            name: format!("Film {i}"),
            background: Some("https://img.example/b.jpg".parse().unwrap()),
            ..base.clone()
        })
        .collect();
    let mut harness = Harness::builder()
        .with_size([1280.0, 500.0])
        .build_ui_state(
            |ui, (state, view, actions): &mut Ui| actions.extend(show(ui, state, view)),
            (state, ViewState::default(), Vec::new()),
        );
    harness.run_steps(3);
    harness.hover_at(pos2(1100.0, 30.0));
    harness.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        source: MouseWheelSource::Wheel,
        delta: vec2(0.0, -400.0),
        modifiers: Modifiers::NONE,
        phase: TouchPhase::Move,
    });
    harness.run_steps(20);
    let card = harness.get_by_label("Film 3").rect();
    assert!(card.max.y < 500.0, "{card:?}");
    harness.hover_at(pos2(card.center().x, card.center().y));
    harness.run_steps(3);
    let arrow = harness.get_by_label("Scroll right").rect();
    assert!(
        (arrow.center().y - card.center().y).abs() < 1.0,
        "{arrow:?} {card:?}"
    );
}
