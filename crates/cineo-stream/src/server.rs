use std::convert::Infallible;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::{Arc, Once, RwLock};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use bytes::Bytes;
use futures_util::{Stream, TryStreamExt as _};
use http_body_util::{BodyExt as _, Full, StreamBody, combinators::BoxBody};
use hyper::body::{Frame, Incoming};
use hyper::header::{
    ACCEPT_RANGES, CACHE_CONTROL, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, HOST, HeaderValue,
    RANGE,
};
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use librqbit::ManagedTorrent;
use tokio::io::{AsyncReadExt as _, AsyncSeekExt as _};
use tokio::net::TcpListener;
use tokio_util::io::ReaderStream;
use tracing::{debug, info, warn};

use crate::engine::elapsed_ms;

use crate::range::{Span, span};
use crate::stall::Demand;

type Body = BoxBody<Bytes, std::io::Error>;

pub(crate) struct Served {
    pub(crate) info_hash: String,
    pub(crate) file: usize,
    pub(crate) pieces: Pieces,
    pub(crate) len: u64,
    pub(crate) name: String,
    pub(crate) torrent: Arc<ManagedTorrent>,
    pub(crate) opened: Instant,
    pub(crate) first_bytes: Once,
    pub(crate) demand: Demand,
}

struct WatchedRead<S> {
    read: S,
    served: Arc<Served>,
    waiting: bool,
}

impl<S> WatchedRead<S> {
    fn new(read: S, served: Arc<Served>) -> Self {
        Self {
            read,
            served,
            waiting: false,
        }
    }

    fn set_waiting(&mut self, waiting: bool) {
        if self.waiting == waiting {
            return;
        }
        self.waiting = waiting;
        if waiting {
            self.served.demand.read_started_waiting();
        } else {
            self.served.demand.read_stopped_waiting();
        }
    }
}

impl<S: Stream + Unpin> Stream for WatchedRead<S> {
    type Item = S::Item;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let polled = Pin::new(&mut self.read).poll_next(cx);
        self.set_waiting(polled.is_pending());
        polled
    }
}

impl<S> Drop for WatchedRead<S> {
    fn drop(&mut self) {
        self.set_waiting(false);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pieces {
    pub(crate) offset: u64,
    pub(crate) piece_len: u64,
}

impl Pieces {
    pub(crate) fn of(self, at: u64) -> u64 {
        (self.offset + at) / self.piece_len.max(1)
    }
}

impl Served {
    fn sent_bytes(&self) {
        self.first_bytes.call_once(|| {
            info!(
                info_hash = %self.info_hash,
                ms = elapsed_ms(self.opened),
                "first torrent bytes sent to the player"
            );
        });
    }
}

pub(crate) type Current = Arc<RwLock<Option<Arc<Served>>>>;

pub(crate) struct Ctx {
    pub(crate) token: String,
    pub(crate) addr: SocketAddr,
    pub(crate) current: Current,
}

const ACCEPT_PAUSE: Duration = Duration::from_millis(100);

pub(crate) async fn accept_or_pause<T>(accepted: std::io::Result<T>, what: &str) -> Option<T> {
    match accepted {
        Ok(conn) => Some(conn),
        Err(err) => {
            warn!(%err, what, "accepting a connection failed");
            tokio::time::sleep(ACCEPT_PAUSE).await;
            None
        }
    }
}

pub(crate) async fn run(listener: TcpListener, ctx: Arc<Ctx>) {
    loop {
        let Some((stream, _)) = accept_or_pause(listener.accept().await, "player").await else {
            continue;
        };
        let ctx = Arc::clone(&ctx);
        tokio::spawn(async move {
            let service = hyper::service::service_fn(move |req| {
                let ctx = Arc::clone(&ctx);
                async move { Ok::<_, Infallible>(handle(&ctx, req).await) }
            });
            if let Err(err) = hyper::server::conn::http1::Builder::new()
                .serve_connection(TokioIo::new(stream), service)
                .await
            {
                debug!(%err, "player connection ended");
            }
        });
    }
}

const CHUNK: usize = 64 * 1024;

fn empty_body() -> Body {
    Full::new(Bytes::new()).map_err(|n| match n {}).boxed()
}

fn empty(status: StatusCode) -> Response<Body> {
    let mut response = Response::new(empty_body());
    *response.status_mut() = status;
    response
}

fn host_ok(req: &Request<Incoming>, addr: SocketAddr) -> bool {
    let Some(host) = req.headers().get(HOST).and_then(|h| h.to_str().ok()) else {
        return false;
    };
    let port = addr.port();
    host == format!("{}:{port}", addr.ip()) || host == format!("localhost:{port}")
}

pub(crate) fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn content_type(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    match ext.as_deref() {
        Some("mkv") => "video/x-matroska",
        Some("mp4" | "m4v") => "video/mp4",
        Some("webm") => "video/webm",
        Some("avi") => "video/x-msvideo",
        Some("mov") => "video/quicktime",
        Some("ts" | "m2ts") => "video/mp2t",
        Some("mpg" | "mpeg") => "video/mpeg",
        Some("ogv") => "video/ogg",
        _ => "application/octet-stream",
    }
}

async fn handle(ctx: &Ctx, req: Request<Incoming>) -> Response<Body> {
    if !matches!(*req.method(), Method::GET | Method::HEAD) {
        return empty(StatusCode::METHOD_NOT_ALLOWED);
    }
    if !host_ok(&req, ctx.addr) {
        return empty(StatusCode::FORBIDDEN);
    }
    let mut parts = req.uri().path().trim_start_matches('/').split('/');
    let (Some(token), Some(hash), Some(file), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return empty(StatusCode::NOT_FOUND);
    };
    if !same(token.as_bytes(), ctx.token.as_bytes()) {
        return empty(StatusCode::NOT_FOUND);
    }
    let served = ctx.current.read().ok().and_then(|c| c.clone());
    let Some(served) =
        served.filter(|s| s.info_hash == hash && file.parse::<usize>().ok() == Some(s.file))
    else {
        return empty(StatusCode::NOT_FOUND);
    };

    let range = req.headers().get(RANGE).and_then(|v| v.to_str().ok());
    let (status, start, end) = match span(range, served.len) {
        Span::Full if served.len == 0 => (StatusCode::OK, 0, 0),
        Span::Full => (StatusCode::OK, 0, served.len - 1),
        Span::Partial { start, end } => (StatusCode::PARTIAL_CONTENT, start, end),
        Span::Unsatisfiable => {
            let mut response = empty(StatusCode::RANGE_NOT_SATISFIABLE);
            if let Ok(value) = HeaderValue::from_str(&format!("bytes */{}", served.len)) {
                response.headers_mut().insert(CONTENT_RANGE, value);
            }
            return response;
        }
    };
    let length = if served.len == 0 { 0 } else { end - start + 1 };
    debug!(
        from = start,
        to = end,
        file_bytes = served.len,
        percent = start.saturating_mul(100) / served.len.max(1),
        first_piece = served.pieces.of(start),
        last_piece = served.pieces.of(end),
        head = req.method() == Method::HEAD,
        "player range requested"
    );
    let requested = Instant::now();

    let body = if req.method() == Method::HEAD || length == 0 {
        empty_body()
    } else {
        match Arc::clone(&served.torrent).stream(served.file).await {
            Ok(mut stream) => {
                if let Err(err) = stream.seek(std::io::SeekFrom::Start(start)).await {
                    warn!(%err, "seeking in the torrent failed");
                    return empty(StatusCode::INTERNAL_SERVER_ERROR);
                }
                let reader = WatchedRead::new(
                    ReaderStream::with_capacity(stream.take(length), CHUNK),
                    Arc::clone(&served),
                );
                let sent = Arc::clone(&served);
                let mut waiting = Some(requested);
                StreamBody::new(reader.map_ok(move |bytes| {
                    sent.sent_bytes();
                    if let Some(requested) = waiting.take() {
                        debug!(
                            from = start,
                            piece = sent.pieces.of(start),
                            ms = elapsed_ms(requested),
                            "player range first bytes"
                        );
                    }
                    Frame::data(bytes)
                }))
                .boxed()
            }
            Err(err) => {
                warn!(%err, "opening the torrent stream failed");
                return empty(StatusCode::SERVICE_UNAVAILABLE);
            }
        }
    };
    let mut response = Response::new(body);
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static(content_type(&served.name)),
    );
    headers.insert(CONTENT_LENGTH, HeaderValue::from(length));
    if status == StatusCode::PARTIAL_CONTENT
        && let Ok(value) = HeaderValue::from_str(&format!("bytes {start}-{end}/{}", served.len))
    {
        headers.insert(CONTENT_RANGE, value);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_position_maps_to_its_torrent_piece() {
        let pieces = Pieces {
            offset: 10,
            piece_len: 4,
        };
        assert_eq!(pieces.of(0), 2);
        assert_eq!(pieces.of(1), 2);
        assert_eq!(pieces.of(2), 3);
        assert_eq!(
            Pieces {
                offset: 7,
                piece_len: 0
            }
            .of(3),
            10
        );
    }

    #[tokio::test]
    async fn an_accept_error_pauses_before_the_next_try() {
        let started = Instant::now();
        let accepted = accept_or_pause::<()>(Err(std::io::Error::other("no descriptors")), "test");
        assert_eq!(accepted.await, None);
        assert!(started.elapsed() >= ACCEPT_PAUSE);
    }

    #[test]
    fn token_comparison_needs_equal_strings() {
        assert!(same(b"abc", b"abc"));
        assert!(!same(b"abc", b"abd"));
        assert!(!same(b"abc", b"ab"));
        assert!(!same(b"", b"a"));
    }

    #[test]
    fn content_types_follow_the_extension() {
        assert_eq!(content_type("Film.MKV"), "video/x-matroska");
        assert_eq!(content_type("a/b.mp4"), "video/mp4");
        assert_eq!(content_type("readme"), "application/octet-stream");
    }
}
