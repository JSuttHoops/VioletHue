# VioletHue

VioletHue is a small standalone VioletOS browser. It pairs the native page engine from [VioletOS Ladybird](https://github.com/Immortal-Protocols/VioletOS/tree/ede6453b139adcd96c446c29d8a8f24e11a552da/apps/open/ladybird) with Hue’s bottom address field, overlapping tab cards, violet accents and local search. The installed app has its own ID, `violethue`, and can sit alongside both Ladybird and full Hue.

[Open VioletHue](Open%20VioletHue.cmd) on this prepared Windows development machine. The launcher starts the official guest when necessary, opens the installed app and connects the viewer. Guest boot takes extra time. See [measured performance](PERFORMANCE.md) for the browser timings.

## Try it

1. Tap **Explore VioletHue** on the start screen. The four Field Notes pages are bundled, so you can explore them offline.
2. Follow **Where the tide turns**. Tap **••• → Reader**. Choose **Web page** in the same menu to return. The page and Reader have separate scroll positions.
3. Tap the overlapping squares, then **+**, and enter `violethue://night`. Swipe sideways in the deck to browse the cards. Tap the centered card to open it.
4. Type part of a tab title or a saved address. Suggestions use local tabs and pins. When you submit a search for the first time, choose DuckDuckGo Lite, Brave or Google. Opening an address directly skips that choice.
5. Use the star to pin a page. Hold a link to copy it or open it in a new tab. Tap the host in the menu for the complete address. **Find** searches the current page.

Settings include larger labels, solid sheets and reduced motion. Copy link uses the app’s own clipboard. The app persists settings and up to 64 pins in its own VioletOS journal. Open tabs and in-page drafts live only in this process.

## What the app includes

[The engine adapter](engine/lib.rs) directly compiles nine unmodified modules from the pinned VioletOS browser. They cover AK strings, DOM construction, CSS, layout, HTTP, URL handling, image decoding, article extraction and reading embedded page data. The [Ladybird Rust HTML tokenizer and tree builder](https://github.com/LadybirdBrowser/ladybird/tree/c87319cd8b89404aff26d791fb6a2c8007fe1b65/Libraries/LibWeb/HTML/Parser/Rust) come from VioletOS’s own fetch script. [The build adapter](engine/build.rs) derives the required name symbols from Ladybird’s headers.

VioletHue implements its own app entry point, touch UI, keyboard, navigation, tab lifetime, preferences and scheduling. It runs in one ARM64 app. It requires neither a modified OS image nor full Hue’s renderer, network and GPU helper executables.

- The browser reads HTTP and HTTPS pages, applies supported CSS, handles links and anchors, fetches up to six applicable linked stylesheets and decodes nearby images. It can show some article data embedded in scripts without running the scripts.
- The local path does **not execute JavaScript**. Dynamic sites can be incomplete. There is no VioletGlass remote renderer, extension runtime, full media player, download manager or account sign-in workflow.
- Text, textarea and search inputs support restricted GET submission to the same HTTPS origin. Password forms and POST submissions are unavailable. This build is for development and reading.
- Reader uses the stock extractor. It is offered for supported articles with up to 512 KiB of input and 12,000 DOM nodes. The extracted view is limited to 96 KiB of markup and uses text and image descriptions. Toggling it uses the existing page locally.

## Keeping memory down

[Navigation](src/browser/navigation.rs) keeps at most 12 tab records, each with at most 64 history entries. Two tabs can have live views. A hidden, unedited view sleeps after 30 seconds, or sooner under memory pressure, on focus loss or when another view needs its slot. A form with detected keyboard edits stays live until the user agrees to release it. The app can still be terminated by the OS.

A sleeping tab keeps its title, address, navigation record and offsets. The [deck](src/ui/deck.rs) never wakes a tab to draw it. Selecting it reloads it. Large previews exist only while the deck is visible. At most three smaller previews live briefly after switching. Fields with edits are excluded from previews. Focus loss and memory pressure clear the preview cache.

[Page scheduling](src/web/portable.rs) admits up to two concurrent page jobs and one image batch. A waiting tab keeps only its latest destination. The worker limit includes results awaiting delivery. The stock network module can perform parallel subrequests within a job. The [image window](src/web/portable/images.rs) tracks up to eight nearby sources, requests at most two per batch and budgets 6 MiB of retained decoded pixels per live view. Transient decoder allocations and the OS display buffer are separate.

## Build from the Windows workspace

Use PowerShell from the [development CLI root](../../README.md). The project needs Python 3.12 or later, Pillow, Git, the VioletOS development CLI, Rust 1.98 with its ARM64 musl target and the normal Windows Rust build prerequisites. The lint checks also use Ruff, rustfmt and Clippy.

```powershell
.\violet.cmd doctor
python apps/violethue/tools/prepare.py
.\violet.cmd emulator start
.\violet.cmd app dev violethue
.\violet.cmd emulator view
```

On a new machine, run the CLI’s emulator setup first. Preparation creates a separate sparse SDK checkout under this project’s ignored `build/` directory, uses the SDK’s pinned Ladybird fetcher, and installs Zig 0.14.1 locally for C dependencies. It leaves the CLI’s cached upstream checkout alone. Use `app run violethue` for subsequent launches. Closing the viewer leaves the emulator active. Use `.\violet.cmd emulator stop` to free its resources.

## Verify

```powershell
.\apps\violethue\tools\test.ps1 -Lint -Arm64
.\violet.cmd emulator start
.\violet.cmd app test violethue
```

The host checks include the stock browser’s unit tests, source and license checks, the browser controller, real layout and rendering, and tests for the timing harness. The guest script exercises the bundled pages, Reader, search within a page, navigation, tabs and touch gestures. The [performance guide](PERFORMANCE.md) covers the separate benchmark profile and network checks.

Upstream notices are kept alongside the adapter for [VioletOS](engine/LICENSE-VioletOS) and [Ladybird](engine/LICENSE-Ladybird). Built programs, captures, profiles and SDK trees stay out of version control.
