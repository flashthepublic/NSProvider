//! The video and file hosts this plugin reads: each one knows its links, what to ask for
//! a file and how to read the answer. No Extism calls, so it is testable natively; the
//! plugin (`lib.rs`) makes the call.
//!
//! A new host: a module with its `DOMAINS`, its link reading (with [`link_code`]), its
//! [`Ask`] and its answer reading, then a [`Host`] variant wired in the matches below.

pub mod turbo;
pub mod vidara;

use rs_plugin_common_interfaces::{
    request::{RsRequest, RsRequestStatus},
    RsFileType,
};
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Host {
    Turbo,
    Vidara,
}

/// Every host, in the order links are tried.
pub const HOSTS: &[Host] = &[Host::Turbo, Host::Vidara];

/// A video of a host, by its code there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Video {
    pub host: Host,
    pub code: String,
}

/// What to ask a host for a video's file: a GET, or a POST of a JSON body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    pub url: String,
    pub json: Option<String>,
}

impl Host {
    /// Its name, in errors.
    pub fn name(self) -> &'static str {
        match self {
            Host::Turbo => "Turbo",
            Host::Vidara => "Vidara",
        }
    }

    /// The video's code, from its link on this host.
    pub fn code(self, url: &str) -> Option<String> {
        match self {
            Host::Turbo => turbo::video_id(url),
            Host::Vidara => vidara::video_code(url),
        }
    }

    /// What to ask for the video's file.
    pub fn ask(self, code: &str) -> Ask {
        match self {
            Host::Turbo => turbo::ask(code),
            Host::Vidara => vidara::ask(code),
        }
    }

    /// The request for the video's file, from the host's answer (a success). `Err` says
    /// why there is none.
    pub fn answer(self, request: &RsRequest, body: &[u8]) -> Result<RsRequest, String> {
        match self {
            Host::Turbo => turbo::signed_request(request, json(self, body)?),
            Host::Vidara => vidara::stream_request(request, json(self, body)?),
        }
    }
}

fn json<T: serde::de::DeserializeOwned>(host: Host, body: &[u8]) -> Result<T, String> {
    serde_json::from_slice(body)
        .map_err(|e| format!("{} answered unreadable JSON: {e}", host.name()))
}

/// The video a link is, on any of the hosts; `None` for a link of none.
pub fn video(url: &str) -> Option<Video> {
    HOSTS.iter().find_map(|&host| {
        Some(Video {
            host,
            code: host.code(url)?,
        })
    })
}

/// A video's code from its link: on one of `domains` (with or without `www.`), its path
/// `/<prefix>/<code>` with one of `prefixes`, the code letters, digits, `_` and `-`.
pub fn link_code(url: &str, domains: &[&str], prefixes: &[&str]) -> Option<String> {
    let parsed = Url::parse(url).ok()?;
    let host = parsed.host_str()?;
    let host = host.strip_prefix("www.").unwrap_or(host);
    if !domains.contains(&host) {
        return None;
    }
    let mut segments = parsed.path_segments()?;
    let (prefix, code) = (segments.next()?, segments.next()?);
    (prefixes.contains(&prefix)
        && !code.is_empty()
        && code
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
    .then(|| code.to_string())
}

/// A video's link is permanent: it stays valid, and its file is asked for again whenever
/// it is read (`process`). The request keeps its link, as a video, `Unprocessed`: the
/// server has request plugins read that. `None` for a link of no host.
pub fn permanent_request(request: &RsRequest) -> Option<RsRequest> {
    video(&request.url)?;
    Some(RsRequest {
        status: RsRequestStatus::Unprocessed,
        permanent: true,
        kind: request.kind.clone().or(Some(RsFileType::Video)),
        ..request.clone()
    })
}
