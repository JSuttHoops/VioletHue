<img src="assets/violethue.svg" width="96" height="96" alt="Violet dots form five petals around a graphite globe">

# VioletHue

VioletHue is a Rust browser built on [VioletOS Ladybird](https://github.com/Immortal-Protocols/VioletOS/tree/ede6453b139adcd96c446c29d8a8f24e11a552da/apps/open/ladybird). It doesn’t run JavaScript, so pages that rely on scripts may be incomplete.

Tap **Explore VioletHue** for an offline tour. Open an article and choose **••• → Reader** to change the font, spacing and colors while keeping links and photos. Search defaults to DuckDuckGo Lite. You can switch to Brave Search or enter a SearXNG address in Settings.

On startup, dots gather into a violet around a globe. **Settings → Reduce motion** skips the animation. **Use flower on Home** adds a monochrome version to the launcher.

Tap **Play video** on a supported embedded video or open an MP4 link. The [native player](GUIDE.md#video) starts on demand and closes when you leave VioletHue.

Ad blocking is on by default. Open **Settings → Ad blocking** to pause it or adjust ad requests, trackers, redirects, link cleanup and ad spaces. Reload the page after a change. [Filter behavior and limits](GUIDE.md#ad-blocking).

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
