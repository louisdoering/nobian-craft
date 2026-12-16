# Nobian Craft

A calm note app written in Rust: plain Markdown files, links between pages, a graph view, and a built-in "Second Brain" that your AI agents can read and write.

Nobian Craft is an independent project. It is not affiliated with or endorsed by Notion or Obsidian.

![Nobian Craft home screen](docs/screenshot.png)

## Features

- Block editor; every page is a normal Markdown file on your disk
- Links, backlinks and a configurable graph view
- Tables, boards and a canvas
- Second Brain: a place for what your AI agents should remember, kept together with your notes or apart from them
- MCP server for AI agents (`nobian-craft mcp --vault <folder>`), with one-click setup for the Claude app, Claude Code, Codex and Hermes
- Chat with a local model through [Ollama](https://ollama.com) (optional)
- English, German, French and Chinese

## Download

Get the installer for Macs with Apple Silicon (macOS 11 or later) from the [latest release](https://github.com/louisdoering/nobian-craft/releases/latest). Open the `.dmg` file and drag **Nobian Craft** onto the **Applications** folder.

The app is not notarized by Apple, so macOS blocks it the first time. Open it once, then go to System Settings > Privacy & Security and choose "Open Anyway".

## Build and run

Install [Rust](https://rustup.rs), then:

```sh
git clone https://github.com/louisdoering/nobian-craft
cd nobian-craft
cargo run --release
```

Run the tests with `cargo test`.

## Status

Early version, developed and tried on macOS only. Of the AI programs, only Claude Code has been tried with a real installation. The French and Chinese texts have not been proofread by native speakers. Code comments are written in German.

## Where your data is

Notes are stored in `Documents/Nobian Craft` in your home folder unless you pick another folder. Settings are stored in `~/Library/Application Support/Nobian Craft` on macOS.

## Contributing

Help is very welcome: bug reports, fixes, translations and design ideas. Please read [CONTRIBUTING.md](CONTRIBUTING.md) first. All issues, pull requests and documentation are in English.

## License

Free and open source under the [GNU General Public License v3.0](LICENSE). You may use, change and share it; if you pass on a changed version, it has to stay open source under the same license.
