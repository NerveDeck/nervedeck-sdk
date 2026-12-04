# nervedeck-sdk: working notes

- **Rule:** this is Elgato's `@elgato/streamdeck` in Rust. Before adding anything, find it there
  (3.0.7 is the reference). Only utilities and `device_plugin` go beyond it.
- `src/stream_deck/` mirrors the TypeScript modules; `src/events.rs` the event types;
  `nervedeck-contract/` the wire types shared with the host.
- `tests/stream_deck.rs` plays the app over a real WebSocket. The connection is one per process, so a
  test that connects needs its own file.
- `nervedeck-os/` is shared with the host; type-check it for every OS (`cargo check --target
  x86_64-pc-windows-msvc`, `--target aarch64-apple-darwin`).
- Plugins and packaging live in `../nervedeck-plugins`.
- Before finishing: `cargo test --features os-window,os-apps,secrets,oauth,placeholders,os-clipboard,render`.
