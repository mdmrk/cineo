use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn changed_settings_reach_the_player_and_survive_a_restart_until_reset() {
    let server = MockServer::start().await;
    let manifest = movie_addon(&server).await;
    let dir = local_data_dir();

    tokio::task::block_in_place(|| {
        let players = Arc::new(FakePlayers::default());
        let (cineo, views) = start_with(dir.path(), &players);
        let first = wait_for(&views, |_| true);
        assert!(first.settings.hardware_decoding);
        assert_eq!(first.settings.seek_steps_s, [5, 10, 15, 30]);
        assert!(first.settings.languages.iter().any(|c| c == "spa"));
        cineo.install_addon(manifest);
        wait_for(&views, |v| v.addons.len() == 1);
        for change in [
            SettingChange::HardwareDecoding { on: false },
            SettingChange::SeekStep { seconds: 30 },
            SettingChange::AudioLanguage {
                code: Some("spa".into()),
            },
            SettingChange::SubtitleLanguage {
                code: Some("eng".into()),
            },
            SettingChange::SeekStep { seconds: 7 },
            SettingChange::AudioLanguage {
                code: Some("klingon".into()),
            },
            SettingChange::SecondaryAudioLanguage {
                code: Some("fre".into()),
            },
        ] {
            cineo.change_setting(change);
        }
        wait_for(&views, |v| v.settings.secondary_audio_language.is_some());
        cineo.open_detail("movie".into(), "tt0000001".into());
        wait_for(&views, streams_ready);
        cineo.play(0, 0);
        let playing = wait_for(&views, |v| v.playback.is_some());
        assert_eq!(playing.playback.unwrap().seek_step_s, 30);
        let request = players.requests.lock().unwrap()[0].clone();
        assert!(!request.settings.hardware_decoding);
        assert_eq!(
            request.settings.audio_language.map(|l| l.code()),
            Some("spa")
        );
        assert_eq!(
            request.settings.subtitle_language.map(|l| l.code()),
            Some("eng")
        );
        drop(cineo);

        let (cineo, views) = start(dir.path());
        let restored = wait_for(&views, |_| true).settings;
        assert!(!restored.hardware_decoding);
        assert_eq!(restored.seek_step_s, 30);
        assert_eq!(restored.audio_language.as_deref(), Some("spa"));
        assert_eq!(restored.subtitle_language.as_deref(), Some("eng"));
        assert!(restored.allow_private_network);
        cineo.change_setting(SettingChange::AudioLanguage { code: None });
        wait_for(&views, |v| v.settings.audio_language.is_none());
        cineo.reset_settings();
        let reset = wait_for(&views, |v| v.settings.hardware_decoding).settings;
        assert_eq!(reset.seek_step_s, 10);
        assert_eq!(reset.subtitle_language, None);
        assert!(!reset.allow_private_network);
        drop(cineo);
    });

    let saved = Store::open_in(dir.path()).unwrap().settings().unwrap();
    assert_eq!(
        saved,
        Settings {
            torrent_storage: TorrentStorage::Disk2048,
            ..Settings::default()
        }
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn saved_settings_android_hides_are_assumed_unless_they_sync() {
    let server = MockServer::start().await;
    let manifest = movie_addon(&server).await;
    let dir = local_data_dir();
    let mut store = Store::open_in(dir.path()).unwrap();
    store
        .save_settings(&Settings {
            torrent_storage: TorrentStorage::Ram2048,
            download_limit: DownloadLimit::M1,
            upload_limit: UploadLimit::K100,
            peer_limit: PeerLimit::P50,
            torrent_dht: false,
            torrent_port: TorrentPort::new(50000),
            subtitle_position: SubtitlePosition::new(10),
            torrent_upload: false,
            subtitle_font: SubtitleFont::Serif,
            hide_controls: HideControls::Long,
            ..store.settings().unwrap()
        })
        .unwrap();
    drop(store);

    tokio::task::block_in_place(|| {
        let players = Arc::new(FakePlayers::default());
        let (cineo, views) = start_with(dir.path(), &players);
        cineo.install_addon(manifest);
        wait_for(&views, |v| v.addons.len() == 1);
        cineo.open_detail("movie".into(), "tt0000001".into());
        wait_for(&views, streams_ready);
        cineo.play(0, 0);
        wait_for(&views, |v| v.playback.is_some());
        let request = players.requests.lock().unwrap()[0].clone();
        assert_eq!(
            request.settings,
            Settings {
                allow_private_network: true,
                check_for_updates: false,
                torrent_upload: false,
                subtitle_font: SubtitleFont::Serif,
                hide_controls: HideControls::Long,
                ..Settings::default()
            }
        );
    });
}

#[tokio::test(flavor = "multi_thread")]
async fn subtitle_torrent_and_player_settings_change_by_key_and_reach_the_player() {
    let server = MockServer::start().await;
    let manifest = movie_addon(&server).await;
    let dir = local_data_dir();

    tokio::task::block_in_place(|| {
        let players = Arc::new(FakePlayers::default());
        let (cineo, views) = start_with(dir.path(), &players);
        let first = wait_for(&views, |_| true).settings;
        assert_eq!(first.subtitle_color.key, "subtitle_color");
        assert_eq!(first.subtitle_color.value, "white");
        assert_eq!(
            first.subtitle_color.options,
            ["white", "yellow", "cyan", "green"]
        );
        assert_eq!(
            (first.subtitle_size.min, first.subtitle_size.max),
            (50, 200)
        );
        let checks = first.check_for_updates.unwrap();
        assert_eq!(checks.key, "check_for_updates");
        assert!(!checks.on);
        assert!(first.torrent_upload.on);
        cineo.install_addon(manifest);
        wait_for(&views, |v| v.addons.len() == 1);
        let value = |key: &str, value: &str| SettingChange::Value {
            key: key.into(),
            value: value.into(),
        };
        for change in [
            value("subtitle_color", "yellow"),
            value("subtitle_size", "150"),
            value("torrent_upload", "false"),
            value("subtitle_color", "plaid"),
            value("no_such_setting", "1"),
            SettingChange::SecondaryAudioLanguage {
                code: Some("eng".into()),
            },
            SettingChange::SecondarySubtitleLanguage {
                code: Some("fre".into()),
            },
        ] {
            cineo.change_setting(change);
        }
        let changed =
            wait_for(&views, |v| v.settings.secondary_subtitle_language.is_some()).settings;
        assert_eq!(changed.subtitle_color.value, "yellow");
        assert_eq!(changed.subtitle_size.value, 150);
        assert!(!changed.torrent_upload.on);
        assert_eq!(changed.secondary_audio_language.as_deref(), Some("eng"));
        cineo.open_detail("movie".into(), "tt0000001".into());
        wait_for(&views, streams_ready);
        cineo.play(0, 0);
        wait_for(&views, |v| v.playback.is_some());
        let request = players.requests.lock().unwrap()[0].clone();
        assert_eq!(request.settings.subtitle_color, SubtitleColor::Yellow);
        assert_eq!(request.settings.subtitle_size.get(), 150);
        assert!(!request.settings.torrent_upload);
        assert_eq!(
            request
                .settings
                .audio_languages()
                .map(|l| l.code())
                .collect::<Vec<_>>(),
            ["eng"]
        );
        drop(cineo);

        let (_cineo, views) = start(dir.path());
        let restored = wait_for(&views, |_| true).settings;
        assert_eq!(restored.subtitle_color.value, "yellow");
        assert_eq!(restored.secondary_subtitle_language.as_deref(), Some("fre"));
    });
}

#[tokio::test(flavor = "multi_thread")]
async fn the_play_feature_alone_hides_the_update_switch() {
    let dir = local_data_dir();
    tokio::task::block_in_place(|| {
        let (_cineo, views) = start(dir.path());
        let settings = wait_for(&views, |_| true).settings;
        assert_eq!(settings.check_for_updates.is_none(), cfg!(feature = "play"));
    });
}
