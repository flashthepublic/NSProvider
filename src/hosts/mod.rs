//! The video and file hosts this plugin reads: each one knows its links, what to ask for
//! a file and how to read the answer. No Extism calls, so it is testable natively; the
//! plugin (`lib.rs`) makes the calls.
//!
//! A new host: a module with its `DOMAINS`, its link reading (with [`link_code`]), its
//! [`Ask`] and its answer reading, then a [`Host`] variant wired in the matches below.

pub mod doodstream;
pub mod lulustream;
pub mod turbo;
pub mod vidara;

use rs_plugin_common_interfaces::{
    request::{RsRequest, RsRequestStatus},
    RsFileType,
};
use url::Url;

/// The User-Agent of the calls and files of a host that refuses other clients: a
/// browser's. Other hosts are asked with the client's own: some refuse a browser's
/// User-Agent over another client's connection.
pub const BROWSER_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Host {
    Turbo,
    Vidara,
    DoodStream,
    LuluStream,
}

/// Every host, in the order links are tried.
pub const HOSTS: &[Host] = &[
    Host::Turbo,
    Host::Vidara,
    Host::DoodStream,
    Host::LuluStream,
];

/// A video of a host, by its code there, linked on `domain` (without `www.`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Video {
    pub host: Host,
    pub code: String,
    pub domain: String,
}

/// What to ask a host: a GET, or a POST of a JSON body; `accept` is the type it answers,
/// `referer` the page that asks, when the host wants one, `user_agent` the User-Agent
/// sent in place of the client's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    pub url: String,
    pub json: Option<String>,
    pub accept: &'static str,
    pub referer: Option<String>,
    pub user_agent: Option<&'static str>,
}

impl Ask {
    /// A GET of a host's JSON.
    pub fn json_get(url: String) -> Self {
        Ask {
            url,
            json: None,
            accept: "application/json",
            referer: None,
            user_agent: None,
        }
    }

    /// A POST of a JSON body, answered in JSON.
    pub fn json_post(url: String, json: String) -> Self {
        Ask {
            json: Some(json),
            ..Ask::json_get(url)
        }
    }

    /// A GET of a host's page.
    pub fn page(url: String) -> Self {
        Ask {
            url,
            json: None,
            accept: "text/html,*/*",
            referer: None,
            user_agent: None,
        }
    }
}

/// What a host's answer (a success) comes to.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// The request for the video's file.
    File(RsRequest),
    /// One more call: what to ask, and the request so far (what the answer said of the
    /// video), which the next answer completes.
    Ask(Ask, RsRequest),
    /// The host no longer has the video (its page says so).
    Gone,
}

impl Host {
    /// Its name, in errors.
    pub fn name(self) -> &'static str {
        match self {
            Host::Turbo => "Turbo",
            Host::Vidara => "Vidara",
            Host::DoodStream => "DoodStream",
            Host::LuluStream => "LuluStream",
        }
    }

    /// The video's code, from its link on this host.
    pub fn code(self, url: &str) -> Option<String> {
        match self {
            Host::Turbo => turbo::video_id(url),
            Host::Vidara => vidara::video_code(url),
            Host::DoodStream => doodstream::video_code(url),
            Host::LuluStream => lulustream::video_code(url),
        }
    }

    /// What to ask first for the video's file.
    pub fn ask(self, video: &Video) -> Ask {
        match self {
            Host::Turbo => turbo::ask(&video.code),
            Host::Vidara => vidara::ask(&video.code),
            Host::DoodStream => doodstream::ask(&video.domain, &video.code),
            Host::LuluStream => lulustream::ask(&video.domain, &video.code),
        }
    }

    /// What the host's answer (a success) to `ask` comes to, for `request`. `Err` says
    /// why there is no file.
    pub fn answer(self, request: &RsRequest, ask: &Ask, body: &[u8]) -> Result<Step, String> {
        match self {
            Host::Turbo => turbo::signed_request(request, json(self, body)?).map(Step::File),
            Host::Vidara => vidara::stream_request(request, json(self, body)?).map(Step::File),
            Host::DoodStream => doodstream::answer(request, ask, &String::from_utf8_lossy(body)),
            Host::LuluStream => lulustream::answer(request, ask, &String::from_utf8_lossy(body)),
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
            domain: link_domain(url)?,
        })
    })
}

/// A link's domain, without `www.`.
pub fn link_domain(url: &str) -> Option<String> {
    let parsed = Url::parse(url).ok()?;
    let host = parsed.host_str()?;
    Some(host.strip_prefix("www.").unwrap_or(host).to_string())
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

/// A request's headers with the browser's User-Agent ([`BROWSER_USER_AGENT`]) in place
/// of any other: for a file whose host refuses other clients.
pub fn with_browser_agent(headers: Option<Vec<(String, String)>>) -> Option<Vec<(String, String)>> {
    let mut headers: Vec<_> = (headers.unwrap_or_default().into_iter())
        .filter(|(name, _)| !name.eq_ignore_ascii_case("user-agent"))
        .collect();
    headers.push(("User-Agent".into(), BROWSER_USER_AGENT.into()));
    Some(headers)
}

// region: pages

/// The text between the first `start` and the `end` after it.
pub fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let from = text.find(start)? + start.len();
    let len = text[from..].find(end)?;
    Some(&text[from..from + len])
}

/// The text of an HTML element's content: its entities read, its spaces trimmed. `None`
/// when empty.
pub fn html_text(html: &str) -> Option<String> {
    let text = html
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#039;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&");
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// The content of a page's `<meta>` whose `name` or `property` is `name` (`og:image`).
pub fn meta(page: &str, name: &str) -> Option<String> {
    let quoted = format!("\"{name}\"");
    let mut rest = page;
    while let Some(at) = rest.find("<meta") {
        let tag = &rest[at..];
        let tag = &tag[..tag.find('>').unwrap_or(tag.len())];
        if tag.contains(&quoted) {
            return between(tag, "content=\"", "\"").and_then(html_text);
        }
        rest = &rest[at + 5..];
    }
    None
}

/// A link a page gives (an image), as a request; `None` unless `http(s)`.
pub fn link_request(url: Option<String>) -> Option<Box<RsRequest>> {
    url.filter(|url| url.starts_with("https://") || url.starts_with("http://"))
        .map(|url| Box::new(RsRequest::from_url(&url)))
}

// endregion
