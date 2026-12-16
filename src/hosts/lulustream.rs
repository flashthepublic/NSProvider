//! LuluStream: a video's page (`/<code>`), player (`/e/<code>`) or download (`/d/<code>`)
//! link, on any of its domains. Its page holds the player's setup packed in a script
//! (`eval(function(p,a,c,k,e,d)…)`): unpacked, its sources give the video's stream.

use super::{between, html_text, link_request, with_browser_agent, Ask, Step, BROWSER_USER_AGENT};
use rs_plugin_common_interfaces::{
    request::{RsRequest, RsRequestStatus},
    RsFileType,
};
use url::Url;

/// The LuluStream domains a link is read from, with or without `www.`. Each one serves
/// its own links (the page is asked on the link's domain, which may send it on to
/// another): a new domain is added here, and the old ones stay.
pub const DOMAINS: &[&str] = &[
    "luplaylu.com",
    "lplaygo.com",
    "lulustream.com",
    "luluvdo.com",
    "luluvdoo.com",
    "luluvid.com",
    "lulu.st",
];

/// A video's code: twelve lowercase letters or digits.
const CODE_LEN: usize = 12;

pub fn video_code(url: &str) -> Option<String> {
    let parsed = Url::parse(url).ok()?;
    let host = parsed.host_str()?;
    if !DOMAINS.contains(&host.strip_prefix("www.").unwrap_or(host)) {
        return None;
    }
    let segments: Vec<&str> = parsed.path_segments()?.filter(|s| !s.is_empty()).collect();
    let code = match segments.as_slice() {
        [code] => *code,
        ["e" | "d", code] => *code,
        _ => return None,
    };
    (code.len() == CODE_LEN
        && code
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
    .then(|| code.to_string())
}

/// The video's page, on the link's domain: its player, and its title. Asked as a browser:
/// the stream's token is tied to the User-Agent that asked the page, and the stream
/// refuses any but a browser's.
pub fn ask(domain: &str, code: &str) -> Ask {
    Ask {
        user_agent: Some(BROWSER_USER_AGENT),
        ..Ask::page(format!("https://{domain}/{code}"))
    }
}

/// The video's stream from its page, with its title and thumbnail. `Err` says why there
/// is none.
pub fn answer(request: &RsRequest, ask: &Ask, body: &str) -> Result<Step, String> {
    let Some(setup) = unpack(body) else {
        if body.contains("Not Found") || body.contains("not found") {
            return Ok(Step::Gone);
        }
        return Err("LuluStream gave no player for this video".into());
    };
    let stream = js_values(&setup, "file")
        .into_iter()
        .find(|url| is_link(url) && (url.contains(".m3u8") || url.contains(".mp4")))
        .ok_or("LuluStream gave no stream for this video")?;
    let thumbnail = link_request(js_values(&setup, "image").into_iter().next());
    let title = between(body, "<h1", "</h1>")
        .and_then(|h1| h1.split_once('>'))
        .and_then(|(_, text)| html_text(text));
    let origin = Url::parse(&ask.url)
        .ok()
        .and_then(|url| Some(format!("{}://{}/", url.scheme(), url.host_str()?)));
    Ok(Step::File(RsRequest {
        url: stream,
        status: RsRequestStatus::FinalPrivate,
        permanent: false,
        kind: Some(RsFileType::Video),
        title: request.title.clone().or(title),
        thumbnail: request.thumbnail.clone().or(thumbnail),
        referer: origin,
        headers: with_browser_agent(request.headers.clone()),
        ..request.clone()
    }))
}

fn is_link(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// Every `<name>:"<value>"` of a script, in order.
fn js_values(script: &str, name: &str) -> Vec<String> {
    let key = format!("{name}:\"");
    script
        .match_indices(&key)
        // Only the key itself, not the end of a longer one (`profile:`).
        .filter(|(at, _)| {
            !script[..*at]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
        })
        .filter_map(|(at, _)| {
            let rest = &script[at + key.len()..];
            Some(rest[..rest.find('"')?].to_string())
        })
        .collect()
}

/// The script a page packs (`eval(function(p,a,c,k,e,d){…}('<p>',<a>,<c>,'<k>'.split('|')…`):
/// each word of `p` that is a number in base `a` is the word of `k` at that place, when
/// there is one. `None` for a page without one.
pub fn unpack(page: &str) -> Option<String> {
    let start = page.find("eval(function(p,a,c,k,e,d)")?;
    let rest = &page[start..];
    let rest = &rest[rest.find("}('")? + 3..];
    let (payload, rest) = js_string(rest)?;
    let rest = rest.strip_prefix(',')?;
    let (base, rest) = rest.split_once(',')?;
    let base: u32 = base.trim().parse().ok()?;
    let (_count, rest) = rest.split_once(',')?;
    let rest = rest.trim_start().strip_prefix('\'')?;
    let (words, _) = js_string(rest)?;
    let words: Vec<&str> = words.split('|').collect();
    if !(2..=62).contains(&base) {
        return None;
    }

    let mut out = String::with_capacity(payload.len() * 2);
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        match number(word, base)
            .and_then(|n| words.get(n))
            .filter(|w| !w.is_empty())
        {
            Some(replacement) => out.push_str(replacement),
            None => out.push_str(word),
        }
        word.clear();
    };
    for c in payload.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    Some(out)
}

/// A single-quoted JavaScript string's text (after its opening quote), its `\'` and `\\`
/// read, and what follows its closing quote.
fn js_string(text: &str) -> Option<(String, &str)> {
    let mut value = String::new();
    let mut chars = text.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '\\' => match chars.next()? {
                (_, '\'') => value.push('\''),
                (_, '\\') => value.push('\\'),
                (_, other) => {
                    value.push('\\');
                    value.push(other);
                }
            },
            '\'' => return Some((value, &text[at + 1..])),
            c => value.push(c),
        }
    }
    None
}

/// A word as the packer writes a number in `base` (digits, then `a`–`z`, then `A`–`Z`),
/// with no leading zero; `None` for any other word.
fn number(word: &str, base: u32) -> Option<usize> {
    if word.is_empty() || word.len() > 8 || (word.len() > 1 && word.starts_with('0')) {
        return None;
    }
    let mut value: usize = 0;
    for c in word.chars() {
        let digit = match c {
            '0'..='9' => c as u32 - '0' as u32,
            'a'..='z' => c as u32 - 'a' as u32 + 10,
            'A'..='Z' => c as u32 - 'A' as u32 + 36,
            _ => return None,
        };
        if digit >= base {
            return None;
        }
        value = value * base as usize + digit as usize;
    }
    Some(value)
}
