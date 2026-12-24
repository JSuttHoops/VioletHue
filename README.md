<img src="assets/violethue.svg" width="93" height="93" alt="A pixel violet with a golden globe at its center">

# VioletHue

VioletHue is a Rust browser built on [VioletOS Ladybird](https://github.com/Immortal-Protocols/VioletOS/tree/ede6453b139adcd96c446c29d8a8f24e11a552da/apps/open/ladybird). It doesn’t run JavaScript, so pages that rely on scripts may be incomplete.

Tap **Explore VioletHue** for an offline tour. Open an article and choose **••• → Reader** to change the font, spacing and colors while keeping links and photos. Search defaults to DuckDuckGo Lite. You can switch to Brave Search or enter a SearXNG address in Settings.

Choose **Settings → Use flower on Home** to add the monochrome flower to the launcher.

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

Place the repo at `apps/violethue` in a [prepared Windows workspace](GUIDE.md#build-from-the-windows-workspace). Run these commands from the folder containing `violet.cmd`.

```powershell
python apps/violethue/tools/prepare.py
.\violet.cmd emulator start
.\violet.cmd app dev violethue
.\violet.cmd app test violethue
```

[Guide](GUIDE.md) · [CSS support](MOBILE-CSS.md) · [Memory](MEMORY.md) · [Speed](PERFORMANCE.md) · [Credits](CREDITS.md)
