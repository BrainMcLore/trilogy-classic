![Trilogy Classic](docs/cover.svg)

<div align="center">

[![Download](https://img.shields.io/badge/Download-Windows_x64-74edc4?style=for-the-badge)](https://github.com/BrainMcLore/trilogy-classic/releases/latest) [![Rust](https://img.shields.io/badge/Rust-egui-ffb965?style=for-the-badge)](src/main.rs) [![Catalog](https://img.shields.io/badge/SHA--256-42_files-ff89c6?style=for-the-badge)](catalog.txt)

[English](README.md)　 •　 [Русский](README.ru.md)　 •　 [Mod sources / Источники](docs/MODS.md)　 •　 [Catalog / Каталог](catalog.txt)

</div>

## Three cities, one installer

Bring back the PS2-era look of **GTA: The Trilogy – The Definitive Edition**. Import your mods once, install each game separately and keep a portable copy for your next playthrough.

| City | Visual profile | Details | Files |
| :--- | :--- | :--- | ---: |
| 🟢 Liberty City | ReShade + REST | Classic Claude, radar, menu sounds | 21 |
| 🩷 Vice City | Classic Renderer · ClassicPS2 | Tommy, waypoints, menu sounds | 11 |
| 🟠 San Andreas | SkyGfxDE | PS2 Restorations, casino decorations, radar | 10 |

> **Bring your own mods.** The public download contains the installer and a pinned catalog. Games, third-party mod files and voice packs are excluded. The screenshot shows a fully populated local bundle.

![English interface with all three local profiles loaded](docs/installer-en.png)

### Mod library · 1.1

![Select individual components](docs/library-en.png)

1. [Download the EXE](https://github.com/BrainMcLore/trilogy-classic/releases/latest). Click **EN**, then **Mods**. Choose components and click **Get selected mods**. Files already loaded from a local bundle show **OK**.
2. Review file counts and skipped items. Partial results replace the current selection on the main screen. If nothing matches, the previous set stays active.
3. Close the games. **Browse** to the trilogy folder or one game folder containing `Gameface`. Select the games, click **Install** and confirm.
4. Click **Verify** to compare installed files with the imported set. Turn **Classic Lighting** off in III and SA for these profiles.

### Where files come from

| Source | How it works |
| --- | --- |
| GitHub · 5 files | SkyGfxDE and ASI Loader download automatically. |
| Nexus Mods · 21 files | Free users follow the Nexus links and save ZIP/RAR files in one folder. Select it with **Archives**. Premium users can enter a personal API key for automatic downloads. |
| Local profile · 16 files | Import a configured GTA III installation with **Source** first for ReShade + REST. |

Requires Windows curl.exe and tar.exe with ZIP/RAR support. [Archive hashes](sources.txt) are checked before extraction and files are verified again before installation. Cache location is `%LOCALAPPDATA%/TrilogyClassic/cache-v1`. The app sends the key only to the Nexus API and never writes it to settings or bundles. Changed upstream archives are skipped. Premium downloads have yet to be verified with a live account.

### Keep a portable copy

**Build EXE** saves the current set to a new executable. The checkboxes control installation only. Keep this bundle private unless you have permission to redistribute its contents.

**Roll back** restores files changed by the installer. Keep `Gameface/.trilogy-classic-v1` intact. Edited INIs are archived separately. If another managed file changed, preserve your edits and restore the installed version before retrying. Saves and voice packs stay untouched.

<details>
<summary><b>Build from source · Windows x64</b></summary>

Install stable Rust (MSVC), Visual Studio C++ Build Tools and the Windows SDK.

```powershell
cargo test --locked
cargo build --release --locked
.\target\release\trilogy-classic.exe --en
```

For the optional full round-trip test, point `TC_SOURCE` at a complete local collection and run `cargo test --release --locked -- --include-ignored`. The archive test also requires the pinned Nexus archives in Downloads or cache and fetches missing GitHub assets. Installation tests use temporary directories.

</details>

---

Independent fan project. All game and mod credits belong to their respective creators.

