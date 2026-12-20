# Voice Changer

Live voice changer for Windows, written in Rust.

## Install

1. Download `VoiceChangerSetup.exe` from [Releases](../../releases/latest) and run it. No admin rights needed. If Windows SmartScreen warns, click **More info → Run anyway** (not code-signed).
2. Tick **Install VB-Audio Virtual Cable** if you want your voice in Discord/games (or do it later in the app with one click).
3. The app opens on **Setup**: pick your mic, press **Send my voice to Discord / games**, then **Done**.
4. In Discord / your game: Settings → Voice → Input device → **CABLE Output**.

## Features

- ~60 voices in 6 groups: **Realistic** (woman, man, girl, boy, teens, old, baritone…), **Characters** (cartoon-style sponge, duck, mouse, dark lord, trailer guy, narrator, superhero, pirate, ghost, fairy…), **Creatures** (demon, dragon, orc, goblin, troll, werewolf, vampire, alien, insect…), **Fun**, **Places** (bathroom, hall, church, stadium, cave, space station…), **Bad mic** (cheap, potato, phone, walkie-talkie, laggy, radio, megaphone…). Character voices are style-alikes, not copies of real actors.
- Realistic gender change: pitch and voice size (formants) move separately.
- Search, **Fine tune** sliders, and **My voices** to save your own.
- One-click virtual cable install, "hear yourself" monitor, mic boost, noise gate, output volume.
- Global hotkeys (work in games): **Ctrl+Alt+V** effect on/off, **Ctrl+Alt+← / →** previous/next voice.
- Remembers settings, can open with Windows, auto-updates from GitHub Releases.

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
