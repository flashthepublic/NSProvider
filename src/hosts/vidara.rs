//! Vidara: a video's page (`/v/<code>`) or player (`/e/<code>`) link, and the stream its
//! player asks for.

use super::{link_code, Ask};
use rs_plugin_common_interfaces::{
    request::{RsRequest, RsRequestStatus},
    RsFileType,
};
use serde::{Deserialize, Serialize};

/// The Vidara domains a link is read from, with or without `www.`: its sites and the
/// domain of its player. The first one is the current domain, the one asked for the
/// stream. When the site moves, put the new domain first and keep the old ones, so their
/// links still work.
pub const DOMAINS: &[&str] = &["vidara.to", "vidara.so", "vjobaio.com"];

pub fn video_code(url: &str) -> Option<String> {
    link_code(url, DOMAINS, &["v", "e"])
}

#[derive(Serialize)]
struct StreamAsk<'a> {
    filecode: &'a str,
}

/// What its player asks: the video's stream, a POST of its code.
pub fn ask(code: &str) -> Ask {
    Ask {
        url: format!("https://{}/api/stream", DOMAINS[0]),
        json: Some(serde_json::to_string(&StreamAsk { filecode: code }).unwrap_or_default()),
    }
}

/// The answer of [`ask`].
#[derive(Debug, Deserialize)]
pub struct Stream {
    pub streaming_url: Option<String>,
    pub title: Option<String>,
    pub thumbnail: Option<String>,
    pub error: Option<String>,
}

/// The request for the video's stream, from the answer: an HLS playlist the server reads
/// (the server has yt-dlp download a playlist). Its link holds a token for the address
/// that asked, valid a few hours: it is `finalPrivate` (a client can't play it) and not
/// permanent. `Err` says why there is none.
pub fn stream_request(request: &RsRequest, stream: Stream) -> Result<RsRequest, String> {
    let url = match stream.streaming_url {
        Some(url) if url.starts_with("https://") || url.starts_with("http://") => url,
        _ => {
            return Err(stream
                .error
                .unwrap_or_else(|| "Vidara gave no stream for this video".into()))
        }
    };
    let thumbnail = (stream.thumbnail)
        .filter(|url| !url.is_empty())
        .map(|url| Box::new(RsRequest::from_url(&url)));
    Ok(RsRequest {
        url,
        status: RsRequestStatus::FinalPrivate,
        permanent: false,
        kind: Some(RsFileType::Video),
        title: request
            .title
            .clone()
            .or(stream.title.filter(|title| !title.is_empty())),
        thumbnail: request.thumbnail.clone().or(thumbnail),
        // The stream wants nothing more: the site that linked the video (its referer)
        // is not sent with it.
        referer: None,
        ..request.clone()
    })
}
