# Solus

A lightweight, private browser for Windows (beta), written in Rust on top of Microsoft Edge WebView2.

**Download:** see [Releases](https://github.com/AnonimousUser/Solus/releases).

## What it does

- Blocks ads, trackers, cookie banners and dangerous sites.
- Hides your PC's real components from websites, cleans tracking tags from links and uses encrypted DNS.
- Google and Microsoft account switching, bookmarks, downloads, pinboards and floating video.
- Deep customization: backgrounds, colors, line, icons, effects.
- Seven languages.

## Updates

Once a day Solus asks GitHub whether there is a newer version. By default it downloads it, checks its signature and installs it the next time you open Solus, telling you before and after. Turn it off in the ⋯ menu (*Update Solus automatically*): then it only tells you.

Releases are signed with `herramientas/firmar.ps1`; the private key is never in this repository.

## Build

You need [Rust](https://rustup.rs) on Windows 10 or 11 with the WebView2 runtime.

```
cargo build --release
```

The program is `target\release\solus.exe`. It needs the `interfaz` folder next to it or in a parent folder.

The code, comments and documentation are mostly in Spanish. See `LEEME.txt` and `GUIA_PERSONALIZACION.txt`.

## License

Solus is free software under the **GNU General Public License, version 3 or later** (see [LICENSE](LICENSE)). It comes with no warranty.

### Third-party code and lists

- Scriptlets from [uBlock Origin](https://github.com/gorhill/uBlock) 1.76.4, © Raymond Hill and contributors, GPL v3 (`recursos/scriptlets-ubo.json`, generated with `herramientas/scriptlets-ubo.mjs`).
- The blocking engine is Brave's [adblock-rust](https://github.com/brave/adblock-rust) (MPL 2.0). Other Rust dependencies are listed in `Cargo.toml`.
- Filter lists are not included: Solus downloads them from their authors (HaGeZi, uBlock Origin, EasyList, EasyPrivacy, URLhaus, Phishing Army), each under its own license.

---

**En español:** Solus es un navegador privado y ligero para Windows. Es software libre (GPL v3 o posterior).
