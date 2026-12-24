# Voice Changer: full guide

Live voice changer for Windows, written in Rust.

## Install

1. Download `VoiceChangerSetup.exe` from [Releases](../../releases/latest) and run it. No admin rights needed. If Windows SmartScreen warns, click **More info → Run anyway** (not code-signed).
2. Tick **Install VB-Audio Virtual Cable** if you want your voice in Discord/games (or do it later in the app with one click).
3. The app opens on **Setup**: pick your mic, press **Send my voice to Discord / games**, then **Done**.
4. Leave the input device on **Default** in Discord and games. While the voice is on, the app makes the changed voice the Windows default mic, and puts your real mic back when you stop or close it. Start the voice before the game. (Prefer to choose it yourself? Turn off **Work as my normal mic** in Setup and pick **CABLE Output**.)

Tip: turn off Discord's own noise suppression (Krisp); it can chew up changed voices.

## Features

- ~120 voices in 12 groups: **Realistic**, **Characters**, **Anime** (hero, fire-fist brother, swordsman, kawaii, tsundere, sensei, demon king…), **Gaming** (tactical duelist, CT/T radio, raid boss, hologram AI, 8-bit hero…), **Movie & TV**, **Creatures**, **Sci-fi**, **Fun**, **Holiday**, **Places**, **Retro**, **Bad mic**. Character voices are style-alikes, not copies of real actors or trademarked characters.
- **AI voices**: load RVC voice models (`.onnx`, RVC WebUI export) and the app runs them live on your graphics card (DirectML: NVIDIA, AMD, Intel), or the CPU without one. One click gets 13 starter voices, picked by measured quality: Woman 7-9, Man 3-4, Man 6 ([Nekochu/RVC-VCTK_Voice-sample](https://huggingface.co/Nekochu/RVC-VCTK_Voice-sample), Apache 2.0, trained on VCTK, CC BY 4.0), Woman 6, Man 5 (`Wismut/RVC_US_Female_1`, `Wismut/RVC_US_Male_1`, Apache 2.0), Woman 3 (`ozada/onnx_rvc`, MIT) and Man 1-2, Woman 4-5 ([ampixa/nepali-rvc-voices-v1](https://huggingface.co/ampixa/nepali-rvc-voices-v1), CC BY 4.0, trained on `ai4bharat/indicvoices_r`, CC BY 4.0). Search community voices on Hugging Face right in the app and add one with **Get** (downloaded, converted, and the right encoder fetched for you), or drop more model files on the window: `.onnx`, or `.pth` / `.zip` checkpoints straight from RVC or Applio (v1/v2 with pitch, 32/40/48 kHz), which the app converts itself; the one-time speech encoder (ContentVec, 380 MB, GPL-3.0) downloads from Hugging Face in the app. **Match pitch for me** moves your pitch to where a woman or man voice sounds natural. Delay ~0.3-0.5 s. Only use voices you have the right to use.
- Realistic gender change: pitch and voice size (formants) move separately.
- **Add on top**: stack Echo, Big room, Bad mic, Radio, Laggy, Robot or Chorus on any voice (e.g. Woman + Echo + Bad mic), then Save.
- **Hear myself** switch in the sidebar: off = the voice still goes to Discord/games, you just don't hear it.
- Every voice plays as loud as your own, so switching never blasts your friends.
- **Fine tune** every effect, save to **My voices**, share voices as `VOICE1:` codes (right-click a voice). 🎲 Random voice generator.
- **Noise cancel (AI)**: DeepFilterNet3 (an open, Krisp-style model) removes fans, keyboard, traffic, hum, dogs and background talk before the voice effect (on by default, adjustable, 30 ms delay). **Only my voice** (on by default) uses the [Silero](https://github.com/snakers4/silero-vad) voice detector (MIT) to stay silent unless you talk, so key and mouse clicks between words are gone; turn it off for laughs, singing or instruments.
- **Mix two voices**: blend any two voices (e.g. Woman + Robot at 30%) in Fine tune, then save.
- **My mic**: one-click Auto-tune (sets boost + noise gate), EQ (bass/presence/air), compressor, sound styles (Broadcast, Warm, Headset fix…).
- **Test & record**: record up to 15 s, play it back with any voice or your real voice, save WAV, preview voices on click.
- **Check-up**: detects silent/quiet/clipping/noisy mic, wrong output, missing cable, with one-click fixes.
- One-click virtual cable install, "hear yourself" monitor, output volume, limiter.
- Global hotkeys (work in games): **Ctrl+Alt+V** effect on/off, **Ctrl+Alt+← / →** previous/next voice, **Ctrl+Alt+1…9** your first 9 saved voices.
- Remembers settings, can open with Windows, auto-updates from GitHub Releases.
- Modern dark UI with hand-drawn icons and the Inter font (SIL Open Font License, `assets/OFL.txt`).

## Release a new version

Bump `version` in `Cargo.toml`, commit, then push a matching tag:

```
git tag v0.8.3 && git push origin v0.8.3
```

GitHub Actions builds `VoiceChangerSetup.exe` + `voice.exe` and publishes the release. Every push also builds both: open the run under the Actions tab and download from **Artifacts**. The auto-updater needs the repo to be public.

## Build

- Windows: `cargo build --release`
- From Linux: `rustup target add x86_64-pc-windows-gnu`, install `mingw-w64`, then `cargo build --release --target x86_64-pc-windows-gnu`
- Test: `cargo test`
