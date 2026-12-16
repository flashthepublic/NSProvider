//! DoodStream: a video's page (`/d/<code>`) or player (`/e/<code>`) link, on any of its
//! domains. Its player page gives a `pass_md5` path; asked with the page as referer, that
//! path answers the base of the file's link, which the player completes.

use super::{between, html_text, link_code, link_request, meta, Ask, Step};
use rs_plugin_common_interfaces::{
    request::{RsRequest, RsRequestStatus},
    RsFileType,
};

/// The DoodStream domains a link is read from, with or without `www.`. Each one serves
/// its own links (the player is asked on the link's domain): a new domain is added here,
/// and the old ones stay.
pub const DOMAINS: &[&str] = &[
    "playmogo.com",
    "doodstream.com",
    "dood.to",
    "dood.so",
    "dood.la",
    "dood.ws",
    "dood.watch",
    "dood.wf",
    "dood.re",
    "dood.pm",
    "dood.yt",
    "dood.cx",
    "dood.sh",
    "dood.li",
    "dooood.com",
    "d0o0d.com",
    "do0od.com",
    "d000d.com",
    "d0000d.com",
    "ds2play.com",
    "ds2video.com",
    "doods.pro",
    "dsvplay.com",
    "vide0.net",
    "myvidplay.com",
];

/// The path its player asks for the file's link, on the link's domain.
const PASS_PATH: &str = "/pass_md5/";

/// The expiry the player adds to the file's link (the time it asks, in milliseconds).
/// The host reads none of it: any number does.
const EXPIRY: &str = "1";

pub fn video_code(url: &str) -> Option<String> {
    link_code(url, DOMAINS, &["d", "e"])
}

/// Its player's page, on the link's domain.
pub fn ask(domain: &str, code: &str) -> Ask {
    Ask::page(format!("https://{domain}/e/{code}"))
}

/// The player's page asks for the file's link (`pass_md5`, the page as referer), with the
/// video's title and thumbnail; that answer is the file's link. `Err` says why there is
/// none.
pub fn answer(request: &RsRequest, ask: &Ask, body: &str) -> Result<Step, String> {
    if ask.url.contains(PASS_PATH) {
        return file_request(request, ask, body).map(Step::File);
    }
    let Some(path) = pass_path(body) else {
        let title = between(body, "<title>", "</title>").unwrap_or_default();
        if title.to_ascii_lowercase().contains("not found") {
            return Ok(Step::Gone);
        }
        return Err("DoodStream gave no file for this video".into());
    };
    let origin = origin(&ask.url).ok_or("DoodStream's page has no address")?;
    let title = between(body, "<title>", "</title>")
        .and_then(html_text)
        .map(|title| match title.strip_suffix(" - DoodStream") {
            Some(title) => title.trim_end().to_string(),
            None => title,
        })
        .filter(|title| !title.is_empty());
    let thumbnail = link_request(meta(body, "og:image"));
    let so_far = RsRequest {
        title: request.title.clone().or(title),
        thumbnail: request.thumbnail.clone().or(thumbnail),
        ..request.clone()
    };
    let next = Ask {
        referer: Some(ask.url.clone()),
        ..Ask::page(format!("{origin}{path}"))
    };
    Ok(Step::Ask(next, so_far))
}

/// The `pass_md5` path in the player's page: `/pass_md5/<...>/<token>`.
fn pass_path(page: &str) -> Option<&str> {
    let from = page.find(PASS_PATH)?;
    let rest = &page[from..];
    let len = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || "/-_.".contains(c)))
        .unwrap_or(rest.len());
    let path = &rest[..len];
    let token = path.rsplit('/').next()?;
    (path.len() > PASS_PATH.len() && !token.is_empty()).then_some(path)
}

/// `https://<domain>` of a link.
fn origin(url: &str) -> Option<String> {
    let parsed = url::Url::parse(url).ok()?;
    Some(format!("{}://{}", parsed.scheme(), parsed.host_str()?))
}

/// The file's link from the `pass_md5` answer, completed as the player does: ten letters
/// or digits, the token (the last part of the `pass_md5` path) and an expiry. It is tied
/// to the address that asked and wants the domain as referer: `finalPrivate` (the server
/// reads it), not permanent.
fn file_request(request: &RsRequest, ask: &Ask, body: &str) -> Result<RsRequest, String> {
    let base = body.trim();
    if !(base.starts_with("https://") || base.starts_with("http://")) {
        return Err("DoodStream gave no file for this video".into());
    }
    let token = ask
        .url
        .rsplit('/')
        .next()
        .filter(|token| !token.is_empty())
        .ok_or("DoodStream's file has no token")?;
    let origin = origin(&ask.url).ok_or("DoodStream's file has no address")?;
    Ok(RsRequest {
        url: format!("{base}{}?token={token}&expiry={EXPIRY}", padding(token)),
        status: RsRequestStatus::FinalPrivate,
        permanent: false,
        mime: Some("video/mp4".into()),
        kind: Some(RsFileType::Video),
        referer: Some(format!("{origin}/")),
        ..request.clone()
    })
}

/// The ten letters or digits the player puts before the token (random there): from the
/// token, as the host reads none of them.
fn padding(token: &str) -> String {
    let chars: Vec<char> = token.chars().filter(char::is_ascii_alphanumeric).collect();
    if chars.is_empty() {
        return "a".repeat(10);
    }
    chars.iter().cycle().take(10).collect()
}
