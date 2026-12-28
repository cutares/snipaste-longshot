<div align="center">

# Snipaste LongShot

### Scrolling screenshots that feel like part of Snipaste.

**A tiny, native Rust companion for Windows. One hotkey. No extra background application.**

[![MIT](https://img.shields.io/badge/license-MIT-30a46c?style=flat-square)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-native-DEA584?style=flat-square&logo=rust)](Cargo.toml)
[![Windows x64](https://img.shields.io/badge/platform-Windows%20x64-0078D4?style=flat-square)](https://github.com/cutares/snipaste-longshot/releases/latest)

[**Download for Windows**](https://github.com/cutares/snipaste-longshot/releases/latest) · [简体中文](README.md)

</div>

![Live stitching preview and native Windows UI](assets/longshot-live.png)

Snipaste is great at taking screenshots and pinning them to your desktop. LongShot complements that workflow with scrolling capture: select a region, scroll, preview the stitched image, then copy it or pin it using Snipaste's official command-line interface.

## Built to be small

| Executable | Capture target | Idle overhead |
| --- | --- | --- |
| **610,816 bytes (~597 KiB)** | **25 ms (~40 FPS target)** | **No additional resident process** |

- Native Rust and Win32; no Electron, WebView, browser engine, Python, Node, installer, or separate runtime.
- On-demand portable executable; no background service, extra global-hotkey listener or autostart.
- Independent capture and stitching threads with a bounded frame queue, incremental preview, and double-buffered selection rendering.
- Manual or controlled automatic scrolling, immediate preview, full image overview, image clipboard export, and Snipaste pinning.
- Local processing, no screenshot upload or saved screenshot history.

The executable size is measured for the distributed Windows x64 GNU v0.2.2 build. Frame rate is a target, not a guaranteed measured rate; active memory and CPU depend on viewport, image length, content and hardware. Independent resource-usage benchmarks have not been published.

## Quick start

Download the Windows x64 ZIP from [Releases](https://github.com/cutares/snipaste-longshot/releases/latest), extract it, and run the EXE. For seamless integration, use Snipaste **Pro** to create a custom global hotkey:

1. Open Snipaste Preferences → Control → Global hotkeys → Add new command.
2. Name it `Long screenshot`, and enter:
   ```text
   external "D:\Software\SnipasteLongShot\SnipasteLongShot.exe"
   ```
   Replace the path with your actual installation location.
3. Assign an unused hotkey such as Ctrl+Shift+F1. Existing F1 and F3 shortcuts remain unchanged.

<p align="center"><img src="assets/command-editor.png" alt="Custom command editor" width="650"></p>
<p align="center"><img src="assets/hotkey.png" alt="Successful hotkey registration" width="430"></p>

Use the hotkey, drag to select the visible scrollable content (exclude scrollbars and fixed headers where possible), and scroll within the selection. The dark panel shows the stitched preview and dimensions. Click Copy Image or Pin to Desktop to finish. Escape cancels without overwriting the clipboard.

Pinning calls the documented `paste --clipboard` command. If Snipaste cannot be located or launched, press its paste hotkey (usually F3) after copying. Optionally specify the actual desktop Snipaste EXE with `--snipaste "C:\Path\To\Snipaste.exe"`.

LongShot is **an independent third-party companion**, not an official Snipaste plugin, patch or replacement. Custom command hotkeys are a Snipaste Pro feature; standalone capture and clipboard export work without them. The current application UI is Chinese. The release executable is unsigned; download only from the repository releases, verify SHA-256, or build locally.

## Limitations

Excessive scrolling speed can skip all overlapping content. If matching fails, scroll back to the preceding stitched area and continue; missing pixels cannot be reconstructed. Protected or exclusive full-screen content, video, animation and textureless regions may not capture reliably. Max image: 40 million pixels, 30,000 rows; viewport max 16 million pixels. Mixed-DPI / multi-monitor setups need broader real-world testing.

Remove the custom hotkey and delete the portable folder to uninstall.

## Build

```powershell
git clone https://github.com/cutares/snipaste-longshot.git
cd snipaste-longshot
cargo test --locked
cargo test --locked --manifest-path vendor/longstitch/Cargo.toml
cargo build --release --locked
```

Use an installed Windows Rust toolchain (MSVC with the required C++ build tools and Windows SDK, or GNU). Release builds enable LTO and strip; the published binary was cross-compiled for x86_64-pc-windows-gnu. Different toolchains may produce different binaries. Use [the local fixture](验收用例.html) to inspect scrolling continuity, backtracking, cancellation and pinning manually.

## License and credits

[MIT](LICENSE). The stitching engine vendors [Jietuba longstitch](https://github.com/1003129155/jietuba) by JYAARU at a pinned commit with its MIT license, with an additional sampled preview API. See [licenses](licenses/) and [upstream details](vendor/longstitch/UPSTREAM.md). Thanks to Snipaste for its [public CLI](https://github.com/Snipaste/feedback/wiki/Command-Line-Options). No official affiliation; all trademarks belong to their respective owners.

Feedback and contributions are welcome via [Issues](https://github.com/cutares/snipaste-longshot/issues). If you enjoy having one fewer resident application, consider starring the repository.
