use std::error::Error as StdError;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, PoisonError, RwLock};

use cineo_core::addon::{
    AddonDescriptor, CatalogResponse, Manifest, ManifestError, Meta, ResourcePath, ResponseError,
    Stream, Subtitle, TransportUrl, parse_addon_catalog_response, parse_catalog_response,
    parse_manifest, parse_meta_response, parse_stream_response, parse_subtitles_response,
};
use cineo_core::app::{ReleaseError, parse_release};
use cineo_core::diagnostics::Parsed;
use cineo_core::sync::protocol::WORK_HEADER;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::{StatusCode, redirect};
use tracing::{Instrument, debug, info_span, warn};
use url::Url;

use crate::policy::{BlockReason, NetPolicy};

const RELEASE_LIMIT: usize = 1024 * 1024;
pub const MAX_IMAGE_BYTES: usize = 4 * 1024 * 1024;
const USER_AGENT: &str = concat!("Cineo/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone)]
pub struct AddonClient {
    http: Arc<RwLock<reqwest::Client>>,
    policy: Arc<NetPolicy>,
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum FetchError {
    #[error("blocked by network policy: {0}")]
    Blocked(#[from] BlockReason),
    #[error("request timed out")]
    Timeout,
    #[error("could not connect: {0}")]
    Connect(String),
    #[error("addon returned HTTP {0}")]
    Status(StatusCode),
    #[error("response exceeds the {limit}-byte limit")]
    TooLarge { limit: usize },
    #[error("transport error: {0}")]
    Transport(String),
    #[error("invalid manifest: {0}")]
    Manifest(#[from] ManifestError),
    #[error("invalid response: {0}")]
    Response(#[from] ResponseError),
    #[error("invalid release: {0}")]
    Release(#[from] ReleaseError),
}

impl AddonClient {
    pub fn new(policy: NetPolicy) -> Result<Self, FetchError> {
        let policy = Arc::new(policy);
        let http = Arc::new(RwLock::new(build_http(&policy)?));
        Ok(Self { http, policy })
    }

    pub fn reset_connections(&self) -> Result<(), FetchError> {
        let fresh = build_http(&self.policy)?;
        *self.http.write().unwrap_or_else(PoisonError::into_inner) = fresh;
        Ok(())
    }

    fn http(&self) -> reqwest::Client {
        self.http
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub async fn fetch_manifest(
        &self,
        addon: &TransportUrl,
    ) -> Result<Parsed<Manifest>, FetchError> {
        let span = info_span!("addon_request", req = next_request_id(), addon = %origin(addon.as_url()), resource = "manifest");
        self.fetch_parsed(addon.as_url().clone(), parse_manifest)
            .instrument(span)
            .await
    }

    pub async fn fetch_catalog(
        &self,
        addon: &TransportUrl,
        path: &ResourcePath,
    ) -> Result<Parsed<CatalogResponse>, FetchError> {
        self.fetch_resource(addon, path, parse_catalog_response)
            .await
    }

    pub(crate) async fn fetch_addon_list(
        &self,
        addon: &TransportUrl,
        path: &ResourcePath,
    ) -> Result<Parsed<Vec<AddonDescriptor>>, FetchError> {
        self.fetch_resource(addon, path, parse_addon_catalog_response)
            .await
    }

    pub async fn fetch_meta(
        &self,
        addon: &TransportUrl,
        path: &ResourcePath,
    ) -> Result<Parsed<Meta>, FetchError> {
        self.fetch_resource(addon, path, parse_meta_response).await
    }

    pub async fn fetch_streams(
        &self,
        addon: &TransportUrl,
        path: &ResourcePath,
    ) -> Result<Parsed<Vec<Stream>>, FetchError> {
        self.fetch_resource(addon, path, parse_stream_response)
            .await
    }

    pub async fn fetch_subtitles(
        &self,
        addon: &TransportUrl,
        path: &ResourcePath,
    ) -> Result<Parsed<Vec<Subtitle>>, FetchError> {
        self.fetch_resource(addon, path, parse_subtitles_response)
            .await
    }

    pub async fn fetch_image(&self, url: &Url, max_bytes: usize) -> Result<Vec<u8>, FetchError> {
        let span = info_span!("image_request", req = next_request_id(), origin = %origin(url));
        self.get_limited(url.clone(), max_bytes, "image/*", |_, _| {})
            .instrument(span)
            .await
    }

    pub async fn fetch_subtitle(&self, url: &Url) -> Result<Vec<u8>, FetchError> {
        let span = info_span!("subtitle_request", req = next_request_id(), origin = %origin(url));
        self.get_limited(url.clone(), self.policy.max_body_bytes, "*/*", |_, _| {})
            .instrument(span)
            .await
    }

    pub async fn fetch_latest_release(&self, url: &Url) -> Result<semver::Version, FetchError> {
        let span = info_span!("release_request", req = next_request_id(), origin = %origin(url));
        async {
            let body = self
                .get_limited(
                    url.clone(),
                    RELEASE_LIMIT,
                    "application/vnd.github+json",
                    |_, _| {},
                )
                .await?;
            Ok(parse_release(&body)?)
        }
        .instrument(span)
        .await
    }

    pub async fn fetch_release_file(
        &self,
        url: &Url,
        progress: impl FnMut(u64, Option<u64>) + Send,
    ) -> Result<Vec<u8>, FetchError> {
        let span =
            info_span!("release_file_request", req = next_request_id(), origin = %origin(url));
        self.get_limited(
            url.clone(),
            self.policy.max_body_bytes,
            "application/octet-stream",
            progress,
        )
        .instrument(span)
        .await
    }

    async fn fetch_resource<T>(
        &self,
        addon: &TransportUrl,
        path: &ResourcePath,
        parse: fn(&[u8]) -> Result<Parsed<T>, ResponseError>,
    ) -> Result<Parsed<T>, FetchError> {
        let span = info_span!("addon_request", req = next_request_id(), addon = %origin(addon.as_url()), resource = %path.to_url_path());
        self.fetch_parsed(addon.resource_url(path), parse)
            .instrument(span)
            .await
    }

    async fn fetch_parsed<T, E: Into<FetchError>>(
        &self,
        url: Url,
        parse: fn(&[u8]) -> Result<Parsed<T>, E>,
    ) -> Result<Parsed<T>, FetchError> {
        let body = self.get(url).await?;
        let parsed = parse(&body).map_err(Into::into)?;
        log_warnings(&parsed.warnings);
        Ok(parsed)
    }

    async fn get(&self, url: Url) -> Result<Vec<u8>, FetchError> {
        self.get_limited(
            url,
            self.policy.max_body_bytes,
            "application/json",
            |_, _| {},
        )
        .await
    }

    async fn get_limited(
        &self,
        url: Url,
        limit: usize,
        accept: &str,
        progress: impl FnMut(u64, Option<u64>) + Send,
    ) -> Result<Vec<u8>, FetchError> {
        self.policy.check_url(&url)?;
        let response = self
            .http()
            .get(url)
            .header(reqwest::header::ACCEPT, accept)
            .send()
            .await
            .map_err(|err| classify(&err))?;
        let status = response.status();
        debug!(%status, "response headers received");
        if !status.is_success() {
            return Err(FetchError::Status(status));
        }
        read_limited(response, limit, progress).await
    }

    pub(crate) async fn send(
        &self,
        request: SyncRequest,
    ) -> Result<(StatusCode, Option<u64>, Vec<u8>), FetchError> {
        self.policy.check_url(&request.url)?;
        let mut builder = self
            .http()
            .request(request.method, request.url)
            .header(reqwest::header::ACCEPT, "application/json")
            .header(reqwest::header::AUTHORIZATION, request.authorization);
        if let Some(work) = request.work {
            builder = builder.header(WORK_HEADER, work.to_string());
        }
        if let Some(body) = request.body {
            builder = builder
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(body);
        }
        let response = builder.send().await.map_err(|err| classify(&err))?;
        let status = response.status();
        debug!(%status, "response headers received");
        let retry_after = response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.trim().parse().ok());
        let body = read_limited(response, request.limit, |_, _| {}).await?;
        Ok((status, retry_after, body))
    }

    pub(crate) async fn post(
        &self,
        url: Url,
        body: Vec<u8>,
        limit: usize,
    ) -> Result<(StatusCode, Vec<u8>), FetchError> {
        self.policy.check_url(&url)?;
        let response = self
            .http()
            .post(url)
            .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
            .body(body)
            .send()
            .await
            .map_err(|err| classify(&err))?;
        let status = response.status();
        let body = read_limited(response, limit, |_, _| {}).await?;
        Ok((status, body))
    }
}

#[derive(Debug)]
pub(crate) struct SyncRequest {
    pub method: reqwest::Method,
    pub url: Url,
    pub authorization: String,
    pub work: Option<u64>,
    pub body: Option<bytes::Bytes>,
    pub limit: usize,
}

async fn read_limited(
    mut response: reqwest::Response,
    limit: usize,
    mut progress: impl FnMut(u64, Option<u64>) + Send,
) -> Result<Vec<u8>, FetchError> {
    if response
        .content_length()
        .is_some_and(|len| len > limit as u64)
    {
        return Err(FetchError::TooLarge { limit });
    }
    let total = response.content_length();
    let capacity = total.map_or(0, |len| usize::try_from(len).unwrap_or(limit));
    let mut body = Vec::with_capacity(capacity);
    while let Some(chunk) = response.chunk().await.map_err(|err| classify(&err))? {
        if body.len() + chunk.len() > limit {
            return Err(FetchError::TooLarge { limit });
        }
        body.extend_from_slice(&chunk);
        progress(body.len() as u64, total);
    }
    debug!(bytes = body.len(), "response body received");
    Ok(body)
}

fn build_http(policy: &Arc<NetPolicy>) -> Result<reqwest::Client, FetchError> {
    let redirect_policy = {
        let policy = Arc::clone(policy);
        redirect::Policy::custom(move |attempt| {
            let hops = attempt.previous().len().saturating_sub(1);
            let from = attempt.previous().last().cloned();
            let checked = match &from {
                Some(from) => policy.check_redirect(from, attempt.url(), hops),
                None => policy.check_url(attempt.url()),
            };
            match checked {
                Ok(()) => attempt.follow(),
                Err(reason) => attempt.error(reason),
            }
        })
    };
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(policy.timeout)
        .connect_timeout(policy.connect_timeout)
        .redirect(redirect_policy)
        .no_proxy()
        .dns_resolver(Arc::new(PolicyResolver {
            policy: Arc::clone(policy),
        }))
        .build()
        .map_err(|err| FetchError::Transport(error_chain(&err)))
}

#[derive(Debug)]
struct PolicyResolver {
    policy: Arc<NetPolicy>,
}

impl Resolve for PolicyResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let policy = Arc::clone(&self.policy);
        Box::pin(async move {
            let host = name.as_str().to_owned();
            let resolved: Vec<SocketAddr> =
                tokio::net::lookup_host((host.as_str(), 0)).await?.collect();
            let allowed: Vec<SocketAddr> = resolved
                .iter()
                .copied()
                .filter(|addr| policy.check_ip(addr.ip()).is_ok())
                .collect();
            if allowed.is_empty() {
                let reason = match resolved.first() {
                    Some(addr) => BlockReason::NonPublicAddress(addr.ip()),
                    None => BlockReason::NoAllowedAddress(host),
                };
                return Err(Box::new(reason) as Box<dyn StdError + Send + Sync>);
            }
            Ok(Box::new(allowed.into_iter()) as Addrs)
        })
    }
}

fn classify(err: &reqwest::Error) -> FetchError {
    let mut source: Option<&(dyn StdError + 'static)> = Some(err);
    while let Some(current) = source {
        if let Some(reason) = current.downcast_ref::<BlockReason>() {
            return FetchError::Blocked(reason.clone());
        }
        source = current.source();
    }
    if err.is_timeout() {
        FetchError::Timeout
    } else if err.is_connect() {
        FetchError::Connect(error_chain(err))
    } else {
        FetchError::Transport(error_chain(err))
    }
}

fn error_chain(err: &reqwest::Error) -> String {
    let mut out = match err.url() {
        Some(url) => err.to_string().replace(url.as_str(), "<url>"),
        None => err.to_string(),
    };
    let mut source = err.source();
    while let Some(current) = source {
        out.push_str(": ");
        out.push_str(&current.to_string());
        source = current.source();
    }
    out
}

pub(crate) fn origin(url: &Url) -> String {
    url.origin().ascii_serialization()
}

pub(crate) fn next_request_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

fn log_warnings(warnings: &[cineo_core::diagnostics::Warning]) {
    for warning in warnings {
        warn!(%warning, "addon data problem");
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use super::*;

    #[tokio::test]
    async fn resolver_drops_non_public_addresses() {
        let resolver = PolicyResolver {
            policy: Arc::new(NetPolicy::default()),
        };
        let Err(err) = resolver.resolve(Name::from_str("localhost").unwrap()).await else {
            panic!("localhost must not resolve under the default policy");
        };
        assert!(matches!(
            err.downcast_ref::<BlockReason>(),
            Some(BlockReason::NonPublicAddress(_))
        ));
    }
}
