//! Calls the built plugin (`cargo build --release --target wasm32-unknown-unknown`
//! first). The ignored tests call the hosts themselves, each with a video's link:
//! `TURBO_VIDEO=<link> VIDARA_VIDEO=<link> DOOD_VIDEO=<link> LULU_VIDEO=<link> cargo test -- --ignored`.

use extism::*;
use rs_plugin_common_interfaces::{
    request::{RsRequest, RsRequestPluginRequest},
    PluginInformation, RsFileType, RsRequestStatus,
};

fn build_plugin() -> Plugin {
    let wasm = Wasm::file("target/wasm32-unknown-unknown/release/nsprovider.wasm");
    let manifest = Manifest::new([wasm]).with_allowed_host("*");
    Plugin::new(&manifest, [], true).expect("Failed to create plugin")
}

fn call(plugin: &mut Plugin, export: &str, url: &str) -> Result<RsRequest, Error> {
    let input = RsRequestPluginRequest {
        request: RsRequest {
            url: url.into(),
            status: RsRequestStatus::Unprocessed,
            ..Default::default()
        },
        credential: None,
        params: None,
    };
    let input = serde_json::to_string(&input).unwrap();
    let output = plugin.call::<&str, &str>(export, &input)?;
    Ok(serde_json::from_str(output).unwrap())
}

#[test]
fn its_infos_carry_its_repo() {
    let mut plugin = build_plugin();
    let output = plugin.call::<&str, &str>("infos", "").unwrap();
    let infos: PluginInformation = serde_json::from_str(output).unwrap();
    assert_eq!(infos.name, "NSProvider");
    assert_eq!(infos.version, 2);
    assert_eq!(
        infos.repo.as_deref(),
        Some("https://github.com/flashthepublic/NSProvider")
    );
}

#[test]
#[ignore = "calls Turbo"]
fn a_turbo_link_gives_its_signed_file() {
    let video = std::env::var("TURBO_VIDEO").expect("TURBO_VIDEO: a video's link");
    let mut plugin = build_plugin();
    let file = call(&mut plugin, "process", &video).expect("its file");
    assert_eq!(file.status, RsRequestStatus::FinalPublic);
    assert_eq!(file.kind, Some(RsFileType::Video));
    assert!(file.url.starts_with("https://"), "{}", file.url);
    assert!(file.filename.is_some());
}

#[test]
#[ignore = "calls Vidara"]
fn a_vidara_link_gives_its_stream() {
    let video = std::env::var("VIDARA_VIDEO").expect("VIDARA_VIDEO: a video's link");
    let mut plugin = build_plugin();
    let file = call(&mut plugin, "process", &video).expect("its stream");
    assert_eq!(file.status, RsRequestStatus::FinalPrivate);
    assert_eq!(file.kind, Some(RsFileType::Video));
    assert!(file.url.contains(".m3u8"), "{}", file.url);
    assert!(file.title.is_some());
    assert!(file.thumbnail.is_some());
}

#[test]
#[ignore = "calls Vidara"]
fn a_video_the_host_no_longer_has_is_gone() {
    let mut plugin = build_plugin();
    let error = call(&mut plugin, "process", "https://vidara.to/v/zzzzzzzzzzzz").unwrap_err();
    assert!(
        error.to_string().contains("This Vidara video is gone"),
        "{error}"
    );
}

#[test]
#[ignore = "calls DoodStream"]
fn a_doodstream_link_gives_its_file() {
    let video = std::env::var("DOOD_VIDEO").expect("DOOD_VIDEO: a video's link");
    let mut plugin = build_plugin();
    let file = call(&mut plugin, "process", &video).expect("its file");
    assert_eq!(file.status, RsRequestStatus::FinalPrivate);
    assert_eq!(file.kind, Some(RsFileType::Video));
    assert!(file.url.contains("?token="), "{}", file.url);
    assert!(file.referer.is_some());
    assert!(file.title.is_some());
}

#[test]
#[ignore = "calls LuluStream"]
fn a_lulustream_link_gives_its_stream() {
    let video = std::env::var("LULU_VIDEO").expect("LULU_VIDEO: a video's link");
    let mut plugin = build_plugin();
    let file = call(&mut plugin, "process", &video).expect("its stream");
    assert_eq!(file.status, RsRequestStatus::FinalPrivate);
    assert_eq!(file.kind, Some(RsFileType::Video));
    assert!(file.url.contains(".m3u8"), "{}", file.url);
    assert!(file.title.is_some());
    assert!(file.thumbnail.is_some());
}

#[test]
#[ignore = "calls DoodStream and LuluStream"]
fn videos_these_hosts_no_longer_have_are_gone() {
    let mut plugin = build_plugin();
    for (link, host) in [
        ("https://playmogo.com/d/zzzzzzzzzzzz", "DoodStream"),
        ("https://luplaylu.com/zzzzzzzzzzzz", "LuluStream"),
    ] {
        let error = call(&mut plugin, "process", link).unwrap_err();
        assert!(
            error
                .to_string()
                .contains(&format!("This {host} video is gone")),
            "{error}"
        );
    }
}

#[test]
fn other_links_are_not_its() {
    let mut plugin = build_plugin();
    let error = call(&mut plugin, "process", "https://video.example/v/abc").unwrap_err();
    assert!(error.to_string().contains("Not supported"), "{error}");
}

#[test]
fn a_video_link_is_its_permanent_link() {
    let mut plugin = build_plugin();
    for link in [
        "https://turbo.cr/v/abc123",
        "https://vidara.to/v/abc123",
        "https://playmogo.com/d/abc123",
        "https://luplaylu.com/abcdefgh1234",
    ] {
        let permanent = call(&mut plugin, "request_permanent", link).expect("a permanent link");
        assert!(permanent.permanent);
        assert_eq!(permanent.url, link);
        assert_eq!(permanent.status, RsRequestStatus::Unprocessed);
    }
    let error = call(
        &mut plugin,
        "request_permanent",
        "https://video.example/v/abc",
    )
    .unwrap_err();
    assert!(error.to_string().contains("Not supported"), "{error}");
}
