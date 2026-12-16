use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anyhow::Context as _;
use cineo_core::app::{
    Action, Effect, Language, Notice, Settings, State, TorrentRequest, UpdateFailure,
    UpdateRequest, parse_link, update,
};
use cineo_core::sync::Pairing;
use cineo_net::sync::{new_device, new_key};
use cineo_net::{AddonClient, NetPolicy};
use cineo_player::embedded::{Display, Player, PlayerCommand, ProcAddress, Renderer, Status};
use cineo_store::Store;
use cineo_stream::{EngineOptions, Torrents};
use eframe::egui;
use raw_window_handle::{HasDisplayHandle as _, RawDisplayHandle};
use tracing::{debug, error, warn};

use crate::brand;
use crate::i18n::{self, Locale};
use crate::image_disk::ImageDisk;
use crate::images::{self, NetImageLoader};
use crate::keep_awake::KeepAwake;
use crate::media_keys::{MediaKeys, Playing, Remote};
use crate::player::Controls;
use crate::theme;
use crate::view::{self, Page, SyncInputError, SyncRequest, ViewState};
use crate::{instance, register};
use cineo_player::subtitles::SubtitleFiles;

mod playback;
mod remote;

#[derive(Debug, Clone)]
pub struct Options {
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub allow_private_network: bool,
    pub link: Option<String>,
}

pub fn run(options: Options) -> anyhow::Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("cannot start the async runtime")?;
    let store = Store::open_in(&options.data_dir)
        .with_context(|| format!("cannot open the database in {}", options.data_dir.display()))?;
    let restore = Action::Restore {
        addons: store.addons()?,
        library: store.library()?,
    };
    let saved = store.settings()?;
    let sync = store.sync(Settings::default())?;
    let hosting = store.remote()?.host;
    let ui_language = saved.ui_language;
    let allow_private_network = private_networks_allowed(options.allow_private_network, &saved);
    let client = AddonClient::new(NetPolicy {
        allow_private_networks: allow_private_network,
        ..NetPolicy::default()
    })?;
    let mut restore = vec![
        Action::Tick(wall_ms()),
        restore,
        Action::RestoreSettings(saved),
    ];
    if let Some((pairing, replica)) = sync {
        restore.push(Action::RestoreSync {
            pairing,
            replica: Box::new(replica),
        });
    }
    restore.extend(remote::at_start(hosting, cineo_net::remote::new_remote_key));
    let image_disk = ImageDisk::new(&options.cache_dir);
    {
        let image_disk = image_disk.clone();
        runtime.spawn_blocking(move || image_disk.trim());
    }
    let (results_tx, results_rx) = channel();
    let (store_tx, writer) =
        spawn_store_writer(store, results_tx.clone()).context("cannot start the store thread")?;
    let io = Io {
        runtime: runtime.handle().clone(),
        client: client.clone(),
        gl: None,
        display: None,
        engine: EngineOptions {
            allow_private_network,
            ..EngineOptions::new(options.cache_dir)
        },
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Cineo")
        .with_app_id("cineo")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([400.0, 250.0]);
    if let Some(icon) = brand::icon() {
        viewport = viewport.with_icon(icon);
    }
    let native = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    fastframe_emoji::EmojiSetup::default().install();
    std::thread::spawn(fastframe_emoji::warm_up);
    std::thread::spawn(|| {
        fastframe_fonts::system::fallbacks();
    });
    let handle = runtime.handle().clone();
    let (data_dir, link) = (options.data_dir, options.link);
    let result = eframe::run_native(
        "Cineo",
        native,
        Box::new(move |cc| {
            let rendering = theme::apply_following_desktop(&cc.egui_ctx);
            let text_scale = fastframe_text::text_scale();
            follow_desktop_text(rendering, text_scale, &results_tx, &cc.egui_ctx);
            cc.egui_ctx
                .add_plugin(fastframe_emoji::EmojiPlugin::default());
            images::install(
                &cc.egui_ctx,
                NetImageLoader::new(client, handle, image_disk),
            );
            let mut io = io;
            io.gl.clone_from(&cc.get_proc_address);
            io.display = native_display(cc);
            let (tx, ctx) = (results_tx.clone(), cc.egui_ctx.clone());
            if !instance::listen(&data_dir, move |request| {
                let _ = tx.send(match request {
                    instance::Request::Raise => Msg::Raise,
                    instance::Request::Link(link) => Msg::Link(link),
                });
                ctx.request_repaint();
            }) {
                warn!("links from other launches will not reach this window");
            }
            let mut app = CineoApp::new(
                cc.egui_ctx.clone(),
                io,
                restore,
                store_tx,
                (results_tx, results_rx),
            );
            app.pending_link = link;
            app.view.desktop_text_scale = Some(text_scale);
            Ok(Box::new(app))
        }),
    );
    if let Err(err) = &result
        && fastframe_graphics::is_graphics_failure(err)
    {
        i18n::set(Locale::resolve(ui_language, Locale::system()));
        fastframe_graphics::Graphics::new("Cineo")
            .dialog(graphics_dialog)
            .explain(err);
    }
    if writer.join().is_err() {
        error!("the store thread panicked");
    }
    runtime.shutdown_background();
    result.map_err(|err| anyhow::anyhow!("the window failed: {err}"))
}

#[derive(Debug)]
pub(crate) enum Msg {
    Action(Action),
    Notice(Notice),
    SubtitleFetched {
        url: url::Url,
        result: Result<Vec<u8>, String>,
    },
    Link(String),
    Raise,
    LinksRegistered(Result<(), String>),
    TextRendering(fastframe_text::TextRendering),
    TextScale(f32),
    Remote(cineo_core::remote::Command),
}

pub(crate) struct Io {
    pub(crate) runtime: tokio::runtime::Handle,
    pub(crate) client: AddonClient,
    pub(crate) gl: Option<ProcAddress>,
    pub(crate) display: Option<Display>,
    pub(crate) engine: EngineOptions,
}

fn native_display(cc: &eframe::CreationContext<'_>) -> Option<Display> {
    match cc.display_handle().ok()?.as_raw() {
        RawDisplayHandle::Wayland(handle) => Some(Display::Wayland(handle.display)),
        RawDisplayHandle::Xlib(handle) => handle.display.map(Display::X11),
        _ => None,
    }
}

struct Embedded {
    player: Player,
    renderer: Arc<Mutex<Option<Renderer>>>,
    title: String,
    logo: Option<String>,
    background: Option<String>,
    controls: Controls,
    forward: Option<tokio::task::AbortHandle>,
    subtitle_files: SubtitleFiles,
    auto_subtitle: Vec<Language>,
    volume: Option<f64>,
    minimized: bool,
}

impl Drop for Embedded {
    fn drop(&mut self) {
        if let Some(forward) = self.forward.take() {
            forward.abort();
        }
        self.renderer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
    }
}

const RETRY_AFTER_WAKING: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WakePoll {
    Idle,
    Wait(Duration),
    Retry,
}

#[derive(Debug, Default)]
struct WakeRetry {
    at: Option<Instant>,
}

impl WakeRetry {
    fn woke(&mut self, now: Instant) {
        self.at = Some(now + RETRY_AFTER_WAKING);
    }

    fn poll(&mut self, now: Instant) -> WakePoll {
        let Some(at) = self.at else {
            return WakePoll::Idle;
        };
        if now < at {
            return WakePoll::Wait(at - now);
        }
        self.at = None;
        WakePoll::Retry
    }
}

pub(crate) struct CineoApp {
    state: State,
    view: ViewState,
    io: Io,
    ctx: egui::Context,
    results_tx: Sender<Msg>,
    results_rx: Receiver<Msg>,
    store_tx: Option<Sender<Effect>>,
    playback: Option<Box<Embedded>>,
    connecting_controls: Controls,
    torrents: Torrents,
    seq: u64,
    pending_link: Option<String>,
    keep_awake: KeepAwake,
    media_keys: MediaKeys,
    scrolling: fastframe_scroll::Scrolling,
    titled_after: Option<String>,
    power: fastframe_power::Power,
    wake_retry: WakeRetry,
    exe: Option<PathBuf>,
    ticked: Instant,
    remote: remote::Host,
}

impl CineoApp {
    pub(crate) fn new(
        ctx: egui::Context,
        io: Io,
        restore: Vec<Action>,
        store_tx: Sender<Effect>,
        (results_tx, results_rx): (Sender<Msg>, Receiver<Msg>),
    ) -> Self {
        let media_keys = MediaKeys::new(ctx.clone());
        let power = {
            let ctx = ctx.clone();
            fastframe_power::Power::spawn(move || ctx.request_repaint())
        };
        let torrents = Torrents::new(io.runtime.clone(), io.engine.clone());
        let exe = std::env::current_exe().ok();
        let mut app = Self {
            state: State {
                self_update: exe.as_deref().and_then(crate::self_update::target),
                packaged: exe.as_deref().is_some_and(crate::self_update::packaged),
                ..State::default()
            },
            view: ViewState {
                system_locale: Locale::system(),
                ..ViewState::default()
            },
            io,
            ctx,
            results_tx,
            results_rx,
            store_tx: Some(store_tx),
            playback: None,
            connecting_controls: Controls::default(),
            torrents,
            seq: 0,
            pending_link: None,
            keep_awake: KeepAwake::new(),
            media_keys,
            scrolling: fastframe_scroll::Scrolling::default(),
            titled_after: None,
            power,
            wake_retry: WakeRetry::default(),
            exe,
            ticked: Instant::now(),
            remote: remote::Host::default(),
        };
        for action in restore {
            app.dispatch(action);
        }
        app.view.page = app.state.settings.start_page.into();
        if app.view.page == Page::Addons {
            app.dispatch(Action::LoadAddonLists);
        }
        app
    }

    fn dispatch(&mut self, action: Action) {
        self.seq += 1;
        let effects = update(&mut self.state, action);
        debug!(seq = self.seq, effects = effects.len(), "dispatch");
        for effect in effects {
            self.run(effect);
        }
    }

    fn run(&mut self, effect: Effect) {
        match effect {
            effect @ (Effect::FetchManifest { .. }
            | Effect::FetchCatalog { .. }
            | Effect::FetchAddonList { .. }
            | Effect::FetchMeta { .. }
            | Effect::FetchStreams { .. }
            | Effect::FetchSubtitles { .. }
            | Effect::CheckForUpdate(_)
            | Effect::SyncPull { .. }
            | Effect::SyncPush { .. }
            | Effect::DeleteSyncSpace(_)
            | Effect::AskComputers(_)) => {
                if let Some(task) = cineo_net::fetch_task(&self.io.client, effect) {
                    self.spawn(task);
                }
            }
            effect @ (Effect::SaveAddons(_)
            | Effect::SaveLibraryItem(_)
            | Effect::DeleteLibraryItem(_)
            | Effect::ClearLibrary
            | Effect::SaveSettings(_)
            | Effect::SavePairing { .. }
            | Effect::SaveSync(_)
            | Effect::ForgetSync
            | Effect::SaveRemoteHost(_)
            | Effect::SaveRemotePeer(_)
            | Effect::SaveRemoteChoice(_)) => {
                let sent = self
                    .store_tx
                    .as_ref()
                    .is_some_and(|tx| tx.send(effect).is_ok());
                if !sent {
                    self.state.notice = Some(Notice::StoreClosed);
                }
            }
            Effect::Play(request) => self.play(&request),
            Effect::StartTorrent(request) => self.start_torrent(request),
            Effect::StopTorrent => self.stop_torrent(),
            Effect::InstallUpdate(request) => self.install_update(*request),
            Effect::RestartToUpdate => self.restart_to_update(),
            Effect::ServeRemote(key) => self.serve_remote(key),
        }
    }

    fn sync_request(&mut self, request: SyncRequest) {
        let enable = |key, server| {
            new_device().map(|device| Action::EnableSync {
                pairing: Pairing { key, server },
                device,
            })
        };
        let action = match request {
            SyncRequest::NewKey => new_key().map(Action::RotateSyncKey),
            SyncRequest::Pair { key, server } => enable(key, server),
            SyncRequest::TurnOn { server } => new_key().and_then(|key| enable(key, server)),
        };
        match action {
            Ok(action) => self.dispatch(action),
            Err(err) => {
                warn!(%err, "no random sync key or device id");
                self.view.sync_error = Some(SyncInputError::Random);
            }
        }
    }

    fn tick(&mut self, ctx: &egui::Context) {
        if self.ticked.elapsed() >= TICK_EVERY {
            self.ticked = Instant::now();
            self.dispatch(Action::Tick(wall_ms()));
            self.refresh_remote_address();
        }
        if self.state.sync.is_some() {
            ctx.request_repaint_after(IDLE_TICK_EVERY);
        }
    }

    fn install_update(&mut self, request: UpdateRequest) {
        let client = AddonClient::new(crate::self_update::policy());
        match (self.exe.clone(), client) {
            (Some(exe), Ok(client)) => {
                let send = self.sender();
                self.spawn(async move {
                    let progress =
                        |received, total| send(Action::UpdateDownloaded { received, total });
                    let extracting = || send(Action::UpdateExtracting);
                    Action::UpdateFinished(
                        crate::self_update::install(&client, &request, exe, progress, extracting)
                            .await,
                    )
                });
            }
            _ => self.dispatch(Action::UpdateFinished(Err(UpdateFailure::Install))),
        }
    }

    fn restart_to_update(&self) {
        let Some(exe) = &self.exe else {
            warn!("cannot find the updated Cineo");
            return;
        };
        match crate::self_update::restart(exe) {
            Ok(()) => self.ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Err(err) => warn!(%err, "cannot start the updated Cineo"),
        }
    }

    fn start_torrent(&mut self, request: TorrentRequest) {
        let send = self.sender();
        self.torrents.start(request, &self.state.settings, send);
    }

    fn stop_torrent(&mut self) {
        self.torrents.stop();
    }

    fn spawn(&self, task: impl Future<Output = Action> + Send + 'static) {
        let send = self.sender();
        self.io.runtime.spawn(async move { send(task.await) });
    }

    fn post(&self) -> impl Fn(Msg) + Send + Sync + 'static {
        let tx = self.results_tx.clone();
        let ctx = self.ctx.clone();
        move |msg| {
            let _ = tx.send(msg);
            ctx.request_repaint();
        }
    }

    fn sender(&self) -> impl Fn(Action) + Send + Sync + 'static {
        let post = self.post();
        move |action| post(Msg::Action(action))
    }

    fn open_link(&mut self, link: &str) {
        match parse_link(link) {
            Ok(route) => {
                for action in view::follow_link(route, &self.state, &mut self.view) {
                    self.dispatch(action);
                }
            }
            Err(err) => {
                warn!(%err, "ignored a link");
                self.state.notice = Some(Notice::InvalidLink);
            }
        }
    }

    fn retry_after_waking(&mut self, ctx: &egui::Context) {
        match self.wake_retry.poll(Instant::now()) {
            WakePoll::Idle => {}
            WakePoll::Wait(left) => ctx.request_repaint_after(left),
            WakePoll::Retry => {
                if let Err(err) = self.io.client.reset_connections() {
                    warn!(%err, "the HTTP connections were not reset");
                }
                self.dispatch(Action::RetryFailed);
            }
        }
    }

    fn remote(&self, remote: Remote) {
        if remote == Remote::Raise {
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            return;
        }
        let Some(embedded) = &self.playback else {
            return;
        };
        for command in remote_commands(remote, &embedded.player.status()) {
            embedded.player.send(command);
        }
    }
}

impl eframe::App for CineoApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.pause_on_minimize(ctx);
        for remote in self.media_keys.take() {
            self.remote(remote);
        }
        if answer_power_events(self.power.events(), || self.remote(Remote::Pause)) {
            self.wake_retry.woke(Instant::now());
        }
        self.retry_after_waking(ctx);
        self.tick(ctx);
        images::evict(ctx);
        let status = self.playback.as_ref().map(|e| e.player.status());
        self.keep_awake
            .set(status.as_ref().is_some_and(keeps_screen_awake));
        let shown = self
            .playback
            .as_ref()
            .zip(status.filter(|s| s.loaded))
            .map(|(e, s)| Playing {
                title: e.title.as_str(),
                paused: s.paused,
                position_s: s.position_s,
                duration_s: s.duration_s,
                volume: if s.muted { 0.0 } else { s.volume },
            });
        self.media_keys.set(shown);
        while let Ok(msg) = self.results_rx.try_recv() {
            match msg {
                Msg::Action(action) => self.dispatch(action),
                Msg::Notice(notice) => self.state.notice = Some(notice),
                Msg::SubtitleFetched { url, result } => self.subtitle_fetched(&url, result),
                Msg::Link(link) => {
                    self.pending_link = Some(link);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                Msg::Raise => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                Msg::LinksRegistered(result) => self.view.links_registered = Some(result),
                Msg::TextRendering(rendering) => theme::apply_text_rendering(ctx, &rendering),
                Msg::TextScale(scale) => self.view.desktop_text_scale = Some(scale),
                Msg::Remote(command) => self.remote_command(command),
            }
        }
        self.publish_remote();
        self.watch_phone();
        if self.state.addons_loading.is_empty()
            && let Some(link) = self.pending_link.take()
        {
            self.open_link(&link);
        }
        let playing = titled(
            self.playback.as_ref().map(|e| e.title.as_str()),
            self.state
                .torrent
                .as_ref()
                .and_then(|t| t.connecting())
                .map(|r| r.title.as_str()),
        );
        if self.titled_after.as_deref() != playing {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(window_title(playing)));
            self.titled_after = playing.map(str::to_owned);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.scrolling.apply(ui.ctx());
        i18n::set(Locale::resolve(
            self.state.settings.ui_language,
            self.view.system_locale,
        ));
        if self.show_player(ui) || self.show_connecting(ui) {
            return;
        }
        for action in view::show(ui, &self.state, &mut self.view) {
            self.dispatch(action);
        }
        if let Some(request) = self.view.sync_request.take() {
            self.sync_request(request);
        }
        if let Some(request) = self.view.remote_request.take() {
            self.remote_request(request);
        }
        if std::mem::take(&mut self.view.register_links) {
            let post = self.post();
            self.io.runtime.spawn_blocking(move || {
                post(Msg::LinksRegistered(
                    register::register().map_err(|err| format!("{err:#}")),
                ));
            });
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.end_playback();
        self.store_tx = None;
        self.torrents.shutdown(Duration::from_secs(2));
    }
}

const TICK_EVERY: Duration = Duration::from_secs(1);
const IDLE_TICK_EVERY: Duration = Duration::from_secs(30);

fn wall_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

fn private_networks_allowed(command_line: bool, settings: &Settings) -> bool {
    command_line || settings.allow_private_network
}

fn answer_power_events(events: Vec<fastframe_power::Event>, mut pause: impl FnMut()) -> bool {
    use fastframe_power::Event;
    let mut woke = false;
    for event in events {
        match event {
            Event::Suspending(ack) | Event::EndingSession(ack) => {
                pause();
                ack.done();
            }
            Event::Resumed => woke = true,
            _ => {}
        }
    }
    woke
}

fn graphics_dialog(trouble: &fastframe_graphics::Trouble<'_>) -> fastframe_graphics::Dialog {
    use crate::i18n::t;
    use fastframe_graphics::{Cause, Dialog};
    let details = trouble.details;
    let body = if trouble.cause == Cause::WindowsOnArm {
        t!("On Windows on ARM, the OpenGL that Cineo draws with comes from Microsoft's OpenCL, OpenGL & Vulkan Compatibility Pack. Install or repair it from the Microsoft Store, then open Cineo again.\n\nDetails: {details}\n\nOpen its Microsoft Store page?", details = details).into_owned()
    } else {
        let remedy = if cfg!(windows) {
            t!(
                "Install your graphics card's driver, from its maker or from Windows Update, then open Cineo again. Remote Desktop and virtual machines need 3D acceleration turned on."
            )
        } else {
            t!(
                "Install your graphics card's driver or Mesa, then open Cineo again. Remote sessions and virtual machines need 3D acceleration turned on."
            )
        };
        t!("Cineo needs your graphics driver to draw its window (OpenGL 2 or later), and this computer only has basic graphics.\n\n{remedy}\n\nDetails: {details}", remedy = remedy, details = details).into_owned()
    };
    Dialog {
        title: t!("Cineo cannot open its window").into_owned(),
        body,
        open_label: t!("Open Microsoft Store").into_owned(),
        close_label: t!("Close").into_owned(),
        ..Dialog::english(trouble)
    }
}

fn follow_desktop_text(
    rendering: fastframe_text::TextRendering,
    scale: f32,
    tx: &Sender<Msg>,
    ctx: &egui::Context,
) {
    let post = {
        let (tx, ctx) = (tx.clone(), ctx.clone());
        move |msg| {
            let _ = tx.send(msg);
            ctx.request_repaint();
        }
    };
    let on_rendering = post.clone();
    if let Err(err) = fastframe_text::watch::watch(rendering, move |rendering| {
        on_rendering(Msg::TextRendering(rendering));
    }) {
        debug!(?err, "the desktop's font settings are not followed");
    }
    if let Err(err) = fastframe_text::watch::watch_text_scale(scale, move |scale| {
        post(Msg::TextScale(scale));
    }) {
        debug!(?err, "the desktop's text size is not followed");
    }
}

fn titled<'a>(playing: Option<&'a str>, connecting: Option<&'a str>) -> Option<&'a str> {
    playing.or(connecting)
}

fn window_title(playing: Option<&str>) -> String {
    match playing.map(str::trim) {
        Some(title) if !title.is_empty() => format!("Cineo - {title}"),
        _ => "Cineo".to_owned(),
    }
}

fn remote_commands(remote: Remote, status: &Status) -> Vec<PlayerCommand> {
    let length = status.duration_s;
    match remote {
        Remote::PlayPause => vec![PlayerCommand::TogglePause],
        Remote::Play => vec![PlayerCommand::SetPause(false)],
        Remote::Pause => vec![PlayerCommand::SetPause(true)],
        Remote::Stop => vec![PlayerCommand::Stop],
        Remote::SeekBy(seconds) if length > 0.0 => vec![PlayerCommand::SeekBy(seconds)],
        Remote::SeekTo(seconds) if length > 0.0 && (0.0..=length).contains(&seconds) => {
            vec![PlayerCommand::SeekTo(seconds)]
        }
        Remote::SetVolume(percent) if status.muted && percent > 0.0 => vec![
            PlayerCommand::SetMute(false),
            PlayerCommand::SetVolume(percent),
        ],
        Remote::SetVolume(percent) => vec![PlayerCommand::SetVolume(percent)],
        Remote::SeekBy(_) | Remote::SeekTo(_) | Remote::Raise => Vec::new(),
    }
}

fn keeps_screen_awake(status: &Status) -> bool {
    status.loaded && !status.paused
}

pub(crate) fn spawn_store_writer(
    store: Store,
    results: Sender<Msg>,
) -> std::io::Result<(Sender<Effect>, std::thread::JoinHandle<()>)> {
    cineo_store::spawn_writer(store, move |err| {
        let _ = results.send(Msg::Notice(Notice::SaveFailed(err.to_string())));
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_networks_stay_blocked_unless_asked_for() {
        assert!(!private_networks_allowed(false, &Settings::default()));
        assert!(private_networks_allowed(true, &Settings::default()));
        let on = Settings {
            allow_private_network: true,
            ..Settings::default()
        };
        assert!(private_networks_allowed(false, &on));
    }

    #[test]
    fn only_a_playing_video_keeps_the_screen_awake() {
        let playing = Status {
            loaded: true,
            ..Status::default()
        };
        assert!(keeps_screen_awake(&playing));
        let paused = Status {
            paused: true,
            ..playing
        };
        assert!(!keeps_screen_awake(&paused));
        assert!(!keeps_screen_awake(&Status::default()), "not loaded yet");
    }

    #[test]
    fn a_suspend_or_session_end_pauses_and_is_answered() {
        use fastframe_power::{Ack, Event};
        let (suspend, end) = (Ack::default(), Ack::default());
        let mut pauses = 0;
        let woke = super::answer_power_events(
            vec![
                Event::Suspending(suspend.clone()),
                Event::Resumed,
                Event::EndingSession(end.clone()),
            ],
            || pauses += 1,
        );
        assert_eq!(pauses, 2, "waking up does not pause");
        assert!(suspend.is_done() && end.is_done());
        assert!(woke);
    }

    #[test]
    fn going_to_sleep_alone_is_not_waking_up() {
        use fastframe_power::{Ack, Event};
        let woke = super::answer_power_events(vec![Event::Suspending(Ack::default())], || {});
        assert!(!woke);
    }

    #[test]
    fn failed_loads_are_retried_once_the_network_has_had_time_to_return() {
        let mut retry = super::WakeRetry::default();
        let woke = std::time::Instant::now();
        assert_eq!(retry.poll(woke), super::WakePoll::Idle);
        retry.woke(woke);
        assert_eq!(
            retry.poll(woke),
            super::WakePoll::Wait(super::RETRY_AFTER_WAKING)
        );
        assert_eq!(
            retry.poll(woke + super::RETRY_AFTER_WAKING),
            super::WakePoll::Retry
        );
        assert_eq!(
            retry.poll(woke + super::RETRY_AFTER_WAKING),
            super::WakePoll::Idle,
            "one retry per wake"
        );
    }

    #[test]
    fn a_second_wake_restarts_the_wait() {
        let mut retry = super::WakeRetry::default();
        let first = std::time::Instant::now();
        retry.woke(first);
        let second = first + super::RETRY_AFTER_WAKING / 2;
        retry.woke(second);
        assert_eq!(
            retry.poll(first + super::RETRY_AFTER_WAKING),
            super::WakePoll::Wait(super::RETRY_AFTER_WAKING / 2)
        );
    }

    #[test]
    fn the_graphics_dialog_keeps_the_details_and_the_store_link() {
        use fastframe_graphics::{COMPATIBILITY_PACK_PAGE, Cause, Trouble};
        let arm = super::graphics_dialog(&Trouble::new(
            "Cineo",
            Cause::WindowsOnArm,
            "opengl 1.1",
            None,
        ));
        assert!(arm.body.contains("opengl 1.1"));
        assert_eq!(arm.link.as_deref(), Some(COMPATIBILITY_PACK_PAGE));
        let driver = super::graphics_dialog(&Trouble::new(
            "Cineo",
            Cause::NoGraphicsDriver,
            "opengl 1.1",
            None,
        ));
        assert!(driver.body.contains("opengl 1.1"));
        assert!(driver.body.contains("OpenGL 2"));
        assert_eq!(driver.link, None);
    }

    #[test]
    fn the_graphics_dialog_is_in_the_chosen_language() {
        use fastframe_graphics::{Cause, Trouble};
        crate::i18n::set(Locale::Spanish);
        let dialog = super::graphics_dialog(&Trouble::new(
            "Cineo",
            Cause::NoGraphicsDriver,
            "opengl 1.1",
            None,
        ));
        crate::i18n::set(Locale::English);
        assert_eq!(dialog.title, "Cineo no puede abrir su ventana");
        assert!(dialog.body.contains("controlador gráfico"));
    }

    #[test]
    fn the_window_title_names_what_is_playing() {
        assert_eq!(super::window_title(None), "Cineo");
        assert_eq!(
            super::window_title(Some("The Matrix")),
            "Cineo - The Matrix"
        );
        assert_eq!(super::window_title(Some("  ")), "Cineo");
    }

    #[test]
    fn the_window_title_names_a_torrent_while_it_connects() {
        assert_eq!(super::titled(None, Some("Dune")), Some("Dune"));
        assert_eq!(super::titled(Some("Alien"), Some("Dune")), Some("Alien"));
        assert_eq!(super::titled(None, None), None);
    }

    #[test]
    fn media_keys_become_player_commands() {
        let video = Status {
            duration_s: 600.0,
            ..Status::default()
        };
        let one = |remote| super::remote_commands(remote, &video);
        assert_eq!(one(Remote::PlayPause), [PlayerCommand::TogglePause]);
        assert_eq!(one(Remote::Stop), [PlayerCommand::Stop]);
        assert_eq!(one(Remote::Raise), []);
        assert_eq!(one(Remote::SeekBy(-5.0)), [PlayerCommand::SeekBy(-5.0)]);
        assert_eq!(one(Remote::SeekTo(90.0)), [PlayerCommand::SeekTo(90.0)]);
        assert_eq!(
            one(Remote::SetVolume(50.0)),
            [PlayerCommand::SetVolume(50.0)]
        );
    }

    #[test]
    fn repeated_play_or_pause_requests_cannot_undo_each_other() {
        for paused in [false, true] {
            let status = Status {
                paused,
                ..Status::default()
            };
            assert_eq!(
                super::remote_commands(Remote::Pause, &status),
                [PlayerCommand::SetPause(true)]
            );
            assert_eq!(
                super::remote_commands(Remote::Play, &status),
                [PlayerCommand::SetPause(false)]
            );
        }
    }

    #[test]
    fn a_remote_seek_must_fit_a_video_of_known_length() {
        let video = Status {
            duration_s: 600.0,
            ..Status::default()
        };
        assert_eq!(super::remote_commands(Remote::SeekTo(601.0), &video), []);
        assert_eq!(super::remote_commands(Remote::SeekTo(-1.0), &video), []);
        let live = Status::default();
        assert_eq!(super::remote_commands(Remote::SeekTo(10.0), &live), []);
        assert_eq!(super::remote_commands(Remote::SeekBy(10.0), &live), []);
    }

    #[test]
    fn raising_the_volume_from_the_desktop_unmutes() {
        let muted = Status {
            muted: true,
            ..Status::default()
        };
        assert_eq!(
            super::remote_commands(Remote::SetVolume(50.0), &muted),
            [
                PlayerCommand::SetMute(false),
                PlayerCommand::SetVolume(50.0)
            ]
        );
        assert_eq!(
            super::remote_commands(Remote::SetVolume(0.0), &muted),
            [PlayerCommand::SetVolume(0.0)]
        );
    }
}
