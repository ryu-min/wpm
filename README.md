# wpm

## Install

Requires [Rust and Cargo](https://www.rust-lang.org/tools/install). Install both
`wpm` and `wpm-es` from the source repository with one command:

```sh
cargo install --git https://github.com/ryu-min/wmp --locked
```

Make sure Cargo's binary directory (usually `~/.cargo/bin` on macOS and Linux)
is in your `PATH`.

Start the typing and translation app:

```sh
wpm
```

Start the Spanish course:

```sh
wpm-es
```

From a local checkout, install both apps with `cargo install --path . --locked`
in the project directory.

## Apps

**wpm** — terminal typing and Russian-to-English or Russian-to-Spanish translation
practice. Choose a word set and time limit, then see your speed in words per
minute (WPM) and accuracy. Settings are saved locally.

**wpm-es** — an offline Spanish course for Russian speakers, organized into
modules and sections. Train vocabulary, take exams, review your answers and
practice mistakes. The course saves its selection separately. Set
`WPM_ES_DATA_DIR` to override its data directory.

See the [dataset guide](docs/datasets.md) for exercise data, sources and validation.

## License

MIT. See [LICENSE](LICENSE).
