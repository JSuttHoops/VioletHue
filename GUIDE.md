# VioletHue guide

[Install VioletHue Full from Store](README.md#install-from-violet-store) on a Violet Phone. In a prepared Windows workspace, [Open VioletHue](Open%20VioletHue.cmd) starts the emulator, opens the installed app and connects the viewer. [Performance measurements](PERFORMANCE.md) separate browser startup from the time it takes to boot VioletOS.

## Try it

1. Tap **Explore VioletHue** on the start screen. The four Field Notes pages are bundled, so you can explore them offline.
2. Follow **Where the tide turns**. Tap **••• → Reader**. Try **Aa** to change the reading style. Tap **×** in the bottom bar to return to the original page at its previous scroll position.
3. Tap the overlapping squares, then **+**, and enter `violethue://night`. Swipe sideways to browse the cards. Tap a card to expand it into the page. With **Reduce motion** on, the page opens immediately.
4. Type part of a tab title or a saved address. Suggestions use local tabs and pins. DuckDuckGo Lite is the default for searches. Tap the violet magnifier or the engine name to change it. Opening an address directly skips search.
5. Use the star to pin a page. Hold a link to copy it or open it in a new tab. Tap the host in the menu for the complete address. **Find** searches the current page.

Choose **Settings → Use flower on Home** to give VioletHue a monochrome 16 × 16 icon. This uses one shared VioletOS icon slot and preserves any icon you drew for the app. You can also turn on larger labels, solid sheets and reduced motion. Copy link uses the app’s own clipboard. The app persists settings and up to 64 pins in its own VioletOS journal. Open tabs and in-page drafts live only in this process.

## Search

**Settings → Search engine** offers DuckDuckGo Lite, Brave Search and a custom SearXNG instance. Older Google and Mojeek selections migrate to DuckDuckGo Lite. Changing engines preserves the text in the search field until you submit it. VioletHue opens a regular HTTPS results page directly. There is no VioletHue search server or API key. Some providers may require JavaScript or present a challenge.

To use SearXNG, choose it and type or paste the HTTPS root or search URL of a trusted instance. Tap **Save** on the keyboard. The instance operator can see submitted searches. VioletHue keeps the endpoint, strips old queries and fragments, and sends a single encoded `q` parameter to the [HTML search endpoint](https://docs.searxng.org/dev/search_api.html). It never retries a failed query with another engine.

**Need an instance? Click here!** opens [searx.space](https://searx.space/) in a new tab. Scroll past the table headings, hold an HTTPS instance link and tap **Copy link**. Tap the address bar, then the violet magnifier, **SearXNG → Paste → Save**. The internal clipboard clears when VioletHue loses focus. You can switch away and keep the instance for later. **Forget instance** removes the saved endpoint and returns active SearXNG users to DuckDuckGo Lite.

## Ad blocking

**Settings → Ad blocking** starts with all five protections on. To allow a site, turn off **Block on this site** and reload. Turn it back on there to remove the exception. The app saves up to 128 exact hostnames. An exception for `news.example.org` covers HTTP and HTTPS on that host. Other subdomains keep their own settings. The global switch preserves your exceptions and individual choices.

- **Ad requests** and **Trackers** filter known hosts and common paths. Ladybird handles JavaScript requests and VioletHue checks lightweight resources and Reader images.
- **Ad redirects** checks known ad destinations. **Clean links** strips recognized tracking tags on lightweight page requests. Ladybird handles later script navigations itself.
- **Hide ad spaces** hides marked slots and removes them during Reader extraction. Reload after a change. Existing offline copies stay as saved.

The session total excludes hidden elements. Ladybird groups repeated blocks by host and resource type on each page. Filters can miss ads served in the same stream as the content. A site can still detect missing browser features after you turn off blocking.

[The matcher](engine/shield.rs) reads a shared, sorted index of 61-bit domain fingerprints and three flags per entry. Builds reject collisions within the list. An unrelated host could theoretically match a fingerprint. Ladybird compiles matching domain rules locally. The cache separates request kinds and network settings. No background updater runs on the phone.

VioletHue supports a subset of EasyList and EasyPrivacy. It skips conditional rules it cannot interpret and runs no extension scripts. To refresh the snapshot, review the revision in [filter_lists.py](tools/filter_lists.py), run `python tools/filter_lists.py` from this app directory, inspect the diff, update [credits](CREDITS.md#ad-blocking) and rerun the checks.

## Pins and offline reading

Open **••• → ☆**. **Save pin** keeps the title and address. For a readable article, **Download article** adds the text, captions and links already extracted from the page. This switch starts off for each pin. There is no second web request. To download a link you already pinned, unpin it and pin it again with the switch on.

Tap an offline pin to read it with your Reader settings. The globe opens the original online. Following a link may use the network. A missing or damaged copy shows an error. Removing a pin deletes its download. **Settings → Clear pins** removes all pins and downloads while leaving open tabs alone.

[Library](src/library.rs) reads the existing Violet SDK journal in `/data/violethue/pr.a` and `pr.b`. It waits for [VioletOS storage](https://github.com/Immortal-Protocols/VioletOS/blob/f463ad0a553aa2a6525db57d155348500a086d3d/runtime/open/data.rs) to commit each change, then checks the bytes. Removal also replaces the older slot. Startup repairs interrupted cleanup. Each download lives in its own numbered `.read` file compressed with miniz_oxide. VioletHue limits the extracted body to 96 KiB and the stored record to 112 KiB per pin. It reads a body only when you open it. If the download fails, the app tries to save just the link and tells you what happened.

## Reader

On supported articles **••• → Reader** opens a local reading layout. The thin line above the toolbar tracks scroll progress. Reading time is an estimate at 220 words per minute. Tap **Aa** for a live preview. Changes apply to all open Readers and persist for future articles. **Reset** restores Paper, Source Serif, 20 px and normal spacing.

The Reader tile stays grey and inactive during loading and when the page has no usable article. A feed made of links, a group of story cards or a document above the extraction limits may have no Reader view. Tap the address in the menu to reach Page info.

Reader preserves inline links, article photos and figure captions. Tap an underlined link to open it or hold it for link actions. Back returns to the article and its reading position. Nearby photos use the same image cache and network filters as normal pages. Opening Reader can request a photo that was outside the original viewport. Images requiring JavaScript or unsupported formats may show a placeholder or description.

Inspired by [Reeeed](https://github.com/nate-parrott/reeeed), [article extraction](src/web/portable/reader/content.rs) separates the headline, byline and word count from the cleaned body. The [presentation layer](src/web/portable/reader.rs) adds the header and applies local typography and colors. This runs in Rust on the loaded page, with no JavaScript or additional web view.

- Choose Paper, Sand, Mist or Ink. Changing color reuses the current layout.
- Choose Source Serif 4, Inter or Go. Inter switches to Go for articles outside the SDK's compact Inter character set.
- Choose 16, 18, 20, 23 or 26 CSS pixels and one of three line spacings. When lines rewrap, Reader tries to keep the same paragraph at the top.

The app embeds unmodified [Source Serif 4 Regular and Semibold](https://github.com/adobe-fonts/source-serif/tree/80d3f8894c09c937bebfa9011247d2e1c79fd6f4/TTF) under the [SIL Open Font License](fonts/LICENSE.md). The shared SDK adapter adds a lazy font constructor to a build-time copy of the Violet text module. It leaves the pinned checkout unchanged and needs no network for fonts.

## How it works

[The engine adapter](engine/lib.rs) compiles the [VioletOS browser’s](https://github.com/Immortal-Protocols/VioletOS/tree/f463ad0a553aa2a6525db57d155348500a086d3d/apps/open/ladybird) AK strings, URL, raster image and embedded page data modules directly. The [build adapter](engine/build.rs) exposes the stock Reader selection and adds DOM, CSS, image sizing and network hooks to build-time copies of the SDK modules. It leaves the SDK checkout unchanged. The [Ladybird Rust HTML tokenizer and tree builder](https://github.com/LadybirdBrowser/ladybird/tree/c87319cd8b89404aff26d791fb6a2c8007fe1b65/Libraries/LibWeb/HTML/Parser/Rust) come from VioletOS’s own fetch script.

VioletHue implements its own app entry point, touch UI, keyboard, navigation, tab lifetime, preferences and scheduling. The lightweight build runs as a single ARM64 executable. The [Full build](JAVASCRIPT.md) adds a dynamic loader requirement and Ladybird helper processes. The following limits describe lightweight tabs.

- The browser reads HTTP and HTTPS pages, applies supported CSS, handles links and anchors and decodes nearby images. It can show some article data embedded in scripts without running the scripts.
- [Stylesheet loading](src/web/portable/sheets.rs) merges inline and linked rules in document order. It considers up to 18 applicable external sheets in groups of three. After the first six it starts another batch only within the first 1.8 seconds. Requests already in flight may finish later. The parser accepts up to 2 MiB of CSS and 8,000 retained rules. A fixed 4 KiB presence index filters selectors that require missing tags, classes or IDs.
- [The cascade](engine/cascade.rs) handles bounded custom-property references and fallbacks, simple selector lists in `:is()` and `:where()`, logical spacing in horizontal left-to-right text and literal or attribute text for `::before` and `::after`. [Layout](engine/placement.rs) skips markers without visible content, keeps links and controls with pinned elements, and supports common positioned boxes and image proportions. It tracks up to 32 non-overlapping pinned ranges. Nested stacking contexts, transforms, generated icons and complex positioning are approximate.
- [Taffy](engine/tracks.rs) calculates row flex and grid placement. Only the direct element children of an eligible container go into a temporary tree. Each tree is limited to 128 items and templates to 16 tracks per axis. The browser measures and paints the contents, then repositions the paint and hit rectangles together. Large collections and mixed text fall back to the native flow algorithms. Common fractional, repeated and spanning columns work. Named areas, subgrid and arbitrary line placements are unsupported.
- [Responsive styles](engine/responsive.rs) use a 360 × 684 CSS pixel viewport. They support common width and height ranges, portrait and touch queries, simple multiplication inside calc(), and fluid min(), max() and clamp() lengths. [Mobile adjustments](src/web/portable/mobile.rs) constrain oversized columns and type, skip inert header buttons and select a nearby width from srcset. These are mobile heuristics. Complex layouts and interactive controls may still differ from a desktop browser.
- [Image decoding](src/web/portable/codecs.rs) adds static WebP through image-webp and simple SVG through resvg with default features disabled. WebP input is limited to 4 MiB, 2,048 pixels per side and 2,097,152 pixels total. Static SVGs are limited to 96 KiB, with smaller limits for inline shapes. External references, script, animation, filters and SVG text are unsupported. Reader and regular pages both fit decoded images into their reserved rectangles without stretching or changing scroll position.
- Lightweight tabs leave JavaScript off. Dynamic sites can be incomplete. There is no remote renderer, extension runtime, download manager or account sign-in workflow.
- Text, textarea and search inputs support restricted GET submission to the same HTTPS origin. Password forms and POST submissions are unavailable. This build is for development and reading.
- Reader uses VioletOS's content selection and clutter filters. The engine adapter exposes the selected DOM nodes so VioletHue can retain article links and images. It accepts up to 512 KiB of input and 12,000 DOM nodes. The extracted view is limited to 96 KiB of markup. Switching views uses the existing page locally.

### Site navigation and mobile styles

The [coverage notes](MOBILE-CSS.md) describe the supported CSS subset and its limits. A menu button can open a native sheet when the site includes a usable navigation list in the HTML. Tap a destination to open it in the current tab. Close the sheet to return to the same scroll position. Script-created menu contents remain unavailable.

## Video

Tap **Play video** or open a direct MP4 or M4V link. The player uses VioletOS Ladybird’s HTTP range reader and supports H.264 video with optional AAC audio. Use the center control to pause or replay, drag the timeline to seek, or skip ten seconds in either direction. Tap the top right icon for landscape, tap the picture to return, then close to resume reading. Leaving the app or a low-memory notification releases the player.

The decoder accepts 8-bit 4:2:0 video up to 983,040 source pixels, including 720p. Playback depends on the server and codec. There is no autoplay, DRM or adaptive streaming. YouTube Lite can display results and watch pages, but playback can fail when YouTube requests sign-in.

## Keeping memory down

See the [ARM64 memory report](MEMORY.md) for the public page comparisons, including the display surface and the twelve-tab workload.

[Navigation](src/browser/navigation.rs) keeps at most 12 tab records, each with at most 64 history entries. The [single page slot](src/browser/sleep.rs) is shared by both engines. Switching tabs releases the current view before creating the next. Going Home or losing focus releases unedited pages and clears the image and preview caches. The browser asks before releasing an edited form on an explicit switch or Home action. An external focus change preserves that form. A network permission prompt keeps an in-flight request while VioletOS still reports the app in front. VioletOS can still terminate the app.

A sleeping tab keeps its title, address, navigation record and offsets. The [deck](src/ui/deck.rs) never wakes a tab to draw it. Selecting it reloads it. Large previews exist only while the deck is visible. At most three smaller previews live briefly after switching. Fields with edits are excluded from previews. Focus loss and memory pressure clear the preview cache.

[Page scheduling](src/web/portable.rs) admits up to two concurrent page jobs and one image batch. A waiting tab keeps only its latest destination. The worker limit includes results awaiting delivery. The stock network module can perform parallel subrequests within a job. The [image window](src/web/portable/images.rs) tracks up to eight nearby sources, requests at most two per batch and budgets 6 MiB of retained decoded pixels per live view. Transient decoder allocations and the OS display buffer are separate.

## Build from the Windows workspace

These steps build the **lightweight executable**. Use a separate emulator profile. The `app dev` and `app test` commands replace Full under the same app ID. To test the standard release, follow the [Full emulator instructions](JAVASCRIPT.md#run-in-a-separate-windows-emulator-profile).

The SDK is pinned to [VioletOS main at f463ad0a553a](https://github.com/Immortal-Protocols/VioletOS/commit/f463ad0a553aa2a6525db57d155348500a086d3d). Run `python apps/violethue/tools/prepare.py --check-main` to check for newer work upstream. When this project's pin changes, run `python apps/violethue/tools/prepare.py --update-sdk` to move a clean SDK checkout to that exact version. The command leaves the emulator disk alone.

Put this repository in `apps/violethue` and run PowerShell from the directory that contains `violet.cmd`. The project needs Python 3.12 or later, Pillow, Git, the VioletOS development CLI, Rust 1.98 with its ARM64 musl target and the normal Windows Rust build prerequisites. The lint checks also use Ruff, rustfmt and Clippy. The default ARM64 build needs Docker with Linux containers to prepare the media libraries once. The media build script checks both downloads and runs the compiler in a container with networking disabled. Repeat preparation if the SDK or media build changes. Use `cargo test --manifest-path apps/violethue/Cargo.toml --no-default-features` to test the browser without the player.

```powershell
.\violet.cmd doctor
python apps/violethue/tools/prepare.py --media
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

### Check audio and video sync

Build the ARM64 app with `.\violet.cmd app build violethue`. With FFmpeg, NumPy and SciPy installed, run `python apps/violethue/tools/av_sync.py`. Repeat with `--sample-rate 44100` to check resampling.

The test plays a generated H.264/AAC clip in a separate emulator profile. It matches the emulator’s speaker output to numbered video frames through pause, resume, skips, scrubbing and replay. It checks for silence while paused and fails if the 95th percentile of the timing error exceeds two frames (80 ms) in any playback step. Results go to `build/av-sync/summary.json` inside the app folder.

## Visual regression checks

The [fixtures](tests/visual) cover nested lists, empty boxes, generated text, a responsive grid, sticky and fixed controls, SVG and captions. Add a local HTML page and matching expectations in [checks.json](tests/visual/checks.json) for each new rendering pattern. Keep public site names and selectors out of the layout logic.

The optional visual command needs Python packages Pillow and psutil. Add Playwright and an installed Chrome for the offline JavaScript-disabled reference column.

```powershell
.\apps\violethue\tools\test.ps1 -Visual -Chrome
```

Open `apps/violethue/build/visual/index.html`. The runner checks text geometry, missing images, expected markers, alignment, visible labels and gaps. It exits with an error on failed checks. Chrome screenshots are for inspection. The current host rendering time and process working set are recorded separately from emulator benchmarks.

To compare revisions, save a copy of `target/debug/examples/render.exe` under the ignored captures folder after a visual run. Then run the visual command on the next build and supply `-Before captures/previous-render.exe`. Use the same build profile for both. [The runner](tools/visual.py) also accepts `--live` with a JSON array of objects containing `name`, `before`, `after` and `chrome` image paths for manual comparisons.

[Credits and third-party notices](CREDITS.md) cover the browser, fonts, Taffy and its dependencies. Built programs, captures, profiles and SDK trees stay out of version control.
