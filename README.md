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

### First run

1. [Download the Windows EXE](https://github.com/BrainMcLore/trilogy-classic/releases/latest) and extract your [mods](docs/MODS.md) into a folder. Click **EN** at the top right or launch with `--en`.
2. Click **Source** and choose that folder or an existing modded installation. Check the file counts. Only exact catalog matches qualify.
3. Close the games. **Browse** to the trilogy folder or one game folder containing `Gameface`. Select the games, click **Install** and confirm.
4. Click **Verify** to compare installed files with the imported set. Turn **Classic Lighting** off in III and SA for these profiles.

### Keep a portable copy

**Build EXE** saves every recognized file to a new executable. The checkboxes control installation only. Keep this bundle private unless you have permission to redistribute its contents.

**Roll back** restores files changed by the installer. Keep `Gameface/.trilogy-classic-v1` intact. Edited INIs are archived separately. If another managed file changed, preserve your edits and restore the installed version before retrying. Saves and voice packs stay untouched.

<details>
<summary><b>Build from source · Windows x64</b></summary>

Install stable Rust (MSVC), Visual Studio C++ Build Tools and the Windows SDK.

```powershell
cargo test --locked
cargo build --release --locked
.\target\release\trilogy-classic.exe --en
```

For the optional full round-trip test, point `TC_SOURCE` at a complete local collection and run `cargo test --release --locked -- --include-ignored`. Installation tests use temporary directories.

</details>

---

Independent fan project. All game and mod credits belong to their respective creators.

