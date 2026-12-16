use extism_pdk::{http, plugin_fn, FnResult, HttpRequest, Json, WithReturnCode};
use rs_plugin_common_interfaces::{
    request::{RsRequest, RsRequestPluginRequest},
    PluginInformation, PluginType,
};

pub mod hosts;

use hosts::Step;

/// The version Redseat shows for the plugin: the minor of the crate version
/// (0.N.0 is version N), so a release can't report an older number.
const PLUGIN_VERSION: u16 = parse_version(env!("CARGO_PKG_VERSION_MINOR"));

const fn parse_version(digits: &str) -> u16 {
    let bytes = digits.as_bytes();
    let mut value = 0u16;
    let mut i = 0;
    while i < bytes.len() {
        value = value * 10 + (bytes[i] - b'0') as u16;
        i += 1;
    }
    value
}

#[plugin_fn]
pub fn infos() -> FnResult<Json<PluginInformation>> {
    Ok(Json(PluginInformation {
        name: "NSProvider".into(),
        capabilities: vec![PluginType::Request],
        version: PLUGIN_VERSION,
        interface_version: 1,
        repo: Some("https://github.com/flashthepublic/NSProvider".into()),
        publisher: "lamruil".into(),
        description: "Video hosts without an account: a video's link (Turbo, Vidara, DoodStream, LuluStream) plays and downloads its file.".into(),
        ..Default::default()
    }))
}

fn error(message: impl Into<String>, code: i32) -> WithReturnCode<extism_pdk::Error> {
    WithReturnCode::new(extism_pdk::Error::msg(message.into()), code)
}

/// The most calls a video's file takes (a host's page, then what it asks).
const MAX_ASKS: usize = 3;

/// A video's link on one of the hosts becomes its file; any other link is not ours (404).
#[plugin_fn]
pub fn process(Json(input): Json<RsRequestPluginRequest>) -> FnResult<Json<RsRequest>> {
    let mut request = input.request;
    let Some(video) = hosts::video(&request.url) else {
        return Err(error("Not supported", 404));
    };
    let host = video.host;
    let gone = || error(format!("This {} video is gone", host.name()), 410);
    let mut ask = host.ask(&video);
    for _ in 0..MAX_ASKS {
        // The client's own User-Agent unless the host wants another: a browser's, over
        // this client's connection, is what some hosts refuse.
        let mut call = HttpRequest::new(&ask.url).with_header("Accept", ask.accept);
        if let Some(user_agent) = ask.user_agent {
            call = call.with_header("User-Agent", user_agent);
        }
        if let Some(referer) = &ask.referer {
            call = call.with_header("Referer", referer);
        }
        if ask.json.is_some() {
            call = call
                .with_method("POST")
                .with_header("Content-Type", "application/json");
        }
        let answer = http::request::<String>(&call, ask.json.clone())?;
        let status = answer.status_code();
        if status == 404 {
            return Err(gone());
        }
        if status == 429 {
            return Err(error(format!("{} asks to wait (429)", host.name()), 429));
        }
        if !(200..300).contains(&status) {
            return Err(error(format!("{} answered {status}", host.name()), 502));
        }
        match host.answer(&request, &ask, &answer.body()) {
            Ok(Step::File(file)) => return Ok(Json(file)),
            Ok(Step::Gone) => return Err(gone()),
            Ok(Step::Ask(next, so_far)) => (ask, request) = (next, so_far),
            Err(message) => return Err(error(message, 502)),
        }
    }
    Err(error(format!("{} asked too many times", host.name()), 502))
}

/// A video's link, kept as it is: the server reads it again (`process`) when it
/// downloads it. Any other link is not ours (404).
#[plugin_fn]
pub fn request_permanent(Json(input): Json<RsRequestPluginRequest>) -> FnResult<Json<RsRequest>> {
    hosts::permanent_request(&input.request)
        .map(Json)
        .ok_or_else(|| error("Not supported", 404))
}
