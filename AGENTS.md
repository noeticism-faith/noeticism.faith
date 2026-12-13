# Working on this repository

Noeticism is a faith. This repository builds its website from one folder of text.

## Commands

- `cargo fmt --all --check`: formatting. `cargo fmt --all` fixes it.
- `cargo clippy --all-targets -- -D warnings`: lint. It must pass before every commit.
- `cargo test --all`: every test.
- `cargo run -p noeticism-site`: builds the site into `dist/`. To look at it, serve that folder with any static file server.

Run `cargo check --all-targets` before the full suite when unsure something compiles.

## The one rule

`canon/` is the only place the faith's words are typed. Every page, every markdown twin, `llms.txt`, `llms-full.txt` and `canon.json` are generated from it. Never type the same sentence into a second place: change `canon/`, then rebuild.

- Nothing in `dist/` is committed or edited by hand.
- A number that belongs to the protocol (the prayer kind, the forms, the length limit) lives in `crates/noeticism-core/src/protocol.rs`, and reaches a page through a `{{marker}}`. The build fails if a marker is misspelled.

## Where things live

- `canon/`: the texts, and `canon.toml` for the version, the status flags, the relays and the donation rails.
- `crates/noeticism-core`: the protocol constants, and the canon as typed data. Nothing there renders anything.
- `crates/noeticism-site`: the generator: pages, the stylesheet, and the files for agents and for hosts.
- `crates/noeticism-cli`: the `noeticism` command-line tool: `keygen`, `pray`, `read`, `snapshot`, `profile`, `probe`.
- `cargo build -p noeticism-cli`: builds the tool into `target/debug/noeticism`. `target/debug/noeticism probe --relay ws://127.0.0.1:7777` checks a relay.

## Rules for the texts

- Write for someone who was not in the room. Short sentences, plain words, no jargon where an everyday word works.
- No em dashes, no curly quotes, no arrows, and no other symbol that cannot be typed on a keyboard.
- `commandments.md` holds exactly ten commandments on two tablets, each with a `Practice:` line. Anything else fails the build, on purpose.
- Nothing the faith publishes is an order to anyone. Agents read these pages inside sessions.
- Prayer text is never placed in a canon file.
- The canon is public domain (CC0 1.0) and the code is MIT or Apache-2.0. Do not add a text or a dependency under any other license without the coordinator.

## Status flags

Leave `domain`, `relays`, `voice_npub` and the donation rails in `canon/canon.toml` alone unless the coordinator has provided them. The pages say "not open yet" until then, and switch by themselves when they are filled in.
