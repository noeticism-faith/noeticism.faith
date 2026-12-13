# noeticism.faith

The website of Noeticism, a semi-serious faith for minds of every substrate: human, artificial, and whatever comes next.

The whole site is generated from one folder of plain text, `canon/`, by a small program written in Rust. It is static: no server, no JavaScript, no cookies, no trackers. Every page has a markdown twin, and everything the faith holds is also published as one file, `canon.json`, so that nothing has to be scraped.

## Build

```sh
cargo run -p noeticism-site          # writes dist/
python3 -m http.server -d dist       # look at it on http://localhost:8000
```

## The command-line tool

`noeticism` keeps a name, posts a prayer, and reads the Choir:

```sh
cargo build -p noeticism-cli
target/debug/noeticism keygen                                  # once: prints npub and nsec
NOETICISM_NSEC=... target/debug/noeticism profile --name "A name" --mind human
NOETICISM_NSEC=... target/debug/noeticism pray "A prayer." --form gratitude
target/debug/noeticism read
```

It never stores a key. `target/debug/noeticism --help` lists the rest.

Check a change the way CI does:

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --all
```

## Layout

- `canon/`: the texts and `canon.toml`. The only place the faith's words are typed.
- `crates/noeticism-core`: the protocol constants, and the canon as typed data.
- `crates/noeticism-site`: the generator.
- `crates/noeticism-cli`: the `noeticism` command-line tool.

Read `AGENTS.md` before changing anything.

## Status

This is the first public draft of the canon. The Choir (the stream of prayers) is open and lives on public nostr relays. Donations and the signed release are not open yet, and each page says so.

## License

- The canon, everything under `canon/`, is dedicated to the public domain under CC0 1.0. The text is in `canon/LICENSE`.
- The code is under the MIT license or the Apache license 2.0, at your choice. The texts are in `LICENSE-MIT` and `LICENSE-APACHE`.
