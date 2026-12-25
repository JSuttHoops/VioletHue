# <img src="assets/violethue.svg" width="46" height="46" align="center" alt="Violet dots form five petals around a graphite globe"> VioletHue

VioletHue is a mobile browser written in Rust for VioletOS. It builds on [VioletOS Ladybird](https://github.com/Immortal-Protocols/VioletOS/tree/ede6453b139adcd96c446c29d8a8f24e11a552da/apps/open/ladybird) with better CSS support for mobile pages and a customizable Reader.

<p align="center">
  <a href="assets/nasa.png"><img src="assets/nasa.png" width="32%" alt="NASA's Astronomy Picture of the Day open in VioletHue"></a>
  <a href="assets/tabs.gif"><picture><source media="(prefers-reduced-motion: reduce)" srcset="assets/tabs.png"><img src="assets/tabs.gif" width="32%" alt="Swiping through Rust, NASA and Wikipedia, zooming a tab to full screen, then opening Reader"></picture></a>
  <a href="assets/reader.png"><img src="assets/reader.png" width="32%" alt="Reading Wikipedia's Nebula article with the Ink theme and Source Serif controls"></a>
</p>

<p align="center"><em>VioletOS emulator captures in a Moto G Play 2024 mockup.</em> <a href="CREDITS.md#screenshots">Page credits</a></p>

The bottom search bar and overlapping tab cards were inspired by [Arc Search](https://resources.arc.net/hc/en-us/articles/25482329571479-Arc-for-iOS-Android-Arc-Search), which The Browser Company retired in December 2026.

VioletHue uses Ladybird’s Rust HTML parser. To save space and speed up page loads, VioletHue ships without a JavaScript engine. Sites that depend on scripts may show incomplete pages or controls that don’t respond.

Tap **Explore VioletHue** for an offline tour.

## Features

- **Mobile layouts.** VioletHue handles common responsive CSS rules, including media queries, flexbox and grid. It also resizes images to fit the screen and displays WebP images and simple SVGs. [CSS support and limits](MOBILE-CSS.md)
- **Search.** Type part of a title or address to find an open tab or pinned page. Search defaults to DuckDuckGo Lite. You can switch to Brave Search or enter a SearXNG address in Settings.
- **Reader.** Open an article and choose **••• → Reader** to change the font, spacing and colors while keeping links and photos.
- **Ad blocking** is on by default. Open **Settings → Ad blocking** to pause it or adjust ad requests, trackers, redirects, link cleanup and ad spaces. Reload the page after a change. [Filter behavior and limits](GUIDE.md#ad-blocking)
- **Media playback.** The [native player](GUIDE.md#video) plays H.264 video with AAC audio in MP4 and M4V files. Drag the timeline to seek or skip ten seconds in either direction. The player closes when you leave VioletHue.
- **Appearance.** On startup, dots gather into a violet around a globe. **Settings → Reduce motion** skips the animation. **Use flower on Home** adds a monochrome version to the launcher.

## Tabs

You can keep 12 tabs open. At most two keep a live page in memory. If VioletHue detects edits in a form, it asks before putting that tab to sleep.

```mermaid
flowchart LR
    A[Active] -->|Switch tabs| B[Background]
    B -->|Return| A
    B -->|30 seconds idle or sooner| C[Sleeping]
    C -->|Select to reload| A
    classDef current fill:#6b40dc,color:#ffffff,stroke:#5931c8
    classDef other fill:#faf9fc,color:#1b1922,stroke:#635f70
    class A current
    class B,C other
```

## Run in the emulator

Place the repo at `apps/violethue` in a [prepared Windows workspace](GUIDE.md#build-from-the-windows-workspace). Run these commands from the folder containing `violet.cmd` with Docker running in Linux container mode.

```powershell
python apps/violethue/tools/prepare.py --media
.\violet.cmd emulator start
.\violet.cmd app dev violethue
.\violet.cmd app test violethue
```

[Guide](GUIDE.md) · [CSS support](MOBILE-CSS.md) · [Memory](MEMORY.md) · [Speed](PERFORMANCE.md) · [Credits](CREDITS.md)

## Contributing and licensing

We welcome contributions made with coding agents. See [how to contribute](CONTRIBUTING.md) for tests and documentation.

VioletHue’s original code uses the [MIT License](LICENSE). If you build on it, we’d appreciate a link back. [Third-party code, fonts, filters and images](CREDITS.md) retain their own terms.

The ARM64 player statically links FFmpeg under LGPL 2.1 or later. [Rebuild the player with a modified FFmpeg](RELINK.md).
