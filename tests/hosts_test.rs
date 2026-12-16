#[allow(dead_code)]
#[path = "../src/hosts/mod.rs"]
mod hosts;

use hosts::{
    doodstream, lulustream, permanent_request, turbo, vidara, video, Ask, Host, Step, Video,
    BROWSER_USER_AGENT,
};
use rs_plugin_common_interfaces::{RsFileType, RsRequest, RsRequestStatus};

/// The first ask for a link's video.
fn ask(url: &str) -> Ask {
    let video = video(url).expect("a video link");
    video.host.ask(&video)
}

/// What a host's answer to the first ask for `request`'s link comes to, as a file: `Err`
/// for an error, or another step.
fn answer_of(host: Host, request: &RsRequest, body: &[u8]) -> Result<RsRequest, String> {
    let link = if request.url.is_empty() {
        default_link(host)
    } else {
        request.url.clone()
    };
    let asked = ask(&link);
    match host.answer(request, &asked, body)? {
        Step::File(file) => Ok(file),
        other => Err(format!("not a file: {other:?}")),
    }
}

fn default_link(host: Host) -> String {
    match host {
        Host::Turbo => "https://turbo.cr/v/abc123",
        Host::Vidara => "https://vidara.to/v/abc123",
        Host::DoodStream => "https://playmogo.com/d/abc123",
        Host::LuluStream => "https://luplaylu.com/abcdefgh1234",
    }
    .into()
}

// region: links

#[test]
fn a_link_is_the_video_of_its_host() {
    let of = |url: &str| video(url);
    assert_eq!(
        of("https://turbo.cr/v/abc_D-9"),
        Some(Video {
            host: Host::Turbo,
            code: "abc_D-9".into(),
            domain: "turbo.cr".into()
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
            code: "hBJr_D-6".into(),
            domain: "vidara.to".into()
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
        ask("https://turbo.cr/v/abc123"),
        Ask {
            url: "https://turbo.cr/api/sign?v=abc123".into(),
            json: None,
            accept: "application/json",
            referer: None,
            user_agent: None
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
    let file = answer_of(Host::Turbo, &asked,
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
    assert!(answer_of(Host::Turbo, &asked, br#"{"success":true}"#).is_err());
}

// endregion

// region: Vidara

#[test]
fn vidara_is_asked_for_the_stream() {
    assert_eq!(
        ask("https://vidara.to/v/abc123"),
        Ask {
            url: "https://vidara.to/api/stream".into(),
            json: Some(r#"{"filecode":"abc123"}"#.into()),
            accept: "application/json",
            referer: None,
            user_agent: None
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
    let file = answer_of(Host::Vidara, &asked, VIDARA_ANSWER).unwrap();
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
    let file = answer_of(Host::Vidara, &named, VIDARA_ANSWER).unwrap();
    assert_eq!(file.title.as_deref(), Some("Posted title"));
    assert_eq!(file.thumbnail, named.thumbnail);
}

#[test]
fn a_vidara_answer_without_a_stream_says_why() {
    let asked = RsRequest::from_url("https://vidara.to/v/abc123");
    assert_eq!(
        answer_of(Host::Vidara, &asked, br#"{"error":"Video not found"}"#).unwrap_err(),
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
    assert!(answer_of(Host::Vidara, &asked, b"<html>")
        .unwrap_err()
        .starts_with("Vidara answered unreadable JSON"));
}

// endregion

// region: DoodStream

#[test]
fn doodstream_links_are_its_videos_on_any_of_its_domains() {
    assert_eq!(
        video("https://playmogo.com/d/abc123"),
        Some(Video {
            host: Host::DoodStream,
            code: "abc123".into(),
            domain: "playmogo.com".into()
        })
    );
    assert_eq!(
        video("https://www.dood.to/e/abc123").map(|v| (v.host, v.domain)),
        Some((Host::DoodStream, "dood.to".into()))
    );
    for url in [
        "https://playmogo.com/f/abc123",
        "https://playmogo.com/d/",
        "https://dood.example/d/abc123",
    ] {
        assert_eq!(video(url), None, "{url}");
    }
}

#[test]
fn doodstream_is_asked_its_player_on_the_link_s_domain() {
    assert_eq!(
        ask("https://playmogo.com/d/abc123"),
        Ask {
            url: "https://playmogo.com/e/abc123".into(),
            json: None,
            accept: "text/html,*/*",
            referer: None,
            user_agent: None
        }
    );
}

const DOOD_PAGE: &str = r#"<html><head><title>Sample &amp; video - DoodStream</title>
<meta name="og:image" content="https://thumbs.example/abc.jpg"></head><body>
<script>$.get('/pass_md5/123-45-67-abcdef/tok9xyz', function(data) { dsplayer.src(data + makePlay()); });</script>
</body></html>"#;

#[test]
fn doodstream_s_player_asks_for_the_file_s_link_with_the_page_as_referer() {
    let asked = RsRequest {
        url: "https://playmogo.com/d/abc123".into(),
        status: RsRequestStatus::Unprocessed,
        referer: Some("https://forum.example/".into()),
        ..Default::default()
    };
    let page = ask(&asked.url);
    let Ok(Step::Ask(next, so_far)) = Host::DoodStream.answer(&asked, &page, DOOD_PAGE.as_bytes())
    else {
        panic!("one more ask");
    };
    assert_eq!(
        next.url,
        "https://playmogo.com/pass_md5/123-45-67-abcdef/tok9xyz"
    );
    assert_eq!(
        next.referer.as_deref(),
        Some("https://playmogo.com/e/abc123")
    );
    assert_eq!(so_far.title.as_deref(), Some("Sample & video"));
    assert_eq!(
        so_far.thumbnail.as_deref(),
        Some(&RsRequest::from_url("https://thumbs.example/abc.jpg"))
    );

    // Its answer is the base of the file's link, completed as the player does.
    let Ok(Step::File(file)) =
        Host::DoodStream.answer(&so_far, &next, b"https://cdn.example/abc~\n")
    else {
        panic!("its file");
    };
    assert_eq!(
        file.url,
        "https://cdn.example/abc~tok9xyztok?token=tok9xyz&expiry=1"
    );
    assert_eq!(file.status, RsRequestStatus::FinalPrivate);
    assert!(!file.permanent);
    assert_eq!(file.kind, Some(RsFileType::Video));
    assert_eq!(file.mime.as_deref(), Some("video/mp4"));
    assert_eq!(file.referer.as_deref(), Some("https://playmogo.com/"));
    assert_eq!(file.headers, None);
    assert_eq!(file.title.as_deref(), Some("Sample & video"));
}

#[test]
fn a_doodstream_page_without_its_player_is_a_video_gone_or_an_error() {
    let asked = RsRequest::from_url("https://playmogo.com/d/abc123");
    let page = ask(&asked.url);
    let gone = b"<html><title>Video not found | DoodStream</title></html>";
    assert_eq!(Host::DoodStream.answer(&asked, &page, gone), Ok(Step::Gone));
    assert_eq!(
        Host::DoodStream.answer(&asked, &page, b"<html><title>Hi</title></html>"),
        Err("DoodStream gave no file for this video".into())
    );
    let pass = Ask::page("https://playmogo.com/pass_md5/1-2/tok".into());
    assert!(doodstream::answer(&asked, &pass, "RELOAD").is_err());
}

// endregion

// region: LuluStream

#[test]
fn lulustream_links_are_its_videos_on_any_of_its_domains() {
    for url in [
        "https://luplaylu.com/abcdefgh1234",
        "https://lplaygo.com/e/abcdefgh1234",
        "https://www.lulustream.com/d/abcdefgh1234",
    ] {
        assert_eq!(
            video(url).map(|v| (v.host, v.code)),
            Some((Host::LuluStream, "abcdefgh1234".into())),
            "{url}"
        );
    }
    for url in [
        "https://luplaylu.com/login",
        "https://luplaylu.com/ABCDEFGH1234",
        "https://luplaylu.com/abcdefgh1234/x",
        "https://lulu.example/abcdefgh1234",
    ] {
        assert_eq!(video(url), None, "{url}");
    }
}

#[test]
fn lulustream_is_asked_the_video_s_page_on_the_link_s_domain_as_a_browser() {
    let page = ask("https://lplaygo.com/e/abcdefgh1234");
    assert_eq!(page.url, "https://lplaygo.com/abcdefgh1234");
    // Its stream's token is tied to that User-Agent: the stream carries the same.
    assert_eq!(page.user_agent, Some(BROWSER_USER_AGENT));
}

const LULU_PAGE: &str = r#"<html><head><title>Loading...</title></head><body>
<h1 class="h5">Sample &amp; video</h1>
<script type='text/javascript'>eval(function(p,a,c,k,e,d){while(c--)if(k[c])p=p.replace(new RegExp('\b'+c.toString(a)+'\b','g'),k[c]);return p}('1("2").3({4:[{5:"6://7.8/9/a.b?c=d"}],e:"6://f.8/0.g",h:\'i\'});',36,19,'|jwplayer|vplayer|setup|sources|file|https|cdn|example|hls2|master|m3u8|t|tok_1|image|thumbs|jpg|preload|none'.split('|')))
</script></body></html>"#;

#[test]
fn a_packed_player_is_unpacked() {
    assert_eq!(
        lulustream::unpack(LULU_PAGE).as_deref(),
        Some(
            r#"jwplayer("vplayer").setup({sources:[{file:"https://cdn.example/hls2/master.m3u8?t=tok_1"}],image:"https://thumbs.example/0.jpg",preload:'none'});"#
        )
    );
    assert_eq!(lulustream::unpack("<html>no player</html>"), None);
}

#[test]
fn lulustream_s_stream_is_read_by_the_server_as_a_browser() {
    let asked = RsRequest {
        url: "https://luplaylu.com/abcdefgh1234".into(),
        status: RsRequestStatus::Unprocessed,
        referer: Some("https://forum.example/".into()),
        ..Default::default()
    };
    let file = answer_of(Host::LuluStream, &asked, LULU_PAGE.as_bytes()).unwrap();
    assert_eq!(file.url, "https://cdn.example/hls2/master.m3u8?t=tok_1");
    assert_eq!(file.status, RsRequestStatus::FinalPrivate);
    assert!(!file.permanent);
    assert_eq!(file.kind, Some(RsFileType::Video));
    assert_eq!(file.title.as_deref(), Some("Sample & video"));
    assert_eq!(
        file.thumbnail.as_deref(),
        Some(&RsRequest::from_url("https://thumbs.example/0.jpg"))
    );
    assert_eq!(file.referer.as_deref(), Some("https://luplaylu.com/"));
    assert_eq!(
        file.headers,
        Some(vec![("User-Agent".into(), BROWSER_USER_AGENT.into())])
    );
}

#[test]
fn a_lulustream_page_without_its_player_is_a_video_gone_or_an_error() {
    let asked = RsRequest::from_url("https://luplaylu.com/abcdefgh1234");
    let page = ask(&asked.url);
    assert_eq!(
        Host::LuluStream.answer(&asked, &page, b"<html><h1>Not Found</h1></html>"),
        Ok(Step::Gone)
    );
    assert_eq!(
        Host::LuluStream.answer(&asked, &page, b"<html>Hello</html>"),
        Err("LuluStream gave no player for this video".into())
    );
}

// endregion
