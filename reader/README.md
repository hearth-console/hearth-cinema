<div align="center">

# Hearth Reader

**Your comics, manga, webtoons and novels, on a television or in your hands.**

Pick up a controller or touch the screen, choose something, read.

[What it does](#what-it-does) · [Project status](#project-status) · [Use it](#use-it) · [Build](#build)

<img src="docs/images/pages.jpg" width="860" alt="Two pages of the comic Little Nemo in Slumberland side by side, over the whole screen">

</div>

Hearth Reader opens what you already have: the comics and novels on a USB drive, and the library of a [Komga](https://komga.org), [Kavita](https://www.kavitareader.com) or [Jellyfin](https://jellyfin.org) server, or of any other with an [OPDS](https://opds.io) catalogue.

It is made for [Hearth](https://github.com/hearth-console/hearth), a console system for the PC, and also runs on its own on Linux, on Android and on a jailbroken Kindle.

> [!IMPORTANT]
> Hearth Reader is young, and has not been tried on a real television, tablet or Kindle yet. Its versions are among the [releases](https://github.com/hearth-console/hearth-cinema/releases?q=%22Hearth+Reader%22), for Linux on a PC (`x86_64`) or on 64-bit ARM (`aarch64`), for Android phones, tablets and televisions, and for a [Kindle](../packaging/kindle/README.md) with a touch screen and a jailbreak.

## What it does

- **Plug in a drive and read.** Series and volumes are recognised from their file names, with no server or network.
- **All your servers together.** Link several, and their libraries, their search and what you are reading are in one place. Every library of a Komga or Kavita server is there, and those of books of a Jellyfin server, and your page follows you between your devices. An OPDS catalogue cannot be told your page, which stays on this one.
- **On a train too.** Download a series or a book of a server, read it without a connection, and the server learns your page when it is back.
- **Each kind as it is meant to be read.** One page or two side by side, from left to right or from right to left, or one long strip. It is chosen for you where the book tells, and remembered for each series.
- **Close enough to read.** Enlarge a page with the triggers, and the next button goes from one part of it to the next.
- **A controller or a finger.** Either is enough for everything, and no gesture on a page closes the book.
- **English and French.**

<img src="docs/images/series.jpg" alt="The page of a series: its cover, a button to continue the first volume, and the covers of the volumes">

## Project status

| Stage | What |
|---|---|
| **Works today** | CBZ, CBR, PDF and EPUB files, on drives and from Komga, Kavita, Jellyfin and OPDS catalogues; search, reading a server's books without a connection |
| **Next** | Installing it from Hearth |

It is tested on computers without a graphics card.

## Use it

| Button | Everywhere | In a book |
|---|---|---|
| Directions | Move | Turn the pages, or move in an enlarged one |
| A | Open | Go on |
| L1, R1 | Move by three lines | Go back, go on |
| L2, R2 | | Make smaller or larger |
| Y | | Show the controls |
| Menu | Show what can be done with a book | Show the controls |
| B | Go back | Leave the book |

With a finger, touch the sides of a page or swipe to turn it, pinch to enlarge it, and touch its middle for the controls. Hold a book for what can be done with it. On a keyboard, use the arrows, Enter and Escape.

A series on a drive is a directory with its name, or files that share it:

```
Series/Series T01.cbz
Series/Series Chapter 12.5.cbz
Series v03 - Title.cbz
```

## Build

It needs Rust, Qt 6.8 with its Linguist tools, libclang, and the development files of OpenGL and libudev.

```sh
cargo build -p hearth-reader-pdf        # the program that draws PDF files
cargo run -p hearth-reader              # open the application
cargo run -p hearth-reader -- comics    # read this directory in the place of the drives
```

To build a package, follow the instructions for [Linux](../packaging/linux/README.md), [Android](../packaging/android/README.md) or a [Kindle](../packaging/kindle/README.md). Before changing the code, read the [working rules](AGENTS.md).

## Licence

Hearth Reader is free software under the [GPL-3.0-or-later](../LICENSE). Third-party parts keep their own licences, recorded in [REUSE.toml](../REUSE.toml). The pictures show Little Nemo in Slumberland by Winsor McCay, [credited here](docs/images/README.md).

Hearth Reader comes without comics, and is not affiliated with Komga, Kavita or Jellyfin.
