#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers panic on purpose"
)]

use cineo_core::app::{Action, HideControls, Language, SeekStep, Setting, Settings, ShortSeekStep};
use cineo_desktop::player::{Controls, NextUp, Playback, show};
use cineo_player::embedded::{PlayerCommand, Status, Track, TrackKind};
use cineo_player::subtitles::AddonSubtitle;
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, ViewportId, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

type Screen = (
    Status,
    Controls,
    Vec<PlayerCommand>,
    Vec<AddonSubtitle>,
    Settings,
);

fn track(id: i64, kind: TrackKind, lang: &str, selected: bool) -> Track {
    Track {
        id,
        kind,
        title: None,
        lang: Some(lang.into()),
        selected,
        external_file: None,
        codec: None,
    }
}

fn status() -> Status {
    Status {
        loaded: true,
        position_s: 75.0,
        duration_s: 600.0,
        paused: true,
        volume: 80.0,
        tracks: [
            track(1, TrackKind::Video, "", true),
            track(1, TrackKind::Audio, "eng", true),
            track(2, TrackKind::Audio, "spa", false),
            track(1, TrackKind::Subtitle, "fra", false),
        ]
        .into(),
        ..Status::default()
    }
}

fn harness(status: Status) -> Harness<'static, Screen> {
    harness_with(status, Vec::new())
}

fn harness_with(status: Status, addon: Vec<AddonSubtitle>) -> Harness<'static, Screen> {
    harness_full(status, addon, Settings::default())
}

fn harness_full(
    status: Status,
    addon: Vec<AddonSubtitle>,
    settings: Settings,
) -> Harness<'static, Screen> {
    let mut harness = Harness::builder()
        .with_size([1280.0, 720.0])
        .build_ui_state(
            |ui, (status, controls, out, addon, settings): &mut Screen| {
                let rect = ui.max_rect();
                let playback = Playback {
                    status,
                    title: "A Film",
                    logo: None,
                    background: None,
                    addon_subtitles: addon,
                    next: None,
                    torrent: None,
                    settings,
                };
                out.extend(show(ui, rect, &playback, controls));
            },
            (status, Controls::default(), Vec::new(), addon, settings),
        );
    harness.run_steps(2);
    harness
}

#[test]
fn paused_playback_shows_title_time_and_play() {
    let harness = harness(status());
    harness.get_by_label("A Film");
    harness.get_by_label("1:15 / 10:00");
    harness.get_by_label("Play");
}

#[test]
fn buttons_send_typed_commands() {
    let mut harness = harness(status());
    harness.get_by_label("Play").click();
    harness.run();
    harness.get_by_label("Seek forward 10 seconds").click();
    harness.run();
    harness.get_by_label("Mute").click();
    harness.run();
    harness.get_by_label("Back").click();
    harness.run();
    assert_eq!(
        harness.state().2,
        vec![
            PlayerCommand::TogglePause,
            PlayerCommand::SeekBy(10.0),
            PlayerCommand::ToggleMute,
            PlayerCommand::Stop,
        ]
    );
}

fn next_harness(next: bool, auto: bool) -> Harness<'static, (Status, Controls, Settings)> {
    let mut harness = Harness::builder()
        .with_size([1280.0, 720.0])
        .build_ui_state(
            move |ui, (status, controls, settings): &mut (Status, Controls, Settings)| {
                let rect = ui.max_rect();
                let playback = Playback {
                    status,
                    title: "A Show",
                    logo: None,
                    background: None,
                    addon_subtitles: &[],
                    next: next.then_some(NextUp {
                        title: "Episode 2",
                        image: None,
                        background: None,
                        auto,
                    }),
                    torrent: None,
                    settings,
                };
                let _ = show(ui, rect, &playback, controls);
            },
            (status(), Controls::default(), Settings::default()),
        );
    harness.run_steps(2);
    harness
}

#[test]
fn the_next_button_shows_only_when_something_plays_next() {
    let harness = next_harness(false, false);
    harness.get_by_label("Play");
    assert!(harness.query_by_label("Next episode").is_none());

    let mut harness = next_harness(true, false);
    harness.get_by_label("Next episode").click();
    harness.run();
    assert!(
        harness.state_mut().1.take_next(),
        "the next episode is asked for"
    );
}

#[test]
fn the_next_episode_card_plays_it_on_its_own_only_when_asked_to() {
    for auto in [true, false] {
        let mut harness = next_harness(true, auto);
        harness.state_mut().0.position_s = 570.0;
        harness.run();
        harness.state_mut().0.position_s = 581.0;
        harness.run();
        assert_eq!(harness.state_mut().1.take_next(), auto, "auto {auto}");
    }
}

#[test]
fn track_menus_list_tracks_and_select_one() {
    let mut harness = harness(status());
    harness.get_by_label("Subtitles").click();
    harness.run();
    harness.get_by_label("Off");
    harness.get_by_label("fra").click();
    harness.run();
    assert!(
        harness.query_by_label("Off").is_none(),
        "the menu closes after a choice"
    );

    harness.get_by_label("Audio").click();
    harness.run();
    harness.get_by_label("eng");
    harness.get_by_label("spa").click();
    harness.run();
    assert_eq!(
        harness.state().2,
        vec![
            PlayerCommand::SetSubtitle(Some(1)),
            PlayerCommand::SetAudio(Some(2))
        ]
    );
}

#[test]
fn the_subtitles_menu_changes_the_style_and_the_delay() {
    let mut harness = harness(status());
    harness.get_by_label("Subtitles").click();
    harness.run();
    assert!(harness.query_by_label("Bold").is_none());
    harness.get_by_label("Style and delay").hover();
    harness.run();
    harness.get_by_label("Bold").click();
    harness.run();
    for label in [
        "Subtitles 1 s later",
        "Subtitles 0.1 s later",
        "Subtitles 0.1 s earlier",
        "Subtitles 0.1 s earlier",
    ] {
        harness.get_by_label(label).click();
        harness.run();
    }
    harness.get_by_label("Subtitle delay +0.9 s, reset").click();
    harness.run();
    harness.get_by_label("Off");
    assert_eq!(
        harness.state_mut().1.take_settings(),
        [Action::ChangeSetting(Setting::SubtitleBold(true))]
    );
    assert_eq!(
        harness.state().2,
        [
            PlayerCommand::SetSubtitleDelay(1.0),
            PlayerCommand::SetSubtitleDelay(1.1),
            PlayerCommand::SetSubtitleDelay(1.0),
            PlayerCommand::SetSubtitleDelay(0.9),
            PlayerCommand::SetSubtitleDelay(0.0),
        ]
    );
}

#[test]
fn the_speed_menu_and_brackets_change_the_playback_speed() {
    let mut harness = harness(status());
    harness.get_by_label("Playback speed").click();
    harness.run();
    harness.get_by_label("Normal");
    harness.get_by_label("1.5×").click();
    harness.run();
    assert!(
        harness.query_by_label("Normal").is_none(),
        "the menu closes after a choice"
    );
    for key in [
        Key::CloseBracket,
        Key::OpenBracket,
        Key::OpenBracket,
        Key::Backspace,
        Key::Backspace,
    ] {
        harness.key_press(key);
        harness.run();
    }
    harness.get_by_label("Playback speed").click();
    harness.run();
    harness.get_by_label("0.5×").click();
    harness.run();
    assert_eq!(
        harness.state().2,
        vec![
            PlayerCommand::SetSpeed(1.5),
            PlayerCommand::SetSpeed(1.75),
            PlayerCommand::SetSpeed(1.5),
            PlayerCommand::SetSpeed(1.25),
            PlayerCommand::SetSpeed(1.0),
            PlayerCommand::SetSpeed(0.5),
        ]
    );
}

#[test]
fn keys_control_playback_and_escape_leaves() {
    let mut harness = harness(status());
    for key in [
        Key::Space,
        Key::ArrowLeft,
        Key::ArrowUp,
        Key::M,
        Key::Escape,
    ] {
        harness.key_press(key);
        harness.run();
    }
    assert_eq!(
        harness.state().2,
        vec![
            PlayerCommand::TogglePause,
            PlayerCommand::SeekBy(-10.0),
            PlayerCommand::SetVolume(85.0),
            PlayerCommand::ToggleMute,
            PlayerCommand::Stop,
        ]
    );
}

fn subtitles(selected: Option<i64>) -> Status {
    let tracks: Vec<Track> = [(1, "fra"), (2, "spa"), (3, "eng")]
        .into_iter()
        .map(|(id, lang)| track(id, TrackKind::Subtitle, lang, selected == Some(id)))
        .chain([track(1, TrackKind::Audio, "eng", true)])
        .collect();
    Status {
        tracks: tracks.into(),
        ..status()
    }
}

#[test]
fn c_turns_the_shown_subtitle_off_and_the_same_one_back_on() {
    let mut harness = harness(subtitles(Some(2)));
    harness.key_press(Key::C);
    harness.run();
    harness.state_mut().0 = subtitles(None);
    harness.run();
    harness.key_press(Key::C);
    harness.run();
    assert_eq!(
        harness.state().2,
        vec![
            PlayerCommand::SetSubtitle(None),
            PlayerCommand::SetSubtitle(Some(2)),
        ]
    );
}

#[test]
fn c_without_a_previous_subtitle_picks_the_preferred_language() {
    let settings = Settings {
        subtitle_language: Language::from_code("eng"),
        ..Settings::default()
    };
    let mut harness = harness_full(subtitles(None), Vec::new(), settings);
    harness.key_press(Key::C);
    harness.run();
    assert_eq!(harness.state().2, vec![PlayerCommand::SetSubtitle(Some(3))]);
}

#[test]
fn c_without_a_preferred_language_picks_the_first_subtitle() {
    let mut harness = harness(subtitles(None));
    harness.key_press(Key::C);
    harness.run();
    assert_eq!(harness.state().2, vec![PlayerCommand::SetSubtitle(Some(1))]);
}

#[test]
fn c_without_subtitles_sends_nothing() {
    let mut harness = harness(Status {
        tracks: [track(1, TrackKind::Audio, "eng", true)].into(),
        ..status()
    });
    harness.key_press(Key::C);
    harness.run();
    assert!(harness.state().2.is_empty());
}

#[test]
fn controls_hide_while_playing_and_stay_while_paused() {
    let mut playing = status();
    playing.paused = false;
    let mut harness = harness(playing);
    harness.get_by_label("Pause");
    harness.run_steps(16);
    assert!(
        harness.query_by_label("Pause").is_none(),
        "hidden while playing"
    );

    let mut harness = self::harness(status());
    harness.run_steps(16);
    harness.get_by_label("Play");
}

#[test]
fn before_the_file_loads_back_is_available_and_stops() {
    let mut harness = harness(Status::default());
    harness.get_by_label("A Film");
    assert!(
        harness.query_by_label("Pause").is_none(),
        "no playback controls yet"
    );
    harness.get_by_label("Back").click();
    harness.run_steps(1);
    assert_eq!(harness.state().2, vec![PlayerCommand::Stop]);
}

#[test]
fn addon_subtitles_are_listed_and_requested() {
    let mut status = status();
    status.tracks = status
        .tracks
        .iter()
        .cloned()
        .chain([Track {
            external_file: Some("/cache/subtitles/1".into()),
            codec: None,
            ..track(2, TrackKind::Subtitle, "spa", false)
        }])
        .collect();
    let addon = vec![
        AddonSubtitle {
            url: "https://subs.example/en.srt".parse().unwrap(),
            lang: "eng".into(),
            label: None,
            addon_name: "Subs Fixture".into(),
            selected: false,
        },
        AddonSubtitle {
            url: "https://subs.example/es.srt".parse().unwrap(),
            lang: "spa".into(),
            label: Some("Latino".into()),
            addon_name: "Subs Fixture".into(),
            selected: true,
        },
    ];
    let mut harness = harness_with(status, addon);
    harness.get_by_label("Subtitles").click();
    harness.run();
    harness.get_by_label("fra");
    harness.get_by_label("spa · Latino");
    assert!(
        harness.query_by_label("spa").is_none(),
        "loaded addon files are listed once, as addon entries"
    );
    harness.get_by_label("eng · Subs Fixture").click();
    harness.run();
    assert_eq!(
        harness
            .state_mut()
            .1
            .take_addon_subtitle()
            .map(String::from),
        Some("https://subs.example/en.srt".to_owned())
    );
    assert!(
        harness.state().2.is_empty(),
        "no mpv command until the file is fetched"
    );
    assert!(harness.query_by_label("Off").is_none(), "the menu closes");
}

#[test]
fn seek_steps_come_from_settings() {
    let settings = Settings {
        seek_step: SeekStep::S30,
        short_seek_step: ShortSeekStep::S1,
        ..Settings::default()
    };
    let mut harness = harness_full(status(), Vec::new(), settings);
    harness.key_press(Key::ArrowRight);
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, Key::ArrowLeft);
    harness.run();
    harness.get_by_label("Seek back 30 seconds").click();
    harness.run();
    assert_eq!(
        harness.state().2,
        vec![
            PlayerCommand::SeekBy(30.0),
            PlayerCommand::SeekBy(-1.0),
            PlayerCommand::SeekBy(-30.0),
        ]
    );
}

#[test]
fn escape_in_fullscreen_can_leave_the_player_at_once() {
    for (leaves_fullscreen, expected) in [(true, vec![]), (false, vec![PlayerCommand::Stop])] {
        let settings = Settings {
            escape_leaves_fullscreen: leaves_fullscreen,
            ..Settings::default()
        };
        let mut harness = harness_full(status(), Vec::new(), settings);
        harness
            .input_mut()
            .viewports
            .entry(ViewportId::ROOT)
            .or_default()
            .fullscreen = Some(true);
        harness.key_press(Key::Escape);
        harness.run();
        assert_eq!(harness.state().2, expected, "{leaves_fullscreen}");
    }
}

#[test]
fn controls_stay_longer_with_a_longer_hide_delay() {
    let mut playing = status();
    playing.paused = false;
    let settings = Settings {
        hide_controls: HideControls::Long,
        ..Settings::default()
    };
    let mut harness = harness_full(playing, Vec::new(), settings);
    harness.run_steps(16);
    harness.get_by_label("Pause");
}

#[test]
fn a_click_on_the_seek_bar_holds_the_new_time_until_the_player_catches_up() {
    let mut harness = harness(status());
    harness.get_by_label("Position").click();
    harness.run();
    assert_eq!(harness.state().2, vec![PlayerCommand::SeekTo(300.0)]);
    harness.get_by_label("5:00 / 10:00");

    harness.state_mut().0.position_s = 300.2;
    harness.run();
    harness.get_by_label("5:00 / 10:00");

    harness.state_mut().0.position_s = 75.0;
    harness.run();
    harness.get_by_label("1:15 / 10:00");
}

#[test]
fn a_volume_click_holds_the_new_level_until_the_player_reports_it() {
    let mut harness = harness(status());
    harness.get_by_label("Volume").click();
    harness.run();
    assert_eq!(harness.state().2, vec![PlayerCommand::SetVolume(50.0)]);
    let level = |harness: &Harness<'_, Screen>| {
        harness
            .get_by_label("Volume")
            .accesskit_node()
            .numeric_value()
    };
    assert_eq!(level(&harness), Some(50.0));
}

#[test]
fn click_on_video_while_moving_toggles_pause() {
    let mut harness = harness(status());
    let pointer = |pos: Pos2, pressed: bool| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let (start, end) = (pos2(600.0, 300.0), pos2(660.0, 340.0));
    harness.event(Event::PointerMoved(start));
    harness.run();
    harness.event(pointer(start, true));
    harness.run();
    harness.event(Event::PointerMoved(end));
    harness.run();
    harness.event(pointer(end, false));
    harness.run();
    assert_eq!(harness.state().2, vec![PlayerCommand::TogglePause]);
}

#[test]
fn the_title_stops_and_asks_for_the_details() {
    let mut harness = harness(status());
    assert!(!harness.state_mut().1.take_details());
    harness.get_by_label("A Film").click();
    harness.run();
    assert_eq!(harness.state().2, vec![PlayerCommand::Stop]);
    assert!(harness.state_mut().1.take_details());
    assert!(!harness.state_mut().1.take_details());
}

#[test]
fn a_button_clicked_while_the_pointer_moves_still_acts() {
    let mut harness = harness(status());
    let mute = harness.get_by_label("Mute").rect().center();
    let pointer = |pos: Pos2, pressed: bool| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let (start, end) = (mute - egui::vec2(8.0, 6.0), mute + egui::vec2(8.0, 6.0));
    harness.event(Event::PointerMoved(start));
    harness.run();
    harness.event(pointer(start, true));
    harness.run();
    harness.event(Event::PointerMoved(end));
    harness.run();
    harness.event(pointer(end, false));
    harness.run();
    assert_eq!(harness.state().2, vec![PlayerCommand::ToggleMute]);
}
