# Voice Changer

Live voice changer for Windows, written in Rust.

## Install

1. Download `VoiceChangerSetup.exe` from [Releases](../../releases/latest) and run it. No admin rights needed. If Windows SmartScreen warns, click **More info → Run anyway** (not code-signed).
2. Pick your microphone and output, press **Start**, choose a voice:
   - **Realistic**: woman, man, girl, boy, old woman, old man, deep host, soft woman. Pitch and voice size (formants) shift separately, so it doesn't sound like a chipmunk.
   - **Fun**: chipmunk, deep, robot, alien, monster, cave, underwater.
   - **Bad mic**: cheap mic, potato mic, phone, walkie-talkie, laggy, radio, megaphone, too loud.
   - **Characters**: cartoon-style voices (sponge, duck, dark lord, trailer guy, butler bot, gremlin, villain, ghost, demon, zombie, fairy, giant). These are style-alikes, not copies of real actors' voices.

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

GitHub Actions builds `VoiceChangerSetup.exe` + `voice.exe` and publishes the release. Every push also builds both: open the run under the Actions tab and download from **Artifacts**. The auto-updater needs the repo to be public.

## Build

- Windows: `cargo build --release`
- From Linux: `rustup target add x86_64-pc-windows-gnu`, install `mingw-w64`, then `cargo build --release --target x86_64-pc-windows-gnu`
- Test: `cargo test`
