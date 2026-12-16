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

For every host:

- The video's own link is its permanent link (`request_permanent`), `unprocessed`: a
  virtual library stores it, and the server has this plugin ask for its file again
  whenever it reads it.
- A video the host no longer has answers 410, a rate limit 429, another error 502; any
  other link is not this plugin's (404).
- The referer of the site that linked the video is not sent with its file.
- When a host moves, put its new domain first in its `DOMAINS` (`src/hosts/<host>.rs`)
  and keep the old ones.

## A new host

In `src/hosts/`: a module with its `DOMAINS`, its link reading (`link_code`), what to ask
(`Ask`: a GET, or a POST of a JSON body) and how to read the answer; then a `Host` variant
wired in `src/hosts/mod.rs`, tests in `tests/hosts_test.rs`, and a row above. The plugin
(`src/lib.rs`) makes the call and maps the HTTP errors for every host.

## Build and test

```
cargo build --release --target wasm32-unknown-unknown
cargo test                                     # links, asks and answers, the built plugin
TURBO_VIDEO=<link> VIDARA_VIDEO=<link> cargo test -- --ignored   # on the hosts themselves
```

A version bump of `Cargo.toml` on `main` publishes a release with `nsprovider.wasm`. The
version Redseat shows is the minor (0.N.0 is N): every release bumps it.

Turbo was the plugin `plugin-turbo` before: with NSProvider installed, uninstall it.
Videos already added keep working: their links are plain links, read by any request
plugin that knows them.
