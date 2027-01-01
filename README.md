<div align="center">

<img src="docs/icon.png" width="96" alt="">

# Lyrical

**A live lyrics wallpaper for Windows 11, written in Rust.**

<img src="docs/window.png" width="840" alt="The Lyrical window: a large live preview, the gallery of scenes and the player buttons.">

</div>

Play a song and its lyrics light up on your desktop, behind your icons, in the colours of the album cover.

|  |  |
| --- | --- |
| ![Stargazer](docs/stargazer.jpg) | ![Skyline](docs/skyline.jpg) |
| ![Penpal](docs/penpal.jpg) | ![Marquee](docs/marquee.jpg) |
| ![Magnets](docs/magnets.jpg) | ![Source](docs/source.jpg) |

## Get it

Download `Lyrical.zip` from the [Releases](../../releases) page, unpack it anywhere and run `Lyrical.exe`. There is
no installer. The app is not signed, so Windows may ask before it opens the first time.

Closing the window leaves Lyrical in the tray: left-click the icon to open the window again, right-click it for
the player, the themes, and to hide the wallpaper or quit. To remove the app, turn off "Start with Windows", quit it and delete the folder.

## What it does

- Nineteen scenes: Aurora, Orbit, Skyline, Tide, Departures, My photo, Magnets, Marquee, Blueprint, Pulse,
  Typewriter, Dial, Fireflies, Lanterns, Patchwork, Stargazer, Source, Bard and Penpal.
- Works with players that show up in Windows' media controls, such as Spotify.
- Can rest while a game or a video fills the screen, and can start with Windows.
- Has buttons to move the lyrics earlier or later.

## Good to know

- Synced lyrics come from [lrclib.net](https://lrclib.net). The app sends it the song's title, artist and length,
  and nothing else about you. Some songs have no synced lyrics; those show their title.
- The database times whole lines, so whole lines light up together. "Word by word" in the settings lights each word
  at an estimated moment instead.
- Settings are kept in `lyrical.txt` beside the exe.
- It has been tried on Windows 11 with one monitor.

## Build

Needs [Rust](https://rustup.rs) with the `x86_64-pc-windows-gnu` toolchain and MinGW-w64 (for example
[WinLibs](https://winlibs.com)) on the PATH.

    rustup toolchain install stable-x86_64-pc-windows-gnu
    cargo +stable-x86_64-pc-windows-gnu test
    cargo +stable-x86_64-pc-windows-gnu build --release

`lyrical --shots <folder>` saves a picture of every scene; `lyrical --check` reports what is playing.

To publish a version, set it in `Cargo.toml` and push a tag such as `v0.1.0`. GitHub builds the app and adds it to
the Releases page.

## Licence

Copyright (c) 2026-2027 Bro6912. All rights reserved; see [LICENSE](LICENSE). The libraries inside the app are listed in
[THIRD-PARTY.txt](THIRD-PARTY.txt).

Lyrics belong to their owners and are not part of this project. Lyrical is not affiliated with Spotify or lrclib.
