# nervedeck-sdk

[![CI](https://github.com/NerveDeck/nervedeck-sdk/actions/workflows/ci.yml/badge.svg)](https://github.com/NerveDeck/nervedeck-sdk/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-AGPL--3.0-blue)](LICENSE)
[![Stars](https://img.shields.io/github/stars/NerveDeck/nervedeck-sdk?style=flat)](https://github.com/NerveDeck/nervedeck-sdk/stargazers)
[![Ko-fi](https://img.shields.io/badge/Ko--fi-buy_me_a_coffee-FF5E5B?logo=ko-fi&logoColor=white)](https://ko-fi.com/codewrath)
[![GitHub Sponsors](https://img.shields.io/badge/GitHub_Sponsors-sponsor-EA4AAA?logo=githubsponsors&logoColor=white)](https://github.com/sponsors/HarshalKudale)

Elgato's Stream Deck TypeScript SDK (`@elgato/streamdeck` 3.0.7) in Rust. A plugin written with it is
a Stream Deck plugin: it runs in Stream Deck and in NerveDeck, on Windows, macOS and (in NerveDeck)
Linux.

```rust
use nervedeck_sdk::{stream_deck, KeyDownEvent, SingletonAction};

struct Ping;

impl SingletonAction for Ping {
    fn manifest_id(&self) -> &str {
        "com.example.demo.ping"
    }
    fn on_key_down(&self, ev: KeyDownEvent) {
        ev.action.show_ok();
    }
}

fn main() -> nervedeck_sdk::Result {
    stream_deck::actions::register_action(Ping)?;
    stream_deck::connect()?;
    stream_deck::wait();
    Ok(())
}
```

## The same names

`streamDeck.x.onKeyDown(…)` is `stream_deck::x::on_key_down(…)`; `ev.action.setTitle("a")` is
`ev.action.set_title(Some("a"))`. Elgato's documentation applies as it is.

| TypeScript | Rust |
|---|---|
| `streamDeck.actions`, `.settings`, `.system`, `.ui`, `.profiles`, `.devices` | modules of `stream_deck` |
| `streamDeck.logger`, `.i18n`, `.info` | `stream_deck::logger()`, `i18n()`, `info()` |
| `streamDeck.connect()` | `stream_deck::connect()`, then `stream_deck::wait()` at the end of `main` |
| `@action` class extending `SingletonAction` | a type implementing `SingletonAction` |
| `await action.getSettings()` | `action.get_settings()?` (blocks) |
| optional arguments (`setTitle(t, { state })`) | a second method: `set_title_with`, `set_image_with` |

What the language changes: handlers for one key or dial run in order on their own thread, so a slow
one delays only that key; settings are a JSON object (`serde_json::from_value` for your own type).

As with Elgato's SDK you write `manifest.json` and the property inspector yourself. The default
settings behaviour needs `"Software": { "MinimumVersion": "7.1" }`.

## Beyond Elgato's SDK

Only these:

- `device_plugin`: hardware brought by a plugin (NerveDeck only; it fails cleanly elsewhere).
- Utilities: `data_dir`, `data_file`, `write_private`, `fit`, `notify`, and by feature `secrets`
  (OS credential store), `oauth`, `render` (bitmaps), `os-*` and `placeholders` (OS context).

Nothing else is added: if Elgato's SDK lacks it, so does this one.

## License

GNU AGPL 3.0 or later, see [LICENSE](LICENSE) and [NOTICE.md](NOTICE.md): a plugin built with this SDK is
covered by the AGPL too. Contributions go under the [CLA](https://github.com/NerveDeck/.github/blob/master/CLA.md).
Stream Deck is a trademark of Elgato (Corsair); this SDK is not affiliated with Elgato.
