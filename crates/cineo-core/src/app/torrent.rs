use url::Url;

use super::state::PlayRequest;
use crate::addon::{Stream, StreamSource};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TorrentRequest {
    pub info_hash: String,
    pub file_idx: Option<u32>,
    pub filename: Option<String>,
    pub trackers: Vec<Url>,
    pub resume: Option<Resume>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resume {
    pub at_ms: u64,
    pub duration_ms: u64,
}

impl Resume {
    pub fn new(at_ms: u64, duration_ms: u64) -> Option<Self> {
        (at_ms > 0 && at_ms < duration_ms).then_some(Self { at_ms, duration_ms })
    }
}

pub fn prefetch_offsets(len: u64, piece_len: u64, resume: Option<Resume>) -> Vec<u64> {
    let Some(last) = len.checked_sub(1) else {
        return Vec::new();
    };
    let mut offsets = vec![last];
    if let Some(resume) = resume {
        let at = u128::from(len) * u128::from(resume.at_ms) / u128::from(resume.duration_ms);
        let at = u64::try_from(at).unwrap_or(last).min(last);
        offsets.push(at);
        offsets.push(at.saturating_add(piece_len).min(last));
    }
    offsets.sort_unstable();
    offsets.dedup();
    offsets
}

impl TorrentRequest {
    pub(crate) fn from_stream(stream: &Stream) -> Option<Self> {
        let StreamSource::Torrent {
            info_hash,
            file_idx,
            sources,
        } = &stream.source
        else {
            return None;
        };
        Some(Self {
            info_hash: info_hash.clone(),
            file_idx: *file_idx,
            filename: stream.filename.clone(),
            trackers: trackers(sources),
            resume: None,
        })
    }

    pub fn magnet(&self) -> Url {
        let raw = format!("magnet:?xt=urn:btih:{}", self.info_hash);
        Url::parse(&raw).unwrap_or_else(|_| unreachable_magnet())
    }
}

#[cold]
fn unreachable_magnet() -> Url {
    #[expect(clippy::unwrap_used, reason = "a literal that parses")]
    Url::parse("magnet:?xt=urn:btih:").unwrap()
}

fn trackers(sources: &[String]) -> Vec<Url> {
    let mut out: Vec<Url> = Vec::new();
    for source in sources {
        let Some(raw) = source.strip_prefix("tracker:") else {
            continue;
        };
        let Ok(url) = Url::parse(raw) else {
            continue;
        };
        if matches!(url.scheme(), "http" | "https" | "udp")
            && url.host().is_some()
            && !out.contains(&url)
        {
            out.push(url);
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TorrentFile<'a> {
    pub path: &'a str,
    pub len: u64,
}

const VIDEO_EXTENSIONS: &[&str] = &[
    "mkv", "mp4", "m4v", "avi", "mov", "webm", "wmv", "mpg", "mpeg", "ts", "m2ts", "flv", "ogv",
];

pub fn choose_file(
    files: &[TorrentFile<'_>],
    file_idx: Option<u32>,
    filename: Option<&str>,
) -> Option<usize> {
    if let Some(index) = file_idx.and_then(|i| usize::try_from(i).ok())
        && index < files.len()
    {
        return Some(index);
    }
    if let Some(wanted) = filename
        && let Some(index) = files
            .iter()
            .position(|f| base_name(f.path).eq_ignore_ascii_case(base_name(wanted)))
    {
        return Some(index);
    }
    let largest = |videos_only: bool| {
        files
            .iter()
            .enumerate()
            .filter(|(_, f)| !videos_only || is_video(f.path))
            .max_by_key(|(i, f)| (f.len, std::cmp::Reverse(*i)))
            .map(|(i, _)| i)
    };
    largest(true).or_else(|| largest(false))
}

fn base_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn is_video(path: &str) -> bool {
    base_name(path)
        .rsplit_once('.')
        .is_some_and(|(_, ext)| VIDEO_EXTENSIONS.iter().any(|v| ext.eq_ignore_ascii_case(v)))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TorrentStatus {
    Starting,
    Streaming {
        peers: u32,
        download_bytes_per_sec: u64,
        downloaded: u64,
        size: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TorrentPlayback {
    pub info_hash: String,
    pub status: TorrentStatus,
    pub(crate) pending: Option<PlayRequest>,
}

impl TorrentPlayback {
    pub fn connecting(&self) -> Option<&PlayRequest> {
        self.pending.as_ref()
    }
}

fn average_bitrate(size: u64, duration_ms: u64) -> Option<u64> {
    if size == 0 || duration_ms == 0 {
        return None;
    }
    let rate = u128::from(size) * 1000 / u128::from(duration_ms);
    Some(u64::try_from(rate).unwrap_or(u64::MAX))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Buffered {
    pub seconds: u64,
    pub bytes_per_second: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refill {
    pub lookahead: u64,
    pub bytes_per_second: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lookahead {
    filling: bool,
    pace: Option<u64>,
    sent: Option<Refill>,
}

impl Default for Lookahead {
    fn default() -> Self {
        Self {
            filling: true,
            pace: None,
            sent: None,
        }
    }
}

impl Lookahead {
    pub(crate) const FULL_S: u64 = 120;
    pub const RESUME_S: u64 = 100;
    pub(crate) const PACED_FROM_S: u64 = 30;
    pub(crate) const PACE: u64 = 2;
    pub(crate) const SLOWEST_PACE: u64 = 256 * 1024;

    pub fn update(&mut self, buffered: Buffered, size: u64, duration_ms: u64) -> Option<Refill> {
        if buffered.seconds >= Self::FULL_S {
            self.filling = false;
        } else if buffered.seconds <= Self::RESUME_S {
            self.filling = true;
        }
        let seconds = if self.filling {
            Self::FULL_S.saturating_sub(buffered.seconds)
        } else {
            0
        };
        let bitrate = average_bitrate(size, duration_ms)
            .max(buffered.bytes_per_second)
            .filter(|rate| *rate > 0)?;
        let refill = Refill {
            lookahead: bitrate.saturating_mul(seconds).max(u64::from(seconds > 0)),
            bytes_per_second: (buffered.seconds >= Self::PACED_FROM_S).then(|| self.paced(bitrate)),
        };
        if self.sent == Some(refill) {
            return None;
        }
        self.sent = Some(refill);
        Some(refill)
    }

    fn paced(&mut self, bitrate: u64) -> u64 {
        let held = match self.pace {
            Some(held) if bitrate.abs_diff(held) <= held / 8 => held,
            _ => *self.pace.insert(bitrate),
        };
        held.saturating_mul(Self::PACE).max(Self::SLOWEST_PACE)
    }
}

pub fn is_engine_url(url: &Url) -> bool {
    url.scheme() == "http"
        && match url.host() {
            Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
            Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
            _ => false,
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files<'a>(list: &[(&'a str, u64)]) -> Vec<TorrentFile<'a>> {
        list.iter()
            .map(|&(path, len)| TorrentFile { path, len })
            .collect()
    }

    #[test]
    fn a_resume_point_needs_a_position_inside_a_known_duration() {
        assert_eq!(
            Resume::new(1, 2),
            Some(Resume {
                at_ms: 1,
                duration_ms: 2
            })
        );
        assert_eq!(Resume::new(0, 2), None);
        assert_eq!(Resume::new(2, 2), None);
        assert_eq!(Resume::new(5, 0), None);
    }

    #[test]
    fn the_end_and_the_estimated_resume_point_are_fetched_ahead() {
        assert_eq!(prefetch_offsets(1000, 100, None), vec![999]);
        assert_eq!(
            prefetch_offsets(1000, 100, Resume::new(250, 1000)),
            vec![250, 350, 999]
        );
        assert_eq!(
            prefetch_offsets(1000, 100, Resume::new(950, 1000)),
            vec![950, 999]
        );
        assert!(prefetch_offsets(0, 100, Resume::new(1, 2)).is_empty());
    }

    #[test]
    fn file_idx_wins_when_it_names_a_file() {
        let f = files(&[("a.mkv", 10), ("b.mkv", 99)]);
        assert_eq!(choose_file(&f, Some(0), Some("b.mkv")), Some(0));
    }

    #[test]
    fn an_out_of_range_file_idx_falls_back_to_the_filename_hint() {
        let f = files(&[("Show/S01E01.mkv", 10), ("Show/S01E02.MKV", 9)]);
        assert_eq!(choose_file(&f, Some(7), Some("s01e02.mkv")), Some(1));
    }

    #[test]
    fn without_hints_the_largest_video_is_chosen_over_larger_other_files() {
        let f = files(&[("sample.mkv", 5), ("extras.zip", 500), ("movie.mp4", 50)]);
        assert_eq!(choose_file(&f, None, None), Some(2));
    }

    #[test]
    fn without_videos_the_largest_file_is_chosen() {
        let f = files(&[("a.bin", 5), ("b.bin", 6)]);
        assert_eq!(choose_file(&f, None, Some("missing.mkv")), Some(1));
        assert_eq!(choose_file(&[], None, None), None);
    }

    #[test]
    fn only_http_and_udp_trackers_are_kept() {
        let sources = [
            "tracker:udp://tracker.example:1337/announce".to_owned(),
            "tracker:https://t.example/announce".to_owned(),
            "tracker:https://t.example/announce".to_owned(),
            "tracker:wss://t.example".to_owned(),
            "tracker:not a url".to_owned(),
            "dht:0123456789abcdef0123456789abcdef01234567".to_owned(),
            "udp://no-prefix.example:1/announce".to_owned(),
        ];
        let kept: Vec<String> = trackers(&sources).iter().map(Url::to_string).collect();
        assert_eq!(
            kept,
            [
                "udp://tracker.example:1337/announce",
                "https://t.example/announce"
            ]
        );
    }

    #[test]
    fn only_loopback_http_urls_count_as_engine_urls() {
        let ok = |s: &str| is_engine_url(&Url::parse(s).unwrap_or_else(|e| panic!("{s}: {e}")));
        assert!(ok("http://127.0.0.1:1234/token/abc"));
        assert!(ok("http://[::1]:1234/token/abc"));
        assert!(!ok("https://127.0.0.1/x"));
        assert!(!ok("http://localhost:1234/x"));
        assert!(!ok("http://192.168.1.2:1234/x"));
        assert!(!ok("http://example.com/x"));
    }
}
