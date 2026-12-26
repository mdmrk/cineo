# Known limitations

Limitations of the released software. Each entry says:
- what is affected (with a link to code),
- what does not work,
- why,
- what happens instead,
- what would remove the limitation.

Fix an entry and delete it in the same change.

Format:

```
### <Area>: <short title>
- Where: [path](../path)
- Gap: …
- Why: …
- Instead: … (observable behavior today)
- Exit: … (what would fix it)
```

## Entries

### Remote control: without sync, a new address or port needs a new scan
- Where: [remote.rs](../crates/cineo-desktop/src/app/remote.rs),
  [server.rs](../crates/cineo-net/src/remote/server.rs)
- Gap: a phone paired by QR code keeps the address and port it paired
  with. When the computer gets another address from the router, or port
  18765 is taken and another one is used, the phone cannot find it. With
  sync, the new address arrives only at the phone's next pull (when the
  app comes to the foreground, or every 10 minutes).
- Why: the only discovery is through sync; mDNS would not cross the
  owner's two subnets.
- Instead: the remote screen says the computer cannot be reached;
  scanning the QR code again, or "Sync now", fixes it.
- Exit: announce the computer with mDNS (`_cineo._tcp`) as well, for
  phones on the same subnet without sync.

### Remote control: the phone does not see why a sent stream waits
- Where: [playback.rs](../crates/cineo-core/src/app/playback.rs)
  (`play_sent`)
- Gap: a torrent sent to a computer whose user has not accepted the P2P
  notice, or a stream it refuses, gives the phone no message; the phone
  opens the remote, which says nothing is playing, and its bar shows
  nothing.
- Why: the answer is the computer's status, which has no field for a
  waiting prompt or a notice.
- Instead: the computer shows its P2P notice or the reason.
- Exit: add the computer's pending prompt and last notice to `Status`.

### Remote control: one computer paired by code
- Where: [store.rs](../crates/cineo-store/src/store.rs) (`remote_peer`)
- Gap: the phone keeps one computer paired by code; pairing another
  replaces it. Computers found through sync are not limited.
- Why: the store holds one row for the paired computer.
- Instead: computers in the same sync space appear by themselves.
- Exit: keep a list of paired computers.

### Remote control: firewalls are left to the user
- Where: [server.rs](../crates/cineo-net/src/remote/server.rs)
- Gap: a firewall on the computer (Windows Defender Firewall, macOS's
  application firewall, `ufw` or `firewalld` on Linux) can drop the
  phone's requests. On the owner's Linux desktop `ufw` did, 2026-11-27.
- Why: changing firewall rules needs administrator rights.
- Instead: the desktop's Settings says to allow Cineo through the
  firewall and names the port; the phone says the computer cannot be
  reached. On Linux with `ufw`: `sudo ufw allow 18765/tcp`.
- Exit: detect a blocked port with a request to the computer's own LAN
  address and say so on the desktop.

### Remote control: the desktop answers with the status before the command
- Where: [remote.rs](../crates/cineo-desktop/src/app/remote.rs)
- Gap: the answer to a command is the status from before the UI thread
  applied it.
- Why: commands run on the UI thread; the listener answers at once from
  the last published status instead of waiting for a frame.
- Instead: the phone shows the command's result at once and keeps it
  until an answer shows it or 2 s pass, and asks again 0.4 s after each
  command.
- Exit: let the listener wait for the status published after the command.
  That alone fixes pause, speed and subtitle delay; volume, mute, seeks
  and tracks reach the status only when mpv reports them (VERIFIED:
  `cineo-player/src/embedded/mod.rs`, `send`), so they need the player's
  property events too.

### Remote control: commands need a frame on the desktop
- Where: [remote.rs](../crates/cineo-desktop/src/app/remote.rs)
- Gap: a command runs only when egui draws the next frame. A hidden or
  minimized window on some compositors draws no frames.
- Why: the player belongs to the UI thread, as for media keys.
- Instead: the command waits until the window draws again (not seen on a
  real desktop).
- Exit: run player commands from the listener when the window is not
  drawing.

### Android: Android 17 network rules not seen on a device
- Where: [AndroidManifest.xml](../android/app/src/main/AndroidManifest.xml),
  [LocalNetwork.kt](../android/app/src/main/java/io/github/mdmrk/cineo/ui/LocalNetwork.kt)
- Gap: with target API 37, Android requires `ACCESS_LOCAL_NETWORK` for LAN
  traffic. Google's page does not say whether loopback is local network;
  the torrent engine hands the stream to mpv through 127.0.0.1
  ([engine.rs](../crates/cineo-stream/src/engine.rs)). Torrent peers on the
  LAN are reached only if the permission was granted through the private
  network setting. Certificate transparency, on by default for target 37,
  may also apply to rustls-platform-verifier's calls into the platform
  trust manager (UNKNOWN).
- Why: no Android 17 device or emulator was available; the Redmi 9 runs
  Android 13.
- Instead: on Android 13 nothing changed (seen 2026-11-27); on Android 17
  torrent playback and HTTPS to addons are expected to work (INFERRED).
- Exit: play a torrent and an HTTPS addon on an Android 17 device or
  emulator, with and without the permission.

### Sync: no push on exit
- Where: [app/sync.rs](../crates/cineo-core/src/app/sync.rs) (`after`)
- Gap: an edit made less than a minute before closing Cineo, or progress
  less than five minutes old while playing, is not pushed on exit.
- Why: the owner chose not to delay closing for a network round
  (ADR-0043, 2026-11-27).
- Instead: the edit is saved locally and goes out on the next start.
- Exit: a push on exit with a short timeout, if wanted.

### Sync: whole-item conflicts
- Where: [replica.rs](../crates/cineo-core/src/sync/replica.rs) (`merge`)
- Gap: when two devices change the same library item before syncing,
  the later change wins as a whole; fields are not merged.
- Why: one record per item keeps the model small (ADR-0043).
- Instead: for example, a favourite set on one device can be lost if
  another device saved progress on the same item later.
- Exit: per-field records or stamps, with a new record format.

### Sync: the server can withhold or replay records
- Where: [client.rs](../crates/cineo-net/src/sync/client.rs)
- Gap: records are sealed and authenticated one by one, but nothing
  proves that the server returned all of them or the newest ones.
- Why: ADR-0043 accepts it to keep the server and the protocol small.
- Instead: a dishonest or broken server can hide changes or serve old
  ones; it cannot read, forge or move them. A stale record loses to a
  newer local edit but can mislead a newly paired device.
- Exit: a signed, versioned index of the space checked by every device.

### Sync: approximate rate limits on the Worker
- Where: [worker_host.rs](../crates/cineo-sync-server/src/worker_host.rs)
- Gap: the Worker's limits use Cloudflare's Rate Limiting bindings, which
  count per location and let short bursts through. Whether the free plan
  stops requests that use more than 10 ms of CPU is UNKNOWN; measured
  peaks reach 23 ms (ADR-0043, §6).
- Why: these bindings are the only built-in rate limiter on Workers.
- Instead: a burst can get more than 120 requests a minute through (500
  quick requests drew 12 refusals, 2026-11-27); an over-limit request
  gets 429, and the app shows the server as busy and tries again later.
- Exit: a Durable Object per space, or the paid plan's CPU limits. New
  spaces also cost a 20-bit proof of work, which slows CPUs but not GPUs.

### Sync: the Worker reads a body without a length before checking its size
- Where: [worker_host.rs](../crates/cineo-sync-server/src/worker_host.rs) (`fetch`)
- Gap: a request without `Content-Length` (a chunked body) is read whole
  by `req.bytes()` before it is compared with the 256 KiB batch limit.
  The native host stops reading at the limit (`Limited`).
- Why: the Worker code builds only for wasm32, so the native tests do not
  reach it, and a streamed read could not be tested here.
- Instead: such a request still gets 413, but only after its whole body is
  in memory. How large a body Cloudflare lets through, and what happens
  to the isolate near its memory limit, are UNKNOWN.
- Exit: read `req.stream()` and stop at the limit, with a test that runs
  in a Worker runtime.

### Sync: a device with a wrong clock cannot sync
- Where: [handler.rs](../crates/cineo-sync-server/src/handler.rs) (`authenticate`)
- Gap: a signed request whose time is more than 10 minutes from the
  server's clock is refused with 401.
- Why: the time bounds how long a captured request can be replayed
  (ADR-0043, §4).
- Instead: sync stops on that device with "the server answered HTTP 401"
  until its clock is right; nothing is lost locally.
- Exit: let the client correct its offset from the server's `Date`
  header and retry once, and word the failure as a clock problem.

### Subtitles: no video hash or size from the player
- Where: [playback.rs](../crates/cineo-core/src/app/playback.rs) (`subtitle_groups`)
- Gap: the `subtitles` request's `videoHash`, `videoSize` and `filename`
  come only from the stream's `behaviorHints`. The reference client also
  uses values its player reports (an OpenSubtitles hash from its streaming
  server, the file size and name).
- Why: computing the hash needs the first and last 64 KiB of the file
  (from `cineo-stream` for torrents, or range requests for HTTP), which is
  not built.
- Instead: for streams without hints, subtitle addons are asked by video id
  only, so hash-matched results (exact sync) are missing.
- Exit: report the file size and name from the player or the engine, and
  compute the OpenSubtitles hash in `cineo-stream`.

### Embedded player: subtitles under the controls
- Where: [player/mod.rs](../crates/cineo-desktop/src/player/mod.rs)
- Gap: subtitles stay at their position while the controls are shown and
  can sit under the bottom bar.
- Why: moving subtitles needs a `sub-margin-y` change tied to the
  controls' visibility, which was not built.
- Instead: subtitles can be covered for up to 2.5 s after input.
- Exit: adjust `sub-margin-y` when the controls show and hide.

### Embedded player: next-episode card hidden in small windows
- Where: [player/bars.rs](../crates/cineo-desktop/src/player/bars.rs) (`next_popup`)
- Gap: the card needs about 260×170 between the top and bottom bars; in a
  smaller player it is not shown.
- Why: its contents are laid out at fixed offsets for the full-size card.
- Instead: the countdown still runs and binge-watching still starts the next
  episode; the bottom bar's next-episode button stays while it fits.
- Exit: lay the card out to its size, with a compact variant.

### Embedded player: VA-API interop not seen working
- Where: [render.rs](../crates/cineo-player/src/embedded/render.rs)
- Gap: the render context now gets the window's Wayland or Xlib display,
  which mpv's VA-API interop needs; that it then decodes in hardware is
  UNKNOWN (not run). XCB-only X11 sessions get no display.
- Exit: check `hwdec-current` in the stats overlay on Intel/AMD under
  Wayland and X11.

### Linux: the built-in libmpv seen on one system only
- Where: [build.rs](../crates/cineo-player/build.rs),
  [built_in.rs](../crates/cineo-player/src/embedded/ffi/built_in.rs)
- Gap: the same libraries decoded with VA-API and played sound in a test
  program on Arch with an AMD GPU (2026-12-08). Playback in the Cineo
  window, other distros, Intel and NVIDIA are UNKNOWN. DASH manifests do not
  play (no libxml2).
  Cineo does not start on a system without libpulse, libasound, libEGL,
  libva, libva-drm or libfontconfig. Sound goes through ALSA, then `pulse`
  with `pulse-latency-hacks=no` (ADR-0048); smooth video is VERIFIED on
  PipeWire 1.6 with pipewire-alsa only. A PulseAudio server, and a system
  whose ALSA default is the sound card itself rather than a sound server's
  plugin, are UNKNOWN: there ALSA may hold the card while Cineo plays
  (INFERRED).
- Instead: a `libmpv.so.2` next to the executable replaces the built-in one.
- Exit: play a stream in the release build on Ubuntu, Fedora and NVIDIA.

### Embedded player: GL thread assumption
- Where: [app/mod.rs](../crates/cineo-desktop/src/app/mod.rs)
- Gap: the renderer is created and freed inside eframe's `logic`/`ui`/
  `on_exit`, which assumes the window's GL context is current there
  (INFERRED from eframe's single-window glow integration). A test build
  that created it at startup and freed it in `ui` worked under Wayland and
  X11 (VERIFIED 2026-10-07).
- Why: eframe exposes the GL context only inside those callbacks.
- Instead: it works on the tested sessions; other GL drivers are UNKNOWN.
- Exit: create and free the renderer from a callback eframe documents as
  having the context current.

### Embedded player: the renderer's safe API trusts its caller
- Where: [render.rs](../crates/cineo-player/src/embedded/render.rs)
- Gap: `Display` holds any non-null pointer, `ProcAddress` may return any
  pointer, and `Renderer` is `Send` and `Sync`, yet `draw` and dropping it
  need the GL context current on the calling thread. Safe code can
  therefore hand libmpv a bad pointer or free the renderer on the wrong
  thread (VERIFIED by reading the code; no such misuse exists today).
- Why: making these `unsafe fn` would need `unsafe` in `cineo-desktop`,
  which forbids it ([SECURITY.md](SECURITY.md#unsafe-code)).
- Instead: the only caller passes the display from eframe's window
  handle and glow's loader, and keeps the renderer on the GL thread
  (entry above).
- Exit: an ADR that allows one `unsafe` call at the desktop's GL
  integration, or a renderer type that can only be built and used from
  eframe's GL callbacks.

### Streaming engine: UDP trackers and the DHT bypass the address filter
- Where: [engine.rs](../crates/cineo-stream/src/engine.rs)
- Gap: a UDP tracker given by host name may resolve to a private address
  and still be contacted; this includes the eight built-in fallback
  trackers (ADR-0026). DHT traffic (UDP) is not filtered either; the peer
  addresses it returns are (ADR-0026).
- Why: SOCKS5 `CONNECT` covers TCP only, and librqbit 9.1.0 sends UDP
  tracker and DHT packets from its own sockets (INFERRED from its source:
  `librqbit-tracker-comms` `tracker_comms_udp.rs`).
- Instead: HTTP trackers are filtered by the proxy, peer addresses by
  librqbit's blocklist; trackers on a literal non-public IP are dropped
  from the magnet.
- Exit: resolve UDP tracker host names ourselves and drop non-public ones,
  or an upstream hook for UDP destinations; for the DHT, an upstream
  address filter.

### Streaming engine: a cancelled open can leave a torrent running
- Where: [app/mod.rs](../crates/cineo-desktop/src/app/mod.rs) (`start_torrent`),
  [engine.rs](../crates/cineo-stream/src/engine.rs) (`open`, `stop`)
- Gap: a stop or a new start cancels an `open` still in progress. If that
  happens after librqbit added the torrent, the torrent stays in the
  session until the next `open` or `stop`, which delete every torrent in
  the session. With a window it is added unpaused, so until then it keeps
  peer connections and DHT and tracker lookups, but downloads no piece
  because no stream reads it (INFERRED from the code; not observed).
  Without a window it stays paused.
- Why: cancelling is what keeps a stuck metadata lookup from blocking the
  next torrent; not pausing keeps the peers found for the metadata.
- Instead: the next `open` or `stop` removes it and its files.
- Exit: delete the torrent from the session when the `open` is cancelled.

### Streaming engine: torrent data can exceed its window
- Where: [memory.rs](../crates/cineo-stream/src/memory.rs), [storage.rs](../crates/cineo-stream/src/storage.rs) and
  `torrent_state/live/mod.rs` in our librqbit fork
  ([commit b815c324](https://github.com/mdmrk/rqbit/commit/b815c324922179f7693f506bb9499430bedd9907), ADR-0019)
- Gap: only validated pieces count toward the window. Pieces in flight
  come on top, and a partial piece whose peer died and that no stream
  needs again stays in memory or on disk until the torrent stops. A piece forgotten
  while it waits in a peer's upload queue cannot be read, and that peer is
  disconnected (INFERRED from the code).
- Why: librqbit tells the storage nothing when a piece is abandoned, and
  its upload path treats a failed read as fatal for the connection.
- Instead: in-flight pieces are a few per peer; abandoned ones are
  usually near the playback position and get downloaded again. A
  disconnected peer is retried with backoff.
- Exit: a librqbit hook for abandoned pieces, and skipping unreadable
  upload requests instead of disconnecting.

### Streaming engine: a seek throws away partial pieces
- Where: `torrent_state/live/mod.rs` (`abandon_unwanted_pieces`) and
  `piece_tracker.rs` (`abandon_piece`) in our librqbit fork
  ([commit 8981a054](https://github.com/mdmrk/rqbit/commit/8981a0549427666a58f394d6b310d67315669f28))
- Gap: a piece given up after a seek loses the chunks it already had,
  so a seek back downloads it whole again. A peer that ignores `cancel`
  (librqbit before the fork's `d8a64df8` does) still sends the chunks
  asked for, which are dropped, before it serves the new position. A
  piece whose chunk is being written at that moment is not given up.
  How peers of other clients react is not seen with a real swarm.
- Why: keeping partial pieces needs them counted in the window
  ("torrent data can exceed its window" above).
- Instead: only pieces outside every stream's span are given up, and
  only when a stream seeks or closes.
- Exit: keep the chunks of a given-up piece while the window has room.

### Streaming engine: the measured bitrate includes mpv's overhead
- Where: [events.rs](../crates/cineo-player/src/embedded/events.rs) (`parse_buffered_bitrate`),
  [torrent.rs](../crates/cineo-core/src/app/torrent.rs) (`Lookahead`)
- Gap: the bitrate used to size a torrent refill comes from mpv's
  `fw-bytes`, which adds per-packet overhead and leaves out tracks that
  are not selected. libmpv 0.41 reported 24.5 kB/s for a 16 kB/s WAV
  (2026-11-15); how far it is off for video is UNKNOWN. The value sent
  with a buffer report is the one of the previous cache state.
- Why: mpv exposes no byte position for the end of its buffer.
- Instead: the larger of this and the average bitrate is used, so a
  refill is never smaller than before; it can download somewhat more
  than 120 s ahead, up to three quarters of the window.
- Exit: measure from the engine's own read position and mpv's
  `demuxer-cache-time`.

### Streaming engine: the download pace is not tuned
- Where: [torrent.rs](../crates/cineo-core/src/app/torrent.rs) (`Lookahead`),
  [engine.rs](../crates/cineo-stream/src/engine.rs) (`set_download_pace`)
- Gap: a refill is paced at twice the bitrate once mpv holds 30 s
  (ADR-0023). Both numbers are a first choice; whether playback stalls
  more or less with them than with unpaced bursts is UNKNOWN. The pace
  follows the bitrate of the last buffer report, which includes mpv's
  overhead (entry above).
- Why: no measurement with a real swarm yet.
- Instead: under 30 s there is no pace, and the pace is never under
  256 KiB/s.
- Exit: compare stalls and refill times with the manual torrent test and
  adjust.

### Streaming engine: shared urgent pieces waste some bandwidth and blame
- Where: `crates/librqbit/src/piece_tracker.rs` and
  `torrent_state/live/mod.rs` in our librqbit fork
  ([commit be52c57a](https://github.com/mdmrk/rqbit/commit/be52c57a0d6c85d6d35467a2c8d5d60f66924aea), ADR-0016;
  [commit 61df00c5](https://github.com/mdmrk/rqbit/commit/61df00c5a02f1fb83926204290150de67b839fc4) and
  [fb5c11db](https://github.com/mdmrk/rqbit/commit/fb5c11db65825d46f4e744d871db5254c7edde9e), ADR-0051)
- Gap: up to three peers download each of the next four pieces a stream
  needs, and any number the piece a stream waits for. Peers ask for
  different chunks until each missing chunk is asked for; after that a
  peer may ask again for one another peer asked for, and both arrive.
  When a piece completes, the other peers are not sent BitTorrent
  `cancel` messages, so their chunks still arrive and are dropped. If a
  shared piece fails its hash check, the peer that completed it is
  disconnected, though a helper may have sent the bad chunk (INFERRED
  from the code). How much is wasted with a real swarm is UNKNOWN.
- Why: upstream librqbit sends no cancellations when a piece completes
  either; tracking which peer wrote each chunk is a larger change.
- Instead: duplicates only start once every missing chunk is asked for,
  and each peer asks for a chunk at most once; a failed piece is
  downloaded again.
- Exit: send `cancel` to helpers on completion; remember the writer of
  each chunk of a shared piece.

### Streaming engine: the resume point is a guess
- Where: [torrent.rs](../crates/cineo-core/src/app/torrent.rs) (`prefetch_offsets`),
  [engine.rs](../crates/cineo-stream/src/engine.rs) (`prefetch`)
- Gap: the pieces fetched ahead for a resume are where the saved position
  would fall at a constant bitrate. A variable bitrate can put mpv's seek
  more than a piece away, and then that wait is not overlapped. The last
  piece is fetched even for files mpv does not read at their end.
- Why: the byte of a time is only known from the file's index, which mpv
  reads after the start of the file arrives.
- Instead: the estimated piece is fetched; a wrong guess is downloaded
  for nothing and the right piece waits like before.
- Exit: read the container index in the engine, or ask mpv for the byte
  of the seek before it reads it.

### Streaming engine: ringbuf advisory ignored
- Where: `librqbit-utp` 0.7.0 → `ringbuf` 0.4.8; `.cargo/deny.toml`
- Gap: RUSTSEC-2026-0293 (double free when an element's `Drop` panics) is
  ignored; the fix is in `ringbuf` 0.5.2, which `librqbit-utp` does not use.
- Why: no newer `librqbit-utp` (0.7.0 is the latest, 2026-10-07).
- Instead: not reachable (VERIFIED from its source): it stores only `u8`,
  which has no `Drop`.
- Exit: drop the ignore once `librqbit-utp` moves to `ringbuf` 0.5.2+.

### Store: no in-app recovery from a corrupt database
- Where: [store.rs](../crates/cineo-store/src/store.rs)
- Gap: a corrupt `cineo.db` makes every persistence command fail.
- Why: silently replacing it would lose the user's library.
- Instead: the error explains it; the user moves `<data dir>/cineo.db`
  away and Cineo starts fresh.
- Exit: a GUI prompt that renames the file aside and starts fresh.

### Desktop: no diagnostics view
- Where: [logging.rs](../crates/cineo-desktop/src/logging.rs)
- Gap: there is no page that shows the log or the state of the app.
- Why: it would be a new page.
- Instead: `<data dir>/cineo.log` holds the warnings of each run.
- Exit: a diagnostics page.

### Desktop: the image cache has no controls
- Where: [image_disk.rs](../crates/cineo-desktop/src/image_disk.rs)
- Gap: there is no button to clear it, its 30 days and 256 MiB were not
  measured and cannot be changed, it ignores the server's cache headers, and
  it is trimmed only at start, so one session can pass the limit.
- Why: the first slice only stops downloading the same posters every run.
- Instead: delete `<cache dir>/images`; a changed poster shows at most
  30 days after it was downloaded.
- Exit: a "clear cache" action in Settings, and revalidation with `ETag`.

### Desktop: private networks are allowed for every addon or none
- Where: [main.rs](../crates/cineo-desktop/src/main.rs)
- Gap: self-hosted addons need `--allow-private-network` or the "Allow
  local network addresses" setting, which applies to every addon; there
  is no per-addon trust.
- Why: per-addon trust needs a prompt at install time and a stored flag.
- Instead: blocked addons fail to install with "blocked by network policy".
- Exit: a trust flag set at install time with a clear prompt.

### Store: manifests are not cached
- Where: [migrate.rs](../crates/cineo-store/src/migrate.rs) (only
  transport URLs are stored)
- Gap: at startup every installed addon's manifest is fetched again; an
  addon that is offline is reported and missing until the next start.
- Why: the core's `Restore` action takes URLs only.
- Instead: `State.notice` reports the addon that failed to load.
- Exit: store the last good manifest and restore from it.

### Addon lists: only lists of type `all`, no logos
- Where: [plan.rs](../crates/cineo-core/src/app/plan.rs) (`addon_list_targets`),
  [addons.rs](../crates/cineo-desktop/src/view/addons.rs) (`addon_lists`)
- Gap: `addonCatalogs` of other types (Cinemeta also has `movie`, `series`,
  `channel`, …) are not offered, there is no search in a list, and listed
  addons show no logo.
- Why: it mirrors Stremio's default view; Cinemeta's `all`
  lists already contain every addon of its typed lists (VERIFIED against
  the live lists, 2026-10-10).
- Instead: one chip per `all` list; each addon shows name, version, host,
  description and badges.
- Exit: a type filter over the same `addonCatalogs`, and logos through the
  existing image loader.

### Desktop UI: no right-to-left UI languages, and CJK needs an installed font
- Where: [i18n.rs](../crates/cineo-desktop/src/i18n.rs),
  [assets/i18n](../crates/cineo-desktop/assets/i18n)
- Gap: the UI is offered in English, Spanish (Spain and Latin America),
  Russian, Italian, German, French, Brazilian Portuguese, Simplified
  Chinese, Japanese and Korean only. Portugal gets Brazilian Portuguese, and
  Traditional Chinese systems get Simplified Chinese. Simplified Chinese was
  translated on 2026-11-08, Japanese and Korean on 2026-11-28; none has been
  reviewed by a native speaker.
  CJK glyphs are not bundled: without a CJK font installed, Chinese,
  Japanese and Korean text, and the names of those languages in the picker,
  draw as boxes.
  Right-to-left languages cannot be added.
  Numbers are formatted the same way in every locale (`1.5`, not `1,5`).
  Counted messages are worded as "label: number" (ADR-0021), although the
  gettext catalogs could now hold plural forms (ADR-0034).
  Technical details from IO layers stay in English inside a translated
  sentence.
- Why: egui does not shape right-to-left text, the bundled fonts cover
  Latin and Cyrillic only (a CJK font would add megabytes), and nothing formats
  numbers per locale.
- Instead: other system locales fall back to English.
- Exit: wait for bidi support in egui, and
  give IO errors typed kinds that the UI can word.

### Desktop UI: no app icon on Wayland
- Where: [brand.rs](../crates/cineo-desktop/src/brand.rs), `app::run`
- Gap: the window icon is set through `ViewportBuilder::with_icon`.
  Wayland has no protocol for an app to set its own window icon; the
  compositor takes it from a `cineo.desktop` entry matching the `cineo`
  app id. `install.sh` installs that entry and the icon under the hicolor
  theme; a binary started any other way shows a generic icon on Wayland
  (INFERRED from winit's platform notes).
- Why: there is no Wayland protocol for it.
- Instead: X11 gets the icon from the window.
- Exit: none; install with `install.sh`.

### Desktop UI: rows scroll sideways only with Shift, a touchpad or arrows
- Where: [cards.rs](../crates/cineo-desktop/src/view/cards.rs) (`poster_strip`)
- Gap: a plain mouse wheel over a poster row scrolls the page, not the row.
- Why: egui gives the wheel to one scroll area; the page wins so vertical
  browsing never gets stuck on a row.
- Instead: arrow buttons appear on hover; Shift+wheel and touchpads scroll
  rows directly.
- Exit: none planned; this is the intended behavior unless users ask
  otherwise.

### Desktop UI: the texture budget is an estimate
- Where: [images.rs](../crates/cineo-desktop/src/images.rs) (`TEXTURE_BUDGET`)
- Gap: covers past 256 MiB of textures are forgotten, least recently
  painted first. That value was not measured, and the size is computed
  from the decoded image with a mipmap chain, not asked from the GPU.
  The player's logo is drawn elsewhere and is not counted. A cover that was
  forgotten and comes back fades in again.
- Why: egui does not report texture memory to image loaders.
- Instead: what is on screen is always kept, even over the budget.
- Exit: measure a long session and set the budget from it.

### Desktop UI: off-screen stream cards and listed addons are not in the accessibility tree
- Where: [view/](../crates/cineo-desktop/src/view) (`stream_group`,
  `addon_lists`)
- Gap: stream cards and addon list rows outside the scrolled view are
  skipped, so screen readers see only the ones on screen.
- Why: laying out every card made each frame of a 300-stream list take
  3.2 ms instead of 0.15 ms.
- Instead: scrolling brings the others into the tree.
- Exit: report skipped rows to AccessKit with their remembered rect.

### Player settings: pause on minimize depends on frames while minimized
- Where: [app/playback.rs](../crates/cineo-desktop/src/app/playback.rs) (`pause_on_minimize`)
- Gap: the check runs in eframe's `logic`, once per frame. Whether frames
  still run while the window is minimized is UNKNOWN per compositor
  (Wayland compositors may stop them).
- Why: eframe reports `minimized` through viewport info only.
- Instead: if no frame runs after minimizing, the video keeps playing until
  the window is shown again, and then it pauses.
- Exit: react to the window event directly.

### Desktop: failed loads are retried only after waking
- Where: [app/mod.rs](../crates/cineo-desktop/src/app/mod.rs) (`WakeRetry`)
- Gap: failed loads are asked for again once, 5 s after the computer wakes.
  That delay was not measured, and a network slower to return leaves them
  failed. Losing and regaining the network without sleeping is not noticed.
  Waking is reported on Linux and Windows only by `fastframe-power`, and
  no test runs on a real sleep.
- Why: the desktop gets a wake event, but no network-change event on Linux.
- Instead: they stay failed until they are next requested, at the latest
  on the next start.
- Exit: a network-change signal per platform, with retries while it is down.

### macOS: nothing has run on a Mac
- Where: every `cfg(target_os = "macos")` path and `scripts/package.sh macos` (ADR-0035)
- Gap: no one has opened the app. The window, playback over
  the OpenGL render API, `hwdec=auto-safe`, Now Playing, keep-awake and the
  `~/Library` folders are UNKNOWN.
- Why: there is no Mac in development.
- Instead: macOS is marked Untested in COMPATIBILITY.md.
- Exit: run the [manual test](DEVELOPMENT.md#manual-gui-test) on a Mac and
  record the results.

### macOS: a missing CI runner blocks the release
- Where: [ci.yml](../.github/workflows/ci.yml)
- Gap: `publish` needs the macOS `check` and `build` jobs. On 2026-12-08 and
  2026-12-10 GitHub assigned no `macos-latest` runner within 15 minutes and
  cancelled them ("The job was not acquired by Runner of type hosted"), so
  nothing was published.
- Why: GitHub names limited macOS arm64 capacity as the cause; it is not in
  our hands.
- Instead: re-run the cancelled jobs from the run's page.
- Exit: runs over some weeks without cancelled macOS jobs, or a release that
  can go out without the `.dmg`.

### macOS: links are not handled
- Where: [register.rs](../crates/cineo-desktop/src/register.rs), [Info.plist](../scripts/macos/Info.plist)
- Gap: macOS delivers `stremio://` and `cineo://` links as Apple Events.
  Cineo installs no handler and declares no URL schemes.
- Why: a handler needs `unsafe` Objective-C calls, forbidden in the desktop
  shell (ADR-0035).
- Instead: the setting is hidden on macOS; links open in whichever app
  claims the scheme.
- Exit: take URL events from a safe crate, then declare `CFBundleURLTypes`.

### macOS: the app is not notarized
- Where: `scripts/package.sh macos`
- Gap: the bundle is signed ad hoc. Gatekeeper blocks the first open of
  the downloaded app until the user allows it.
- Why: there is no Apple Developer account.
- Instead: the README explains how to open it.
- Exit: sign with a Developer ID and notarize in CI.

### Windows and macOS: the built-in libmpv has never played
- Where: [build.rs](../crates/cineo-player/build.rs)
- Gap: on Windows it builds and links in CI (v1.13.1, 2026-12-11), but the
  `real_libmpv_*` tests run only on Linux and nobody has played a video
  with it. On macOS it passed `check` and `build` in CI on 2026-12-08, in
  separate runs; the versions of 2026-12-26 have not been built there or on
  Windows yet (UNKNOWN).
- Why: the owner removed the prebuilt libmpv first (2026-12-08).
- Exit: a played video on each; green `check` and `build` jobs on both.

### Linux: an in-app update keeps the old license texts
- Where: [self_update.rs](../crates/cineo-desktop/src/self_update.rs) (`install`), [install.sh](../scripts/install.sh)
- Gap: `install.sh` writes the license texts to `$XDG_DATA_HOME/doc/cineo`;
  an in-app update replaces only the executable (ADR-0041).
- Why: they live away from the executable and `install.sh` writes them
  only when `unzip` is installed; Cineo has no zip reader.
- Instead: the texts stay at the installed version until `install.sh`
  runs again.
- Exit: replace them from `cineo-licenses.zip` during the update.

### Windows: nothing has run on a Windows machine
- Where: every `cfg(windows)` path (ADR-0027)
- Gap: CI compiles and tests on `windows-latest`, and the app starts under
  wine, but no one has started it on real Windows. Playback over the OpenGL
  render API, `hwdec=auto-safe`, the loopback link handover, `reg.exe` registration,
  SMTC, keep-awake and `install.ps1` are UNKNOWN.
- Why: there is no Windows machine in development.
- Instead: Windows is marked Untested in COMPATIBILITY.md.
- Exit: run the [manual test](DEVELOPMENT.md#manual-gui-test) on Windows
  10 and 11 and record the results.

### Windows: the installed version shown goes stale after an in-app update
- Where: [windows-setup.iss](../scripts/windows-setup.iss),
  `self_update.rs` in `cineo-desktop`
- Gap: the in-app update replaces the executable but not the version the
  setup program wrote to the registry, so Windows' installed apps and
  `winget list` keep showing the version that was installed (INFERRED).
- Why: the update does not know how Cineo was installed (ADR-0054).
- Instead: Cineo itself shows its real version, and `winget upgrade --all`
  leaves it out.
- Exit: write `DisplayVersion` after an update when the entry exists.

### Windows: private files rely on the profile's ACL
- Where: `create_private_dir` in `cineo-store` and `cineo-stream`,
  `subtitles.rs` in `cineo-player`
- Gap: on Unix these directories and files get mode 0700/0600; on Windows
  they inherit the ACL of `%APPDATA%` or `%LOCALAPPDATA%`, which is private
  to the user by default but not checked.
- Why: setting an explicit ACL needs `unsafe` Win32 calls.
- Instead: a changed profile ACL is inherited as is.
- Exit: set an owner-only DACL on creation and test it on Windows.

### Desktop: the screen stays awake only through `org.freedesktop.ScreenSaver`
- Where: [keep_awake.rs](../crates/cineo-desktop/src/keep_awake.rs)
- Gap: while a video plays, Cineo inhibits the screen saver only over the
  session D-Bus `org.freedesktop.ScreenSaver` interface. There is no
  Wayland `idle-inhibit` and no XDG portal `Inhibit` for the screen, and
  nothing tests it against a real desktop. `fastframe-power` only blocks idle
  system sleep, not the screen turning off.
- Why: the interface covers KDE Plasma and GNOME with one D-Bus call. With
  the libmpv render API, mpv does not do this itself (INFERRED).
- Instead: on a desktop without the interface, a warning is logged and the
  screen may sleep during playback.
- Exit: add the Wayland `idle-inhibit` protocol on the window surface, and
  test it on the desktops Cineo targets.

### Desktop: the data of earlier versions is not moved
- Where: [dirs.rs](../crates/cineo-desktop/src/dirs.rs)
- Gap: since ADR-0034 the database is in `~/.local/state/cineo` (Linux)
  and `%LOCALAPPDATA%\Cineo\data` (Windows). Addons, library and settings
  in `~/.local/share/cineo` or `%APPDATA%\Cineo\data` are not read, so an
  upgraded install starts empty.
- Why: the owner chose not to move or copy them (2026-11-12).
- Instead: pass `--data-dir` with the old folder, or move `cineo.db` into
  the new one with Cineo closed.
- Exit: move the old folder on the first start when the new one does not
  exist.

### Desktop: MPRIS has no next or previous
- Where: [media_keys.rs](../crates/cineo-desktop/src/media_keys.rs)
- Gap: the media controls offer play, pause, stop, raise, seek, position and
  volume, with the title and length as metadata. They have no next or
  previous, and nothing tests them against a real desktop or a real headset.
- Why: next episode needs the player's next-up state in the controls.
- Instead: next and previous are shown as unavailable.
- Exit: add next episode, and a test that talks to the service over a
  private bus.

### Android: the language follows the system only
- Where: [res](../android/app/src/main/res) (`values-*/strings.xml`)
- Gap: the Android UI has the desktop's eleven languages, but no Language
  setting: Android picks the strings from the system language, or from
  the system's per-app language on Android 13 and later. Its texts
  are a copy of the desktop's translations (`crates/cineo-desktop/assets/i18n/`)
  plus strings and plurals of its own, translated on 2026-11-05 (Japanese
  and Korean on 2026-11-28) and not reviewed by a native speaker; nothing keeps the two copies in step.
- Why: the desktop's catalogs are compiled into the Rust UI; Android needs
  its own string resources.
- Instead: a user whose system language is not one of the eleven sees
  English. `TranslationsTest` checks that every language has every string
  with the same arguments as English.
- Exit: an in-app language choice for Android 12 and lower
  (`AppCompatDelegate` locales), and one source for both UIs' texts.

### Android: mpv's quality rendering shows a black picture
- Where: [mod.rs](../crates/cineo-player/src/embedded/mod.rs) (`SURFACE_OPTIONS`)
- Gap: on a Redmi 9 (Mali-G52, GLES 3.2) mpv's default `vo=gpu` rendering
  draws nothing; only turning off dithering, linear-light and correct
  downscaling and the non-bilinear scalers together shows the picture
  (seen 2026-11-03). Which shader stage fails is UNKNOWN.
- Why: not investigated further.
- Instead: surface playback uses `profile=fast` (bilinear, no dithering).
- Exit: find the failing stage on Mali, or test `vo=gpu-next`.

### Android: HEVC 10-bit decodes in software and draws in 8-bit
- Where: [mod.rs](../crates/cineo-player/src/embedded/mod.rs) (`SURFACE_OPTIONS`)
- Gap: on a Redmi 9 MediaTek's HEVC decoder fails on 10-bit video
  (`OMX.MTK.VIDEO.DECODER.HEVC` `ERROR(0x80001005)`), so mpv decodes it in
  software, which may not keep up with real 1080p content (only a test
  pattern was tried, 2026-11-05). The Mali GPU has no 16-bit UNORM
  textures, so mpv would draw 10-bit frames through the shader path that
  shows a black picture (entry above); `vf=format=fmt=yuv420p` converts
  software frames to 8-bit 4:2:0 on the CPU first, losing the extra
  precision and adding CPU work. Hardware frames pass through unchanged.
- Why: the picture was black for every 10-bit HEVC release (seen with
  Torrentio's x265 encodes).
- Exit: fix the shader path on Mali (entry above) and drop the conversion;
  try whether another MediaTek decoder setting accepts Main10.

### Android: torrents use mobile data and battery without limits
- Where: [shell/mod.rs](../crates/cineo-android/src/shell/mod.rs),
  [PlaybackService.kt](../android/app/src/main/java/io/github/mdmrk/cineo/PlaybackService.kt)
- Gap: a torrent streams over any network, mobile data included, and
  keeps DHT and uploads on with the desktop's defaults; how much battery
  and data this uses on a phone is UNKNOWN.
- Why: step 4 of ADR-0028 only brought torrents over.
- Instead: the P2P notice and the settings to turn P2P or uploading off
  are the controls on Android; neither knows about mobile data.
- Exit: measure on a phone, then add a Wi-Fi-only option.

### Android: no subtitle style or delay in the player
- Where: [PlayerTracks.kt](../android/app/src/main/java/io/github/mdmrk/cineo/ui/PlayerTracks.kt)
- Gap: the desktop's Subtitles menu also changes the subtitle style and a
  delay for the playing video; Android's menu only picks a subtitle. The
  style is in Android's Settings since 2026-11-05 and applies from the
  next video.
- Why: the first Android subtitle slice brought over the menu and the
  preferred-language pick only.
- Instead: the style changes in Settings, before playing; no delay.
- Exit: the style controls and the delay buttons on Android, sending the
  same `PlayerCommand`s as the desktop.

### Android: subtitles are drawn with one font
- Where: [mod.rs](../crates/cineo-player/src/embedded/mod.rs)
  (`surface_options`),
  [SubtitleFont.kt](../android/app/src/main/java/io/github/mdmrk/cineo/SubtitleFont.kt)
- Gap: every subtitle is drawn with Inter, so the font
  chosen on a synced desktop has no effect on Android, and scripts Inter does not
  cover (Chinese, Japanese, Korean, Arabic, Hebrew, Thai, Hindi and
  others) do not show. Fonts embedded in a video file are still used.
- Why: our libass has no fontconfig and no Android font provider, so it
  only knows the fonts it is given; loading `/system/fonts` through
  `sub-fonts-dir` would read every file into memory.
- Instead: Inter covers Latin, Greek and Cyrillic.
- Exit: a libass font provider for Android, or a font for the subtitle's
  language picked from the system fonts.

### Android: parts of the player's system integration were not tried
- Where: [PlaybackFocus.kt](../android/app/src/main/java/io/github/mdmrk/cineo/PlaybackFocus.kt),
  [PlaybackService.kt](../android/app/src/main/java/io/github/mdmrk/cineo/PlaybackService.kt),
  [MainActivity.kt](../android/app/src/main/java/io/github/mdmrk/cineo/MainActivity.kt) (`onUserLeaveHint`)
- Gap: pausing and resuming around another app's audio focus, pausing when
  headphones are unplugged and headset buttons have unit tests or none, and
  were not tried on a phone. Picture-in-picture was tried on Android 13
  only; below Android 12 it is entered from `onUserLeaveHint`, which was
  never run. A phone without picture-in-picture keeps playing instead.
  Nobody listened to the sound during the 2026-11-15 tests: positions and
  states were read from the media session.
- Why: one phone, driven over adb.
- Exit: try a call, a second media app, wired and Bluetooth headsets, and a
  phone below Android 12.

### Android: a paused video keeps the foreground service
- Where: [PlaybackService.kt](../android/app/src/main/java/io/github/mdmrk/cineo/PlaybackService.kt)
- Gap: the service and its notification stay for as long as a video or a
  torrent is open, also paused in the background for hours; a torrent keeps
  its connections meanwhile. The wake and Wi-Fi locks are given up when
  paused.
- Why: the playback, its position and the torrent live in the process, and
  the service is what keeps the process.
- Exit: stop the playback after a long pause in the background, keeping its
  position.

### Android: a stream that ends early closes the player
- Where: [tracker.rs](../crates/cineo-player/src/tracker.rs) (`EndReason::Eof`)
- Gap: when the source stops delivering and mpv reports the end of the
  file, the player closes as if stopped, without a message. Binge watching
  no longer starts the next episode then, and Continue Watching keeps the
  position (`a_stream_that_ends_early_does_not_binge_into_the_next_episode`).
  Seen on 2026-11-15 with a faulty test server (Python's `http.server`),
  20 s into a 4 minute file; not seen with nginx or the torrent engine. The
  desktop shares the code.
- Why: found while testing something else.
- Exit: reload at the position, with a test.

### Android: 5.1 sound starts with an AudioTrack error
- Where: [mod.rs](../crates/cineo-player/src/embedded/mod.rs) (`OPTIONS`)
- Gap: with a 5.1 AAC stream mpv logged `Invalid audio buffer size`,
  `AudioTrack Init failed` and went on playing (Redmi 9, 2026-11-15).
  Whether it then plays stereo, or nothing, is UNKNOWN.
- Why: seen in the log only.
- Exit: listen to a 5.1 stream, and set `audio-channels` if needed.

### Android: what the automatic retry leaves out
- Where: [refresh.rs](../crates/cineo-core/src/app/refresh.rs) (`retry_failed`),
  [NetworkWatch.kt](../android/app/src/main/java/io/github/mdmrk/cineo/NetworkWatch.kt),
  [Images.kt](../android/app/src/main/java/io/github/mdmrk/cineo/ui/Images.kt)
- Gap: failed Discover pages and posters are not asked for
  again, and a request still on its way when the network returns is not
  retried if it then fails. Errors that cannot recover, such as a 404, are
  asked for again too, on every return to the app. Connections are kept after
  less than 90 s away on the same network; that value follows reqwest's pool
  idle timeout and was not measured. The timeouts after hours in the background were not
  reproduced; the fix was tested with a silent connection in `cineo-net` and
  with Wi-Fi off on a phone. A manifest that times out at start is asked for
  once more right away, but why it takes over 20 s after a while away is
  UNKNOWN, and a manifest that fails twice still waits for the next usable
  network or return to the app.
- Why: the report was about addons, the home screen and the detail page.
- Exit: retry those loads too, and only errors that can recover, with tests.

### Android: the rotate button does not last between torrent episodes
- Where: [PlayerScreen.kt](../android/app/src/main/java/io/github/mdmrk/cineo/ui/PlayerScreen.kt) (`rememberRotate`)
- Gap: the chosen orientation is given back when the player leaves the
  screen, which is inferred to include the connecting screen between two
  torrent episodes, so the next one would start in the system's orientation.
- Why: keeping it needs the choice to live above the player and the
  connecting screen.
- Exit: hold the orientation for the whole playback session, with a test.

### Android: prereleases share the release's versionCode
- Where: [build.gradle.kts](../android/app/build.gradle.kts) (`versionCode`)
- Gap: the `versionCode` is the literal `version-code` in `Cargo.toml`,
  which Gradle checks against the workspace version (ADR-0030), so a
  prerelease APK has the same `versionCode` as the release before it.
  Android refuses only a lower `versionCode`, so it installs over it
  (INFERRED, not tried).
- Why: F-Droid reads the `versionCode` from `Cargo.toml` at a tag and
  cannot know CI's run number.
- Instead: prereleases install over each other with the same number.
- Exit: a `versionCode` that also counts prereleases while the literal F-Droid
  reads stays the release's.

### Android: reproducibility is only checked on tags
- Where: [check-fdroid-build.sh](../scripts/check-fdroid-build.sh),
  `reproduce (android)` in [ci.yml](../.github/workflows/ci.yml)
- Gap: prereleases are not built with the release profile, so they cannot
  be compared with F-Droid's build. Only a tag is, before `publish`, so a
  change on `main` that breaks reproducibility, or only the release
  profile, shows when the next tag is pushed. libmpv
  is built in the fixed `/tmp/cineo-libmpv-android`, so two libmpv builds
  cannot run at once on one machine, and its sources are downloaded again
  after a reboot.
- Why: only a tag builds the APK with the release profile.
- Instead: a failing tag run publishes nothing; the tag is fixed or a
  patch release follows.
- Exit: none planned.

### Android: the release does not carry the libmpv source
- Where: [build-libmpv-android.sh](../scripts/build-libmpv-android.sh),
  [libmpv-android.env](../scripts/libmpv-android.env)
- Gap: the APK and the release carry no copy of the libmpv, FFmpeg and
  library sources; `libmpv.md` names the upstream URLs and hashes and
  the build script. Whether that meets LGPL-2.1 §4 and §6 is INFERRED,
  not legal advice.
- Why: the archive was 100 MB of a 155 MB APK, downloaded with every
  update (owner decision 2026-11-05, ADR-0029).
- Instead: if an upstream source is deleted, the build fails at its
  checksum and a user cannot get that source from us.
- Exit: none planned; move the pin to a source that is still published.

### Android: 32-bit ARM hardly tested
- Where: [build.gradle.kts](../android/app/build.gradle.kts) (`cineo.abi`),
  [release-android.sh](../scripts/release-android.sh)
- Gap: `cineo-arm32-android.apk` was only tried as a debug build on a
  Redmi 9 (ADR-0050). Devices with 1 or 2 GB of memory, 4K and software
  decoding are UNKNOWN. Playing a torrent used 1.9 GB of the 4 GB of
  address space a 32-bit process has.
- Why: no 32-bit device to test on.
- Instead: torrent data stays on disk and the player's buffer follows the
  device's memory (ADR-0020, ADR-0024). With less than 1 GB free a torrent
  can fill the disk. x86_64 devices (most
  emulators) are unsupported.
- Exit: a test on a 32-bit TV device.

### Android TV: never run on a device
- Where: [Tv.kt](../android/app/src/main/java/io/github/mdmrk/cineo/ui/Tv.kt),
  [TvPages.kt](../android/app/src/main/java/io/github/mdmrk/cineo/ui/TvPages.kt),
  [TvHomeScreen.kt](../android/app/src/main/java/io/github/mdmrk/cineo/ui/TvHomeScreen.kt),
  [TvDetailScreen.kt](../android/app/src/main/java/io/github/mdmrk/cineo/ui/TvDetailScreen.kt)
- Gap: a real remote, the TV on-screen keyboard, 4K, HDR, 10-bit video and
  5.1 sound on a TV are UNKNOWN. Search, Catalog, Library, Addons and
  Settings are the phone's pages, where sliders and some menus show only
  Material's faint focus. The TV detail page has no stream
  filters. A phone that already syncs cannot pair a TV
  by scanning it: the TV needs the code typed in.
- Why: no TV device to test on (ADR-0049).
- Instead: the TV interface is listed as experimental.
- Exit: go through every page and a 4K HDR video on a device; pairing
  where the phone hands its sync key to the TV.

### Android: only some settings
- Where: [SettingsScreen.kt](../android/app/src/main/java/io/github/mdmrk/cineo/ui/SettingsScreen.kt),
  [shell/mod.rs](../crates/cineo-android/src/shell/mod.rs) (`SettingChange`)
- Gap: Android has no setting for the short seek step, Escape leaving
  fullscreen, remembering the volume, audio output or passthrough,
  interface scale, start page or interface language. Since 2026-12-08 it
  also has none for the watched-at threshold, the hide-controls delay, the
  next-video notice, most of the subtitle style, and the torrent limits,
  peers, DHT, port and storage.
- Why: some have no matching feature on Android (no Escape key); the rest
  are details few phone and TV users change (owner decision 2026-12-08).
- Instead: the torrent settings and the subtitle height have their default;
  the others keep their saved or synced values, and reset still resets
  them.
- Exit: none planned; bring one back if users ask for it.

### Android: an addon subtitle is saved while the player lock is held
- Where: [shell/worker.rs](../crates/cineo-android/src/shell/worker.rs) (`subtitle_fetched`),
  [PlayerScreen.kt](../android/app/src/main/java/io/github/mdmrk/cineo/ui/PlayerScreen.kt) (`SurfaceCallback`)
- Gap: the downloaded subtitle file is written to disk and handed to mpv
  while the shell holds the lock that every player call takes. The
  250 ms `player_status` poll runs off the UI thread, but pause, seek,
  track picks and attaching or detaching the video surface are called
  from the UI thread.
- Why: subtitle files are a few kilobytes, so the write is short
  (INFERRED); moving it out needs `SubtitleFiles` (shared with the
  desktop) to reserve a path, write unlocked and record it afterwards,
  and to cope with playback changing in between.
- Instead: a tap on a player control can wait for that write once per
  picked addon subtitle.
- Exit: write the file outside the lock.
