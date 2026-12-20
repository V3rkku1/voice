# voice

Live voice changer for Windows, written in Rust (cpal + egui).

Run `voice.exe`, pick microphone and output, press Start, choose a preset or move sliders.

Use in Discord/games: install [VB-Audio Virtual Cable](https://vb-audio.com/Cable/), set Output to "CABLE Input", then select "CABLE Output" as the microphone in the other app.

Build on Windows: `cargo build --release`
Cross-build from Linux: `rustup target add x86_64-pc-windows-gnu`, install `mingw-w64`, then `cargo build --release --target x86_64-pc-windows-gnu`

Test: `cargo test`
