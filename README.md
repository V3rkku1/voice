# Voice Changer

Live voice changer for Windows, for Discord and games. Written in Rust.

![Voices](screenshots/3-voices.png)

## Download

1. Get `VoiceChangerSetup.exe` from [Releases](https://github.com/V3rkku1/voice/releases/latest). If Windows warns, press **More info**, then **Run anyway**: it is not code-signed.
2. Tick **Install VB-Audio Virtual Cable** in the installer.
3. In the app, pick your mic, press **Send my voice to Discord / games**, then **Done**.
4. Leave the input device on **Default** in Discord and games.

Start the voice before the game. Turn off Krisp in Discord, because it can damage changed voices.

## What it does

- **About 120 voices**: realistic, anime, gaming, creatures, sci-fi and more
- **AI voices**: 13 starter voices in one click, or add your own RVC models
- **Noise cancel**: removes fans, keyboard and background talk
- **Fine tune**: change every effect, mix two voices, save and share your own
- **My mic**: auto-tune, EQ and compressor for your real voice
- **Test & record**: hear yourself before others do

Only use AI voices you have the right to use.

| Hotkey | |
|---|---|
| `Ctrl+Alt+V` | Effect on / off |
| `Ctrl+Alt+←` / `→` | Previous / next voice |
| `Ctrl+Alt+1` to `9` | Your saved voices |

## Build

Needs [Rust](https://rustup.rs).

```sh
cargo build --release
cargo test
```

Every feature, voice model licences and how to release: [GUIDE.md](GUIDE.md)
