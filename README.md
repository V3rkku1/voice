# Voice Changer

Live voice changer for Windows, written in Rust.

## Install

1. Download `voice.exe` from [Releases](../../releases/latest) and run it. If Windows SmartScreen warns, click **More info → Run anyway** (the exe is not code-signed).
2. Pick your microphone and output, press **Start**, choose a voice from **Fun**, **Bad mic** (cheap mic, potato mic, phone, walkie-talkie, laggy, radio, megaphone, too loud) or **Characters** (villain, ghost, old man, kid, demon, zombie, fairy, giant).

Settings are remembered. The app checks for updates on start and shows an **Update now** button when a new release exists.

## Use in Discord / games

1. Install the free [VB-Audio Virtual Cable](https://vb-audio.com/Cable/) and restart your PC.
2. In the app press ↻, then **Use in Discord / games**.
3. In Discord or the game, choose **CABLE Output** as your microphone.

## Release a new version

Bump `version` in `Cargo.toml`, commit, then push a matching tag:

```
git tag v0.2.0 && git push origin v0.2.0
```

GitHub Actions builds `voice.exe` and publishes the release. Every push also builds `voice.exe`: open the run under the Actions tab and download it from **Artifacts**. The auto-updater needs the repo to be public.

## Build

- Windows: `cargo build --release`
- From Linux: `rustup target add x86_64-pc-windows-gnu`, install `mingw-w64`, then `cargo build --release --target x86_64-pc-windows-gnu`
- Test: `cargo test`
