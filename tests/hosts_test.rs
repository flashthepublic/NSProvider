#[allow(dead_code)]
#[path = "../src/hosts/mod.rs"]
mod hosts;

use hosts::{permanent_request, turbo, vidara, video, Ask, Host, Video};
use rs_plugin_common_interfaces::{RsFileType, RsRequest, RsRequestStatus};

// region: links

#[test]
fn a_link_is_the_video_of_its_host() {
    let of = |url: &str| video(url);
    assert_eq!(
        of("https://turbo.cr/v/abc_D-9"),
        Some(Video {
            host: Host::Turbo,
            code: "abc_D-9".into()
        })
    );
    assert_eq!(
        of("https://www.turbo.cr/embed/abc123?t=4").map(|v| v.code),
        Some("abc123".into())
    );
    assert_eq!(
        of("https://vidara.to/v/hBJr_D-6"),
        Some(Video {
            host: Host::Vidara,
            code: "hBJr_D-6".into()
        })
    );
    assert_eq!(
        of("https://www.vidara.so/v/abc123?t=4").map(|v| v.code),
        Some("abc123".into())
    );
    assert_eq!(
        of("https://vjobaio.com/e/abc123").map(|v| v.host),
        Some(Host::Vidara)
    );
}

#[test]
fn other_links_are_no_video() {
    for url in [
        "https://turbo.cr/a/album1",
        "https://turbo.cr/embed/",
        "https://turbo.cr/embed/../x",
        "https://turbo.cr/e/abc123",
        "https://vidara.to/api",
        "https://vidara.to/v/",
        "https://vidara.to/embed/abc123",
        "https://video.example/v/abc123",
        "not a link",
    ] {
        assert_eq!(video(url), None, "{url}");
    }
}

#[test]
fn a_video_link_is_permanent_as_it_is() {
    for url in [
        "https://turbo.cr/embed/abc123",
        "https://vjobaio.com/e/abc123",
    ] {
        let asked = RsRequest {
            url: url.into(),
            status: RsRequestStatus::Unprocessed,
            referer: Some("https://forum.example/".into()),
            ..Default::default()
        };
        let permanent = permanent_request(&asked).expect("a video link");
        assert!(permanent.permanent);
        assert_eq!(permanent.url, asked.url);
        assert_eq!(permanent.status, RsRequestStatus::Unprocessed);
        assert_eq!(permanent.kind, Some(RsFileType::Video));
        assert_eq!(permanent.referer, asked.referer);
    }
    assert_eq!(
        permanent_request(&RsRequest::from_url("https://video.example/v/abc")),
        None
    );
}

// endregion

// region: Turbo

#[test]
fn turbo_is_asked_for_the_signed_file() {
    assert_eq!(
        Host::Turbo.ask("abc123"),
        Ask {
            url: "https://turbo.cr/api/sign?v=abc123".into(),
            json: None
        }
    );
}

#[test]
fn turbo_s_signed_file_plays_as_it_is_with_its_name() {
    let asked = RsRequest {
        url: "https://turbo.cr/embed/abc123".into(),
        status: RsRequestStatus::Unprocessed,
        referer: Some("https://forum.example/".into()),
        title: Some("A thread".into()),
        ..Default::default()
    };
    let file = Host::Turbo
        .answer(
            &asked,
            br#"{"success":true,"url":"https://cdn.example/abc123.mp4?exp=1&token=t","filename":"abc123.mp4","original_filename":"clip.mp4"}"#,
        )
        .expect("its file");
    assert_eq!(file.url, "https://cdn.example/abc123.mp4?exp=1&token=t");
    assert_eq!(file.status, RsRequestStatus::FinalPublic);
    assert!(!file.permanent);
    assert_eq!(file.kind, Some(RsFileType::Video));
    assert_eq!(file.filename.as_deref(), Some("clip.mp4"));
    assert_eq!(file.referer, None);
    assert_eq!(file.title.as_deref(), Some("A thread"));
}

#[test]
fn a_turbo_video_without_a_file_says_why() {
    let asked = RsRequest::default();
    let gone = turbo::signed_request(
        &asked,
        serde_json::from_str(r#"{"error":"video not found","success":false}"#).unwrap(),
    );
    assert_eq!(gone.unwrap_err(), "video not found");
    assert!(Host::Turbo.answer(&asked, br#"{"success":true}"#).is_err());
}

// endregion

// region: Vidara

#[test]
fn vidara_is_asked_for_the_stream() {
    assert_eq!(
        Host::Vidara.ask("abc123"),
        Ask {
            url: "https://vidara.to/api/stream".into(),
            json: Some(r#"{"filecode":"abc123"}"#.into())
        }
    );
}

const VIDARA_ANSWER: &[u8] = br#"{"default_sub_lang":"English","filecode":"abc123","streaming_url":"https://cdn.example/hls/xyz/master.m3u8?token=t","subtitles":null,"thumbnail":"https://thumbs.example/abc.jpg","title":"Sample video","vast_ads":"","vast_provider":"","view_token":"v1.x"}"#;

#[test]
fn vidara_s_stream_is_read_by_the_server_with_its_title_and_thumbnail() {
    let asked = RsRequest {
        url: "https://vidara.to/v/abc123".into(),
        status: RsRequestStatus::Unprocessed,
        permanent: true,
        referer: Some("https://forum.example/".into()),
        origin_url: Some("https://forum.example/posts/1/".into()),
        ..Default::default()
    };
    let file = Host::Vidara.answer(&asked, VIDARA_ANSWER).unwrap();
    assert_eq!(file.url, "https://cdn.example/hls/xyz/master.m3u8?token=t");
    assert_eq!(file.status, RsRequestStatus::FinalPrivate);
    assert!(!file.permanent);
    assert_eq!(file.kind, Some(RsFileType::Video));
    assert_eq!(file.title.as_deref(), Some("Sample video"));
    assert_eq!(
        file.thumbnail.as_deref(),
        Some(&RsRequest::from_url("https://thumbs.example/abc.jpg"))
    );
    assert_eq!(file.referer, None);
    assert_eq!(file.origin_url, asked.origin_url);

    // What the request already says is kept.
    let named = RsRequest {
        title: Some("Posted title".into()),
        thumbnail: Some(Box::new(RsRequest::from_url("https://forum.example/t.jpg"))),
        ..asked
    };
    let file = Host::Vidara.answer(&named, VIDARA_ANSWER).unwrap();
    assert_eq!(file.title.as_deref(), Some("Posted title"));
    assert_eq!(file.thumbnail, named.thumbnail);
}

#[test]
fn a_vidara_answer_without_a_stream_says_why() {
    let asked = RsRequest::from_url("https://vidara.to/v/abc123");
    assert_eq!(
        Host::Vidara
            .answer(&asked, br#"{"error":"Video not found"}"#)
            .unwrap_err(),
        "Video not found"
    );
    assert_eq!(
        vidara::stream_request(
            &asked,
            serde_json::from_str(r#"{"streaming_url":""}"#).unwrap()
        )
        .unwrap_err(),
        "Vidara gave no stream for this video"
    );
    assert!(Host::Vidara
        .answer(&asked, b"<html>")
        .unwrap_err()
        .starts_with("Vidara answered unreadable JSON"));
}

// endregion
