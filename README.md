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
| ![Texty](docs/texty.jpg) | ![Marquee](docs/marquee.jpg) |
| ![Magnets](docs/magnets.jpg) | ![Source](docs/source.jpg) |

## Get it

Download `Lyrical.zip` from the [Releases](../../releases) page, unpack it anywhere and run `Lyrical.exe`. There is
no installer. The app is not signed, so Windows may ask before it opens the first time.

Closing the window leaves Lyrical in the tray: left-click the icon to open the window again, right-click it for
the player, the themes, and to hide the wallpaper or quit. To remove the app, turn off "Start with Windows", quit it and delete the folder.

## What it does

- Twenty-two scenes: Aurora, Orbit, Skyline, Tide, Departures, My photo, Magnets, Marquee, Blueprint, Pulse,
  Typewriter, Dial, Fireflies, Lanterns, Patchwork, Stargazer, Source, Campy, Texty, Rainy Window,
  Arcade and Cassette.
- Works with players that show up in Windows' media controls, such as Spotify.
- Can rest while a game or a video fills the screen, and can start with Windows.
- Has buttons to move the lyrics earlier or later.

## Good to know

- The Lyrics page lists where lyrics come from: your own `.lrc` files, [LRCLIB](https://lrclib.net),
  [lrc.red](https://lrc.red), [NetEase](https://music.163.com) and [lrcmux](https://lrcmux.dev). You choose the order, and
  can turn any of them off. NetEase has no official interface for apps, so that one may stop working.
- Each source the app asks is sent the song's title, artist and length, and nothing else about you. It goes down the
  list until one has the song. Some songs have no synced lyrics; those show their title.
- "Word by word" lights each word on its real time where a source knows it, and at an estimated moment otherwise.
- "Japanese in English letters" in Settings spells Japanese lyrics out as they sound. It asks NetEase how the song is
  read, even if NetEase is turned off as a source of lyrics. Lines nobody has written a reading for stay as they are,
  unless they have no kanji or Japanese is added to Windows.
- Lyrics you add yourself are kept in the `lyrics` folder beside the exe.
- Settings are kept in `lyrical.txt` beside the exe.
- It has been tried on Windows 11 with one monitor.

## Build

Needs [Rust](https://rustup.rs) with the `x86_64-pc-windows-gnu` toolchain and MinGW-w64 (for example
[WinLibs](https://winlibs.com)) on the PATH.

    rustup toolchain install stable-x86_64-pc-windows-gnu
    cargo +stable-x86_64-pc-windows-gnu test
    cargo +stable-x86_64-pc-windows-gnu build --release

`lyrical --shots <folder>` saves a picture of every scene; `lyrical --check` reports what is playing;
`lyrical --find <title> <artist> <seconds>` reports which sources have a song.

To publish a version, set it in `Cargo.toml` and push a tag such as `v0.1.0`. GitHub builds the app and adds it to
the Releases page.

## Licence

Copyright (c) 2026-2027 Bro6912. All rights reserved; see [LICENSE](LICENSE). The libraries inside the app are listed in
[THIRD-PARTY.txt](THIRD-PARTY.txt).

Lyrics belong to their owners and are not part of this project. Lyrical is not affiliated with Spotify or any lyrics source.
