use std::path::Path;
use std::path::PathBuf;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use cineo_core::addon::TransportUrl;
use cineo_core::app::{
    Action, Effect, Language, Notice, Resolution, Route, SeekStep, Setting, Settings, State,
    StreamSort, SubtitleGroup, parse_link,
};
use cineo_core::remote::{Command, Computer, Peer, computer_name, parse_address};
use cineo_core::sync::{Pairing, SyncKey};
use cineo_net::remote::{RemoteClient, parse_remote_code};
use cineo_net::sync::{CodeError, new_device, new_key, parse_code, parse_server};
use cineo_net::{AddonClient, MAX_IMAGE_BYTES, NetPolicy};
use cineo_player::embedded::{PlayerCommand, Status, TrackKind};
use cineo_player::plain_text;
use cineo_player::subtitles::{AddonSubtitle, AutoPick, SubtitleFiles, auto_pick};
use cineo_store::Store;
use cineo_stream::{EngineOptions, Torrents};
use tokio::runtime::{Handle, Runtime};
use tracing::{error, warn};
use url::Url;

use crate::device::{Device, assume_hidden};
use crate::player::{Mpv, Playback, Players};
use crate::view::{
    AppView, ArtView, ComputerChoiceView, RemoteCommandView, RemoteFailure, RemoteInputError,
    RemoteLinkView, RemoteStatusView, StreamFilterView, SyncLinkView,
};

mod worker;

#[uniffi::export(foreign)]
pub trait StateListener: Send + Sync + std::fmt::Debug {
    fn changed(&self, view: AppView);
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum StartError {
    #[error("cannot start the async runtime: {reason}")]
    Runtime { reason: String },
    #[error("cannot open the database: {reason}")]
    Store { reason: String },
    #[error("cannot create the HTTP client: {reason}")]
    Http { reason: String },
    #[error("cannot start a thread: {reason}")]
    Thread { reason: String },
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum ImageError {
    #[error("invalid image URL: {reason}")]
    InvalidUrl { reason: String },
    #[error("image request failed: {reason}")]
    Fetch { reason: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum SyncInputError {
    #[error("a sync code has 32 letters and digits")]
    CodeLength,
    #[error("the sync code has a typo")]
    CodeTypo,
    #[error("this is not a sync code")]
    NotACode,
    #[error("the sync server must use https")]
    Server,
    #[error("no random sync key")]
    Random,
}

impl From<CodeError> for SyncInputError {
    fn from(err: CodeError) -> Self {
        match err {
            CodeError::Length => Self::CodeLength,
            CodeError::Typo => Self::CodeTypo,
            _ => Self::NotACode,
        }
    }
}

const SYNC_WAKE: Duration = Duration::from_secs(15);

fn wall_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

fn random_key() -> Result<SyncKey, SyncInputError> {
    new_key().map_err(|_| SyncInputError::Random)
}

#[uniffi::export]
pub fn default_sync_server() -> String {
    cineo_core::sync::DEFAULT_SERVER.to_owned()
}

#[uniffi::export]
pub fn sync_link(link: &str) -> Option<SyncLinkView> {
    match parse_link(link) {
        Ok(Route::Sync { code, server }) => Some(SyncLinkView {
            code,
            server: server.map_or_else(String::new, |s| s.to_string()),
        }),
        _ => None,
    }
}

#[uniffi::export]
pub fn remote_link(link: &str) -> Option<RemoteLinkView> {
    match parse_link(link) {
        Ok(Route::Remote {
            code,
            address,
            name,
        }) => Some(RemoteLinkView {
            code,
            address,
            name,
        }),
        _ => None,
    }
}

impl From<CodeError> for RemoteInputError {
    fn from(err: CodeError) -> Self {
        match err {
            CodeError::Length => Self::CodeLength,
            CodeError::Typo => Self::CodeTypo,
            _ => Self::NotACode,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum SettingChange {
    HardwareDecoding { on: bool },
    SeekStep { seconds: u32 },
    AudioLanguage { code: Option<String> },
    SubtitleLanguage { code: Option<String> },
    SecondaryAudioLanguage { code: Option<String> },
    SecondarySubtitleLanguage { code: Option<String> },
    AllowPrivateNetwork { on: bool },
    P2pEnabled { on: bool },
    Value { key: String, value: String },
}

impl SettingChange {
    fn setting(self) -> Option<Setting> {
        let language = |code: Option<String>| match code {
            Some(code) => Language::from_code(&code).map(Some),
            None => Some(None),
        };
        Some(match self {
            Self::HardwareDecoding { on } => Setting::HardwareDecoding(on),
            Self::SeekStep { seconds } => Setting::SeekStep(SeekStep::from_seconds(seconds)?),
            Self::AudioLanguage { code } => Setting::AudioLanguage(language(code)?),
            Self::SubtitleLanguage { code } => Setting::SubtitleLanguage(language(code)?),
            Self::SecondaryAudioLanguage { code } => {
                Setting::SecondaryAudioLanguage(language(code)?)
            }
            Self::SecondarySubtitleLanguage { code } => {
                Setting::SecondarySubtitleLanguage(language(code)?)
            }
            Self::AllowPrivateNetwork { on } => Setting::AllowPrivateNetwork(on),
            Self::P2pEnabled { on } => Setting::P2pEnabled(on),
            Self::Value { key, value } => Setting::parse(&key, &value).ok()?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PlayerStatusView {
    pub loaded: bool,
    pub started: bool,
    pub position_s: f64,
    pub duration_s: f64,
    pub paused: bool,
    pub waiting: bool,
    pub cached: Vec<CachedSpanView>,
    pub stats: PlayerStatsView,
    pub audio: Vec<TrackView>,
    pub subtitles: Vec<TrackView>,
    pub subtitles_off: bool,
    pub addon_subtitles: Vec<AddonSubtitleView>,
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct CachedSpanView {
    pub start: f32,
    pub end: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TrackView {
    pub id: i64,
    pub number: u32,
    pub label: Option<String>,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AddonSubtitleView {
    pub url: String,
    pub label: String,
    pub selected: bool,
}

fn track_views(status: &Status, kind: TrackKind) -> Vec<TrackView> {
    status
        .tracks
        .iter()
        .filter(|t| t.kind == kind && t.external_file.is_none())
        .zip(1..)
        .map(|(track, number)| TrackView {
            id: track.id,
            number,
            label: track.label(),
            selected: track.selected,
        })
        .collect()
}

fn addon_subtitle_view(entry: &AddonSubtitle) -> AddonSubtitleView {
    let source = entry.label.as_deref().unwrap_or(&entry.addon_name);
    AddonSubtitleView {
        url: entry.url.to_string(),
        label: plain_text(&format!("{} · {source}", entry.lang)),
        selected: entry.selected,
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PlayerStatsView {
    pub network_bytes_per_sec: Option<f64>,
    pub buffered_s: Option<f64>,
    pub resolution: Option<VideoSizeView>,
    pub video_codec: Option<String>,
    pub video_bits_per_sec: Option<f64>,
    pub decoder: Option<DecoderView>,
    pub dropped_frames: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct VideoSizeView {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum DecoderView {
    Software,
    Hardware { name: String },
}

impl PlayerStatsView {
    fn of(status: &Status) -> Self {
        let stats = &status.stats;
        let whole = |value: f64| {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a finite, non-negative count that mpv reports as a double"
            )]
            (value.is_finite() && value >= 0.0).then_some(value.round() as u64)
        };
        let size = |value: Option<f64>| value.and_then(whole).and_then(|v| u32::try_from(v).ok());
        Self {
            network_bytes_per_sec: stats.cache_speed,
            buffered_s: stats.cache_s,
            resolution: size(stats.width)
                .zip(size(stats.height))
                .map(|(width, height)| VideoSizeView { width, height }),
            video_codec: status.video_codec(),
            video_bits_per_sec: stats.video_bitrate.filter(|b| *b > 0.0),
            decoder: stats.hwdec.as_deref().map(|hwdec| match hwdec {
                "no" => DecoderView::Software,
                name => DecoderView::Hardware {
                    name: plain_text(name),
                },
            }),
            dropped_frames: stats.dropped_frames.and_then(whole),
        }
    }
}

#[derive(Debug)]
enum FilterChange {
    Query(String),
    Quality(Option<Resolution>),
    Addon(Option<u32>),
    Sort(StreamSort),
}

#[derive(Debug)]
enum Msg {
    Action(Action),
    Filter(FilterChange),
    OpenDetail {
        content_type: String,
        id: String,
    },
    OpenCatalog(String),
    Notice(Notice),
    LoadSubtitle(Url),
    SubtitleFetched {
        url: Url,
        result: Result<Vec<u8>, String>,
    },
    NetworkUsable {
        renew: bool,
    },
    SentPlay {
        group: usize,
        stream: usize,
        reply: tokio::sync::oneshot::Sender<Option<cineo_core::app::SentPlay>>,
    },
    SentResume {
        id: String,
        reply: tokio::sync::oneshot::Sender<Option<cineo_core::app::SentPlay>>,
    },
    Tick,
    Shutdown,
}

#[derive(Debug, Default)]
struct Screen {
    playback: Option<Box<dyn Playback>>,
    forward: Option<tokio::task::AbortHandle>,
    subtitles: Option<Subtitles>,
    wid: Option<i64>,
    art: Option<ArtView>,
    started: bool,
    away: bool,
    when_away: WhenAway,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum WhenAway {
    #[default]
    Play,
    Pause,
    AlwaysPause,
}

#[derive(Debug)]
struct Subtitles {
    files: SubtitleFiles,
    groups: Vec<SubtitleGroup>,
    auto: Vec<Language>,
}

impl Screen {
    fn pause_on_leave(&mut self, on: bool) {
        if self.when_away != WhenAway::AlwaysPause {
            self.when_away = if on { WhenAway::Pause } else { WhenAway::Play };
        }
    }

    fn pauses(&self) -> bool {
        self.away && self.when_away != WhenAway::Play
    }

    fn take_player(&mut self) -> (Option<Box<dyn Playback>>, Option<Subtitles>) {
        self.started = false;
        (self.playback.take(), self.subtitles.take())
    }
}

fn lock(screen: &Mutex<Screen>) -> MutexGuard<'_, Screen> {
    screen.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug)]
struct AbortOnDrop(tokio::task::AbortHandle);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

type Remote = Arc<Mutex<Option<(Peer, Arc<RemoteClient>)>>>;

fn set_remote(remote: &Remote, peer: Option<Peer>) {
    let mut current = remote.lock().unwrap_or_else(PoisonError::into_inner);
    if current.as_ref().map(|(p, _)| *p) == peer {
        return;
    }
    *current = peer.and_then(|peer| {
        RemoteClient::new(&peer)
            .map_err(|err| warn!(%err, "no client for the remote computer"))
            .ok()
            .map(|client| (peer, Arc::new(client)))
    });
}

#[derive(Debug, uniffi::Object)]
pub struct Cineo {
    tx: Sender<Msg>,
    client: AddonClient,
    remote: Remote,
    screen: Arc<Mutex<Screen>>,
    shell: Option<JoinHandle<()>>,
    runtime: Option<Runtime>,
}

#[uniffi::export]
impl Cineo {
    #[uniffi::constructor]
    pub fn new(
        data_dir: &str,
        cache_dir: &str,
        fonts_dir: &str,
        device: Device,
        listener: Arc<dyn StateListener>,
    ) -> Result<Arc<Self>, StartError> {
        let cache_dir = PathBuf::from(cache_dir);
        let engine = EngineOptions::new(cache_dir.join("torrents"));
        Self::start(
            data_dir,
            cache_dir.join("subtitles"),
            engine,
            listener,
            Arc::new(Mpv {
                fonts_dir: PathBuf::from(fonts_dir),
                buffer_bytes: device.buffer_bytes(),
            }),
            device.default_settings(),
            cfg!(feature = "play"),
        )
    }

    pub fn accept_p2p(&self) {
        self.send(Action::AcceptP2p);
    }

    pub fn decline_p2p(&self) {
        self.send(Action::DeclineP2p);
    }

    pub fn install_addon(&self, url: String) {
        self.send(Action::InstallAddon(url));
    }

    pub fn dismiss_notice(&self) {
        self.send(Action::DismissNotice);
    }

    pub fn set_stream_query(&self, query: String) {
        self.filter(FilterChange::Query(query));
    }

    pub fn set_stream_quality(&self, quality: Option<Resolution>) {
        self.filter(FilterChange::Quality(quality));
    }

    pub fn set_stream_addon(&self, addon: Option<u32>) {
        self.filter(FilterChange::Addon(addon));
    }

    pub fn set_stream_sort(&self, sort: StreamSort) {
        self.filter(FilterChange::Sort(sort));
    }

    pub fn sync_turn_on(&self, server: &str) -> Result<(), SyncInputError> {
        let server = parse_server(server).ok_or(SyncInputError::Server)?;
        self.enable_sync(random_key()?, server)
    }

    pub fn sync_pair(&self, code: &str, server: &str) -> Result<(), SyncInputError> {
        let key = parse_code(code)?;
        let server = parse_server(server).ok_or(SyncInputError::Server)?;
        self.enable_sync(key, server)
    }

    pub fn sync_change_key(&self) -> Result<(), SyncInputError> {
        self.send(Action::RotateSyncKey(random_key()?));
        Ok(())
    }

    pub fn sync_now(&self) {
        self.send(Action::SyncNow);
    }

    pub fn sync_turn_off(&self, delete_server_data: bool) {
        self.send(Action::LeaveSync { delete_server_data });
    }

    pub fn remote_pair(
        &self,
        address: &str,
        code: &str,
        name: &str,
    ) -> Result<(), RemoteInputError> {
        let address = parse_address(address).ok_or(RemoteInputError::Address)?;
        let key = parse_remote_code(code)?;
        let peer = Peer { address, key };
        RemoteClient::new(&peer).map_err(|_| RemoteInputError::Address)?;
        set_remote(&self.remote, Some(peer));
        self.send(Action::SetRemotePeer(Some(Computer {
            name: computer_name(name),
            peer,
        })));
        Ok(())
    }

    pub fn remote_choose(&self, choice: ComputerChoiceView) {
        self.send(Action::ChooseComputer(choice.into()));
    }

    pub fn remote_find(&self) {
        self.send(Action::FindComputers);
    }

    pub fn remote_forget(&self) {
        set_remote(&self.remote, None);
        self.send(Action::SetRemotePeer(None));
    }

    pub async fn remote_send(
        &self,
        command: Option<RemoteCommandView>,
    ) -> Result<RemoteStatusView, RemoteFailure> {
        let command = command.map(Command::from);
        if command.as_ref().is_some_and(|c| !c.is_valid()) {
            return Err(RemoteFailure::Invalid);
        }
        self.send_remote(command).await
    }

    pub async fn play_on_computer(
        &self,
        group: u32,
        stream: u32,
    ) -> Result<RemoteStatusView, RemoteFailure> {
        let (reply, sent) = tokio::sync::oneshot::channel();
        self.post(Msg::SentPlay {
            group: group as usize,
            stream: stream as usize,
            reply,
        });
        let sent = sent.await.ok().flatten().ok_or(RemoteFailure::Invalid)?;
        self.send_remote(Some(Command::Play(Box::new(sent)))).await
    }

    pub async fn resume_on_computer(&self, id: String) -> Result<RemoteStatusView, RemoteFailure> {
        let (reply, sent) = tokio::sync::oneshot::channel();
        self.post(Msg::SentResume { id, reply });
        let sent = sent.await.ok().flatten().ok_or(RemoteFailure::Invalid)?;
        self.send_remote(Some(Command::Play(Box::new(sent)))).await
    }

    pub fn app_visible(&self, visible: bool) {
        if visible {
            self.send(Action::SyncNow);
            self.send(Action::FindComputers);
        }
        let mut screen = lock(&self.screen);
        screen.away = !visible;
        if screen.pauses()
            && let Some(playback) = &screen.playback
        {
            playback.send(PlayerCommand::SetPause(true));
        }
    }

    pub fn always_pause_on_leave(&self) {
        lock(&self.screen).when_away = WhenAway::AlwaysPause;
    }

    pub fn network_usable(&self, renew: bool) {
        self.post(Msg::NetworkUsable { renew });
    }

    pub fn load_addon_lists(&self) {
        self.send(Action::LoadAddonLists);
    }

    pub fn search(&self, query: String) {
        self.send(Action::Search(query));
    }

    pub fn open_detail(&self, content_type: String, id: String) {
        self.post(Msg::OpenDetail { content_type, id });
    }

    pub fn open_catalog(&self, key: String) {
        self.post(Msg::OpenCatalog(key));
    }

    pub fn load_more_catalog(&self) {
        self.send(Action::LoadMoreDiscover);
    }

    pub fn set_catalog_genre(&self, genre: Option<String>) {
        self.send(Action::SetDiscoverGenre(genre));
    }

    pub fn close_detail(&self) {
        self.send(Action::CloseDetail);
    }

    pub fn select_video(&self, id: String) {
        self.send(Action::SelectVideo(id));
    }

    pub fn resume(&self, id: String) {
        self.send(Action::Resume(id));
    }

    pub fn set_favorite(&self, id: String, favorite: bool) {
        self.send(Action::SetFavorite { id, favorite });
    }

    pub fn remove_from_library(&self, id: String) {
        self.send(Action::RemoveFromLibrary(id));
    }

    pub fn change_setting(&self, change: SettingChange) {
        match change.setting() {
            Some(setting) => self.send(Action::ChangeSetting(setting)),
            None => warn!("not a valid setting"),
        }
    }

    pub fn reset_settings(&self) {
        self.send(Action::ResetSettings);
    }

    pub fn clear_library(&self) {
        self.send(Action::ClearLibrary);
    }

    pub fn remove_addon(&self, transport: &str) {
        match TransportUrl::parse(transport) {
            Ok(transport) => self.send(Action::RemoveAddon(transport)),
            Err(err) => warn!(%err, "not an addon URL"),
        }
    }

    pub fn move_addon(&self, from: u32, to: u32) {
        self.send(Action::MoveAddon {
            from: from as usize,
            to: to as usize,
        });
    }

    pub fn play(&self, group: u32, stream: u32) {
        self.send(Action::Play {
            group: group as usize,
            stream: stream as usize,
        });
    }

    pub fn stop_playback(&self) {
        match &lock(&self.screen).playback {
            Some(playback) => playback.send(PlayerCommand::Stop),
            None => self.send(Action::PlaybackStopped),
        }
    }

    pub fn play_next(&self) {
        self.send(Action::PlayNext);
    }

    pub fn open_playing_detail(&self) {
        self.send(Action::OpenPlayingDetail);
        self.stop_playback();
    }

    pub fn pause(&self) {
        self.command(PlayerCommand::SetPause(true));
    }

    pub fn resume_playback(&self) {
        self.command(PlayerCommand::SetPause(false));
    }

    pub fn toggle_pause(&self) {
        self.command(PlayerCommand::TogglePause);
    }

    pub fn seek_to(&self, seconds: f64) {
        self.command(PlayerCommand::SeekTo(seconds));
    }

    pub fn seek_by(&self, seconds: f64) {
        self.command(PlayerCommand::SeekBy(seconds));
    }

    pub fn set_speed(&self, speed: f64) {
        self.command(PlayerCommand::SetSpeed(speed));
    }

    pub fn player_status(&self) -> Option<PlayerStatusView> {
        let mut screen = lock(&self.screen);
        let screen = &mut *screen;
        let status = screen.playback.as_ref()?.status();
        screen.started = status.loaded && (screen.started || !status.is_waiting());
        let addon_subtitles = match &mut screen.subtitles {
            Some(subtitles) => {
                let entries = subtitles.files.entries(&subtitles.groups, &status.tracks);
                if !subtitles.auto.is_empty() && status.loaded && !status.tracks.is_empty() {
                    match auto_pick(&subtitles.auto, &status.tracks, entries) {
                        AutoPick::Done => subtitles.auto.clear(),
                        AutoPick::Load(url) => {
                            subtitles.auto.clear();
                            let _ = self.tx.send(Msg::LoadSubtitle(url));
                        }
                        AutoPick::Wait => {}
                    }
                }
                entries.iter().map(addon_subtitle_view).collect()
            }
            None => Vec::new(),
        };
        Some(PlayerStatusView {
            loaded: status.loaded,
            started: screen.started,
            position_s: status.position_s,
            duration_s: status.duration_s,
            paused: status.paused,
            waiting: status.is_waiting(),
            cached: status
                .cached_spans()
                .map(|(start, end)| CachedSpanView { start, end })
                .collect(),
            stats: PlayerStatsView::of(&status),
            audio: track_views(&status, TrackKind::Audio),
            subtitles: track_views(&status, TrackKind::Subtitle),
            subtitles_off: !status
                .tracks
                .iter()
                .any(|t| t.kind == TrackKind::Subtitle && t.selected),
            addon_subtitles,
        })
    }

    pub fn select_audio(&self, id: Option<i64>) {
        self.command(PlayerCommand::SetAudio(id));
    }

    pub fn select_subtitle(&self, id: Option<i64>) {
        self.stop_auto_subtitle();
        self.command(PlayerCommand::SetSubtitle(id));
    }

    pub fn select_addon_subtitle(&self, url: &str) {
        let Ok(url) = Url::parse(url) else {
            warn!("not a subtitle URL");
            return;
        };
        self.stop_auto_subtitle();
        self.post(Msg::LoadSubtitle(url));
    }

    pub fn attach_surface(&self, wid: i64) {
        let mut screen = lock(&self.screen);
        screen.wid = Some(wid);
        if let Some(playback) = &screen.playback
            && let Err(err) = playback.attach_surface(wid)
        {
            warn!(%err, "the video surface was not attached");
        }
    }

    pub fn resize_surface(&self, width: u32, height: u32) {
        if let Some(playback) = &lock(&self.screen).playback
            && let Err(err) = playback.resize_surface(width, height)
        {
            warn!(%err, "the video surface size was not set");
        }
    }

    pub fn detach_surface(&self) {
        let mut screen = lock(&self.screen);
        screen.wid = None;
        if let Some(playback) = &screen.playback
            && let Err(err) = playback.detach_surface()
        {
            warn!(%err, "the video surface was not detached");
        }
    }

    pub async fn fetch_image(&self, url: String) -> Result<Vec<u8>, ImageError> {
        let url = Url::parse(&url).map_err(|err| ImageError::InvalidUrl {
            reason: err.to_string(),
        })?;
        let failed = |reason: String| ImageError::Fetch { reason };
        let runtime = self
            .runtime
            .as_ref()
            .ok_or_else(|| failed("the runtime has stopped".into()))?;
        let client = self.client.clone();
        let task = runtime
            .handle()
            .spawn(async move { client.fetch_image(&url, MAX_IMAGE_BYTES).await });
        let _abort = AbortOnDrop(task.abort_handle());
        match task.await {
            Ok(result) => result.map_err(|err| failed(err.to_string())),
            Err(err) => Err(failed(err.to_string())),
        }
    }
}

impl Cineo {
    async fn send_remote(
        &self,
        command: Option<Command>,
    ) -> Result<RemoteStatusView, RemoteFailure> {
        let client = self
            .remote
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .map(|(_, client)| Arc::clone(client))
            .ok_or(RemoteFailure::NotPaired)?;
        let runtime = self.runtime.as_ref().ok_or(RemoteFailure::Unreachable)?;
        let task = runtime
            .handle()
            .spawn(async move { client.send(command, wall_ms()).await });
        let _abort = AbortOnDrop(task.abort_handle());
        let answer = match task.await {
            Ok(result) => result
                .map(|status| crate::view::remote::status(&status))
                .map_err(RemoteFailure::from),
            Err(_) => Err(RemoteFailure::Unreachable),
        };
        if matches!(answer, Err(RemoteFailure::Unreachable)) {
            self.send(Action::FindComputers);
        }
        answer
    }

    pub fn start(
        data_dir: &str,
        subtitle_dir: PathBuf,
        engine: EngineOptions,
        listener: Arc<dyn StateListener>,
        players: Arc<dyn Players>,
        defaults: Settings,
        play_store: bool,
    ) -> Result<Arc<Self>, StartError> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|err| StartError::Runtime {
                reason: err.to_string(),
            })?;
        let store_error = |err: cineo_store::StoreError| StartError::Store {
            reason: err.to_string(),
        };
        let store = Store::open_in(Path::new(data_dir)).map_err(store_error)?;
        let restore = Action::Restore {
            addons: store.addons().map_err(store_error)?,
            library: store.library().map_err(store_error)?,
        };
        let saved = store.settings_over(defaults).map_err(store_error)?;
        let settings = assume_hidden(saved, defaults);
        let sync = store.sync(defaults).map_err(store_error)?;
        let stored_remote = store.remote().map_err(store_error)?;
        let remote: Remote = Arc::default();
        let client = AddonClient::new(NetPolicy {
            allow_private_networks: settings.allow_private_network,
            ..NetPolicy::default()
        })
        .map_err(|err| StartError::Http {
            reason: err.to_string(),
        })?;
        let thread_error = |err: std::io::Error| StartError::Thread {
            reason: err.to_string(),
        };
        let (tx, rx) = channel();
        let notices = tx.clone();
        let (store_tx, writer) = cineo_store::spawn_writer(store, move |err| {
            let _ = notices.send(Msg::Notice(Notice::SaveFailed(err.to_string())));
        })
        .map_err(thread_error)?;
        let screen = Arc::new(Mutex::new(Screen::default()));
        let torrents = Torrents::new(
            runtime.handle().clone(),
            EngineOptions {
                allow_private_network: settings.allow_private_network,
                ..engine
            },
        );
        let shell = Shell {
            state: State {
                settings: defaults,
                default_settings: defaults,
                play_store,
                ..State::default()
            },
            client: client.clone(),
            runtime: runtime.handle().clone(),
            tx: tx.clone(),
            store_tx,
            listener,
            players,
            screen: Arc::clone(&screen),
            subtitle_dir,
            torrents,
            filter: StreamFilterView::default(),
            filtered: None,
            shown: None,
            remote: Arc::clone(&remote),
        };
        let mut restore = vec![
            restore,
            Action::RestoreSettings(settings),
            Action::RestoreRemote {
                host: None,
                peer: stored_remote.peer,
                choice: stored_remote.choice,
            },
        ];
        if let Some((pairing, replica)) = sync {
            restore.push(Action::RestoreSync {
                pairing,
                replica: Box::new(replica),
            });
        }
        let wake = tx.clone();
        runtime.spawn(async move {
            let mut every = tokio::time::interval(SYNC_WAKE);
            loop {
                every.tick().await;
                if wake.send(Msg::Tick).is_err() {
                    return;
                }
            }
        });
        let shell = std::thread::Builder::new()
            .name("shell".into())
            .spawn(move || {
                shell.run(&rx, restore);
                if writer.join().is_err() {
                    error!("the store thread panicked");
                }
            })
            .map_err(thread_error)?;
        Ok(Arc::new(Self {
            tx,
            client,
            remote,
            screen,
            shell: Some(shell),
            runtime: Some(runtime),
        }))
    }

    fn post(&self, msg: Msg) {
        if self.tx.send(msg).is_err() {
            warn!("the shell thread has stopped");
        }
    }

    fn send(&self, action: Action) {
        self.post(Msg::Action(action));
    }

    fn enable_sync(&self, key: SyncKey, server: Url) -> Result<(), SyncInputError> {
        let device = new_device().map_err(|_| SyncInputError::Random)?;
        self.send(Action::EnableSync {
            pairing: Pairing { key, server },
            device,
        });
        Ok(())
    }

    fn filter(&self, change: FilterChange) {
        self.post(Msg::Filter(change));
    }

    fn command(&self, command: PlayerCommand) {
        if let Some(playback) = &lock(&self.screen).playback {
            playback.send(command);
        }
    }

    fn stop_auto_subtitle(&self) {
        if let Some(subtitles) = &mut lock(&self.screen).subtitles {
            subtitles.auto.clear();
        }
    }
}

impl Drop for Cineo {
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Shutdown);
        if let Some(shell) = self.shell.take()
            && shell.join().is_err()
        {
            error!("the shell thread panicked");
        }
        let finished = lock(&self.screen).take_player();
        drop(finished);
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

#[derive(Debug)]
struct Shell {
    state: State,
    client: AddonClient,
    runtime: Handle,
    tx: Sender<Msg>,
    store_tx: Sender<Effect>,
    listener: Arc<dyn StateListener>,
    players: Arc<dyn Players>,
    screen: Arc<Mutex<Screen>>,
    subtitle_dir: PathBuf,
    torrents: Torrents,
    filter: StreamFilterView,
    filtered: Option<String>,
    shown: Option<AppView>,
    remote: Remote,
}
