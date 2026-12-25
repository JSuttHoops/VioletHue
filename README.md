# <img src="assets/violethue.svg" width="46" height="46" align="center" alt="Violet dots form five petals around a graphite globe"> VioletHue

> [!NOTE]
> **Developer’s note** — I’ve tested VioletHue in the VioletOS emulator on Windows. I’m still waiting for my Violet Phone, so I haven’t tested it on a handset yet. I’ll update this README as I run those tests.

VioletHue is a denser, more opinionated take on [Violet Ladybird](https://github.com/Immortal-Protocols/VioletOS/tree/f463ad0a553aa2a6525db57d155348500a086d3d/apps/open/ladybird), the browser that ships with VioletOS. It builds on Ladybird’s Rust HTML parser with broader mobile CSS support, overlapping tabs and a customizable Reader.

<p align="center">
  <a href="assets/nasa.png"><img src="assets/nasa.png" width="32%" alt="NASA's Astronomy Picture of the Day open in VioletHue"></a>
  <a href="assets/tabs.gif"><picture><source media="(prefers-reduced-motion: reduce)" srcset="assets/tabs.png"><img src="assets/tabs.gif" width="32%" alt="Swiping through Rust, NASA and Wikipedia, zooming a tab to full screen, then opening Reader"></picture></a>
  <a href="assets/reader.png"><img src="assets/reader.png" width="32%" alt="Reading Wikipedia's Nebula article with the Ink theme and Source Serif controls"></a>
</p>

<p align="center"><em>VioletOS emulator captures in a Moto G Play 2024 mockup.</em> <a href="CREDITS.md#screenshots">Page credits</a></p>

The bottom search bar and overlapping tab cards were inspired by [Arc Search](https://resources.arc.net/hc/en-us/articles/25482329571479-Arc-for-iOS-Android-Arc-Search), which The Browser Company retired in December 2026.

## Install from Violet Store

1. Open **Store** on your Violet Phone and search for **VioletHue**.
2. Choose **VioletHue by JSuttHoops** and tap **Get**. The download is about 225 MiB.
3. Tap **Open**, then **Explore VioletHue** for an offline tour.

If VioletHue doesn’t appear, tap **Add an app**, enter `github.com/JSuttHoops/VioletHue` and tap **Add app**. For updates, open the listing and tap **Update**.

Store installs **VioletHue Full**. You can switch individual tabs to lightweight mode. The official Moto G Play 2024 update (v21) includes Store and the loader Full needs. [Compatibility checks](JAVASCRIPT.md#store-compatibility) · [Releases and checksums](https://github.com/JSuttHoops/VioletHue/releases/latest)

## JavaScript and site compatibility

JavaScript runs on device. [Ladybird](https://github.com/nskpaun/violet-ladybird) starts in the background as soon as VioletHue draws its first screen. Once it’s ready, pages with scripts open automatically in the same tab. **JS** beside the address shows when LibJS is active.

You can browse while Ladybird starts. Pages opened during startup stay lightweight so you keep your place. Reload a page after startup to enable its scripts. The first JavaScript page can take minutes in the Windows emulator. VioletOS may ask for network access during startup.

**VioletHue Full supports signed-out YouTube playback.** Videos may occasionally skip frames. We’re still working on smoother playback. In our [Windows emulator test](JAVASCRIPT.md#site-checks) with the handset memory profile, a 19-second clip played through twice. We also opened comments and expanded replies. Sign-in and longer videos are untested.

Direct MP4 links can use the native player in either mode.

**Help make more sites work and load faster.** [Report a site](https://github.com/JSuttHoops/VioletHue/issues/new) with a public URL, what you tried and how long it took. [Contribute a fix](CONTRIBUTING.md) with before-and-after results.

Reader, offline saving and ad blocking work in both modes. On a script page, open **•••** to check for a readable article. To turn scripts off for this tab, choose **Use lightweight mode**. Choose **Return to automatic mode** to turn detection back on. Both options reload the tab. [How pages load and what we tested](JAVASCRIPT.md)

## Features

- **Mobile layouts.** VioletHue handles common responsive CSS rules, including media queries, flexbox and grid. It also resizes images to fit the screen and displays WebP images and simple SVGs. [CSS support and limits](MOBILE-CSS.md)
- **Search.** Type part of a title or address to find an open tab or pinned page. Search defaults to DuckDuckGo Lite. You can switch to Brave Search or enter a SearXNG address in Settings.
- **Reader.** Open an article and choose **••• → Reader** to change the font, spacing and colors while keeping links and photos.
- **Offline reading.** Tap the star in **•••** and switch on **Download article** to keep the Reader text and links. Choose the book icon on Home or open **Settings → Saved pins** to read it offline. Photos and media stay online.
- **Ad blocking** is on by default. If a site asks you to disable it, open **••• → Settings → Ad blocking**, turn off **Block on this site**, then reload. VioletHue remembers that hostname after you close the app. [Controls and limits](GUIDE.md#ad-blocking)
- **Media playback.** The [native player](GUIDE.md#video) plays H.264 video with AAC audio in MP4 and M4V files. Drag the timeline to seek or skip ten seconds in either direction. The player closes when you leave VioletHue.
- **Appearance.** On startup, dots gather into a violet around a globe. **Settings → Reduce motion** skips the animation. **Use flower on Home** adds a monochrome version to the launcher.

## Passwords on the experimental branch

This integration lives on `credential-manager-dev` and requires the [VioletOS password provider fork](https://github.com/JSuttHoops/VioletOS/blob/feature/credential-provider/docs/password-providers.md). Choose a manager during its setup or in **Settings → Privacy → Password manager**. Open VioletHue once, then enable **violethue** under **Trusted browsers** in system Privacy settings.

Tap a username or password field, then the key above the keyboard. The manager shows matching logins and asks which one to fill. VioletHue never submits a filled form automatically. After a supported submission you can review a save or update. You can also tap **Save** above the keyboard. A recent account label can appear for the same origin during the current session.

Try `violethue://passwords` with fictional data. It runs offline and uses the browser’s native app identity. Website support covers native, same-origin HTTPS POST forms with a username and a single password field. **VioletHue Full still runs JavaScript.** The password controls currently connect only to the native renderer. Pages displayed by LibWeb can run scripts without showing a password suggestion or save prompt. Frames and multi-step sign-in are also outside this integration. The SDK snapshot in [src/credentials.rs](src/credentials.rs) comes from the fork.

## Tabs

Keep up to 12 tabs open. **Only the selected tab has a live page.** Switching tabs releases the previous page immediately. Tap its card to reload it at the saved position. Looking through the cards makes no requests.

Going Home stops playback, clears previews and releases the page. Returning reloads the selected tab. Online pages may need a connection. VioletHue asks before discarding a detected form edit when you switch tabs or choose Home in the browser. A system interruption keeps an edited page so you can finish typing. [See the emulator memory readings](MEMORY.md#one-live-page).

```mermaid
flowchart LR
    A[Active page] -->|Switch tabs or go Home| B[Saved tab]
    B -->|Select or return| A
    classDef current fill:#6b40dc,color:#ffffff,stroke:#5931c8
    classDef other fill:#faf9fc,color:#1b1922,stroke:#635f70
    class A current
    class B other
```

## Contributing and licensing

We welcome contributions made with coding agents. See [how to contribute](CONTRIBUTING.md) and [instructions for Violet Agent](AGENTS.md).

We test on the [Windows emulator](JAVASCRIPT.md#run-in-a-separate-windows-emulator-profile). The emulator bundled with [Violet Agent for macOS](https://github.com/Immortal-Protocols/VioletOS/blob/main/companion/mac/README.md) 1.4.12 lacks the loader Full needs. If you get Full running on a Mac, please open a pull request with your setup and test results.

[Guide](GUIDE.md) · [CSS support](MOBILE-CSS.md) · [Memory](MEMORY.md) · [Speed](PERFORMANCE.md) · [Credits](CREDITS.md)

We also encourage VioletHue contributors to [contribute to Violet Ladybird](https://github.com/Immortal-Protocols/VioletOS/tree/main/apps/open/ladybird). If you fix a layout bug or improve page loading, consider sharing the fix and a small test [upstream](https://github.com/Immortal-Protocols/VioletOS/blob/main/CONTRIBUTING.md) so people using the built-in browser benefit too.

VioletHue’s original code uses the [MIT License](LICENSE). If you build on it, we’d appreciate a link back. [Third-party code, fonts, filters and images](CREDITS.md) retain their own terms.

The native player uses FFmpeg 8.1.4. Ladybird uses separate FFmpeg 9.0.2 libraries. Both use LGPL 2.1 or later. [Sources and relinking](RELINK.md)
