# NSProvider plugin for Redseat

A request plugin for video hosts that need no account: a video's link becomes its file,
for the server to play or download. One plugin for all of them: the server asks every
request plugin about a link in turn, so one plugin for many hosts is one call, not one per
host.

A host that needs an account (its own credential) stays a plugin of its own: a plugin has
one credential.

## Hosts

| Host | Links | What it gives |
|------|-------|---------------|
| Turbo | `turbo.cr/v/<id>`, `turbo.cr/embed/<id>` | The signed file its player asks for (`/api/sign?v=<id>`): plays and downloads as it is, with no referer or cookie, for a few hours. `finalPublic`, not permanent, a video named as it was uploaded. |
| Vidara | `vidara.to/v/<code>`, `vidara.so/v/<code>`, `vjobaio.com/e/<code>` (its player) | The stream its player asks for (`POST /api/stream`, `{"filecode": "<code>"}`): an HLS playlist whose token is tied to the address that asked, for a few hours. `finalPrivate` (the server reads it: a playlist goes to yt-dlp), not permanent, a video with its title and thumbnail when the request has none. |
| DoodStream | `<domain>/d/<code>`, `<domain>/e/<code>` (its player), on any of its domains (`playmogo.com`, `dood.*`, `d000d.com`, … in `src/hosts/doodstream.rs`) | Its player page (`/e/<code>`, on the link's domain) gives a `pass_md5` path; asked with the page as referer, it answers the base of the file's link, completed as the player does (ten letters, `?token=<token>&expiry=<any>`). An MP4 tied to the address that asked, wanting the domain as referer: `finalPrivate`, not permanent, a video with its page's title and thumbnail when the request has none. |
| LuluStream | `<domain>/<code>`, `<domain>/e/<code>`, `<domain>/d/<code>` (a code of 12 lowercase letters or digits), on any of its domains (`luplaylu.com`, `lplaygo.com`, `lulustream.com`, … in `src/hosts/lulustream.rs`) | Its page (`/<code>`, on the link's domain) packs its player's setup in a script (`eval(function(p,a,c,k,e,d)…)`): unpacked, its sources give an HLS playlist tied to the address that asked, tied to the User-Agent that asked the page (a browser's) and refusing any other. `finalPrivate`, with the domain as referer and that User-Agent, not permanent, a video with its page's title and thumbnail when the request has none. |

For every host:

- The video's own link is its permanent link (`request_permanent`), `unprocessed`: a
  virtual library stores it, and the server has this plugin ask for its file again
  whenever it reads it.
- A video the host no longer has (a 404, or a page that says so) answers 410, a rate
  limit 429, another error 502; any other link is not this plugin's (404).
- The referer of the site that linked the video is not sent with its file: a file gets
  its host's referer when it wants one.
- The plugin's calls to a host send the client's own User-Agent (some hosts refuse a
  browser's over another client's connection), except LuluStream's, asked as a browser.
  The User-Agent a file wants is the one its page was asked with.
- When a host moves, put its new domain first in its `DOMAINS` (`src/hosts/<host>.rs`)
  and keep the old ones. DoodStream and LuluStream are asked on the link's own domain:
  for them, add the new domain anywhere in the list.

## A new host

In `src/hosts/`: a module with its `DOMAINS`, its link reading (`link_code`), what to ask
first (`Ask`: a GET of JSON or of a page, or a POST of a JSON body, with a referer when the
host wants one) and how to read the answer (a `Step`: the file, one more `Ask` with the
request so far, or the video gone); then a `Host` variant wired in `src/hosts/mod.rs`,
tests in `tests/hosts_test.rs`, and a row above. The plugin (`src/lib.rs`) makes the
calls (three at most) and maps the HTTP errors for every host.

## Build and test

```
cargo build --release --target wasm32-unknown-unknown
cargo test                                     # links, asks and answers, the built plugin
TURBO_VIDEO=<link> VIDARA_VIDEO=<link> DOOD_VIDEO=<link> LULU_VIDEO=<link> cargo test -- --ignored   # on the hosts themselves
```

A version bump of `Cargo.toml` on `main` publishes a release with `nsprovider.wasm`. The
version Redseat shows is the minor (0.N.0 is N): every release bumps it.

Turbo was the plugin `plugin-turbo` before: with NSProvider installed, uninstall it.
Videos already added keep working: their links are plain links, read by any request
plugin that knows them.
