//! Turbo: a video's page (`/v/<id>`) or embed (`/embed/<id>`) link, and the signed file
//! its player asks for.

use super::{link_code, Ask};
use rs_plugin_common_interfaces::{
    request::{RsRequest, RsRequestStatus},
    RsFileType,
};
use serde::Deserialize;

/// The Turbo domains a link is read from, with or without `www.`. The first one is the
/// current domain, the one asked for the signed file. When the site moves, put the new
/// domain first and keep the old ones, so their links still work.
pub const DOMAINS: &[&str] = &["turbo.cr"];

pub fn video_id(url: &str) -> Option<String> {
    link_code(url, DOMAINS, &["v", "embed"])
}

/// What its player asks: the video's signed file.
pub fn ask(id: &str) -> Ask {
    Ask {
        url: format!("https://{}/api/sign?v={}", DOMAINS[0], id),
        json: None,
    }
}

/// The answer of [`ask`].
#[derive(Debug, Deserialize)]
pub struct Signed {
    #[serde(default)]
    pub success: bool,
    pub url: Option<String>,
    pub original_filename: Option<String>,
    pub filename: Option<String>,
    pub error: Option<String>,
}

/// The request for the video's file, from the signed answer: its link plays and
/// downloads as it is, for a few hours (it is not permanent). `Err` says why there is
/// none.
pub fn signed_request(request: &RsRequest, signed: Signed) -> Result<RsRequest, String> {
    let url = match (signed.success, signed.url) {
        (true, Some(url)) if !url.is_empty() => url,
        _ => {
            return Err(signed
                .error
                .unwrap_or_else(|| "Turbo gave no file for this video".into()))
        }
    };
    let filename = (signed.original_filename)
        .or(signed.filename)
        .filter(|name| !name.is_empty());
    Ok(RsRequest {
        url,
        status: RsRequestStatus::FinalPublic,
        permanent: false,
        mime: Some("video/mp4".into()),
        kind: Some(RsFileType::Video),
        filename: request.filename.clone().or(filename),
        // The signed link wants nothing more: the site that linked the video (its
        // referer) is not sent with it.
        referer: None,
        ..request.clone()
    })
}
