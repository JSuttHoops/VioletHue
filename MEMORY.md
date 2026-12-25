# VioletHue memory on public pages

## One live page

VioletHue releases the previous document before opening another one. The tab switcher keeps up to 12 addresses with history and positions. Going Home clears previews and releases unedited pages. A permission sheet can temporarily cover a pending request. A system interruption also protects an edited form.

In the Windows emulator, [the lightweight test](tools/compare.py) served small local pages with caching disabled. We counted requests to check that looking at cards did not reload them.

| Lightweight sample | Live pages | Main process | Display | Total |
| --- | ---: | ---: | ---: | ---: |
| First article | 1 | 10,828 KiB | 9,088 KiB | 19.4 MiB |
| Two tabs | 1 | 11,384 KiB | 9,088 KiB | 20.0 MiB |
| Twelve tabs | 1 | 12,428 KiB | 9,088 KiB | 21.0 MiB |

Selecting a sleeping card made one request. In a separate run, the selected article reloaded in 0.223 seconds after 21 seconds on Home. A public site can take much longer.

### Full build with video

The [signed-out playback test](JAVASCRIPT.md#site-checks) used a separate 1,883 MiB app pool. Ladybird runs helpers, so the main process alone misses much of the cost. The table shows **pool-wide** readings, including other running apps. Samples can miss peaks.

| Windows QEMU sample | Live pages | Pool free | Pool in use |
| --- | ---: | ---: | ---: |
| Initial address field | 0 | 1,832,576 KiB | 93 MiB |
| Mobile watch page | 1 | 1,436,332 KiB | 480 MiB |
| After 21 seconds on Home, just before reload | 0 | 1,608,528 KiB | 312 MiB |

The pool recovered **168 MiB** between the page and return samples. The guest went from ten processes to four. VioletHue kept its process ID, reloaded the selected tab and started playing again. Some engine and system memory remains allocated. These numbers come from the single-page build before a follow-up fix for first-run permission prompts. Physical handset measurements are pending.

## Earlier lightweight measurements

On 24 December 2026, the ARM64 release used **23.6–26.8 MiB** with one settled page. The largest sample was **34.3 MiB** during 10 tabs · TechCrunch. That is **0.90% of 4 GB** and **11.6% of the emulator’s 297.0 MiB shared application pool**. These public reading workloads were light relative to both numbers. The phone's usable app pool may differ.

The updated executable was **5,503,574 bytes**, up from 5,449,766 bytes. File size is separate from memory in use. Launch used 8.7 MiB in app pages and 8.9 MiB for the display surface. Every total below includes that surface.

### Before immediate tab release

| Page or step | Live views | Earlier MiB | Updated MiB | Updated maximum sample MiB | Updated share of 4 GB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Launch | 0 | 17.6 | 17.6 | — | 0.46% |
| Engadget | 1 | 23.4 | 23.6 | 23.6 | 0.62% |
| Wikipedia | 1 | 24.1 | 24.4 | 26.3 | 0.64% |
| The Verge | 1 | 25.9 | 25.7 | 27.9 | 0.67% |
| Ars Technica | 1 | 26.1 | 26.2 | 28.1 | 0.69% |
| TechCrunch | 1 | 26.6 | 26.8 | 31.2 | 0.70% |
| Hacker News | 1 | 25.3 | 25.3 | 25.4 | 0.66% |
| 2 tabs · Wikipedia | 2 | 26.5 | 26.6 | 28.3 | 0.70% |
| 6 tabs · The Verge | 2 | 30.6 | 30.6 | 32.4 | 0.80% |
| 12 tabs · The Verge | 2 | 30.5 | 30.6 | 32.9 | 0.80% |
| After 30 s idle | 1 | 27.5 | 27.5 | 27.5 | 0.72% |

The largest single-tab sample was 31.2 MiB. The prior build's largest sample across all steps was 33.9 MiB. Individual settled single-tab readings changed by at most 0.3 MiB. These are separate runs against live pages, so small differences may come from changing responses or sample timing.

With all twelve slots occupied, only two views were live. The background view went to sleep after 30 seconds without edits, releasing **3.1 MiB** in this run. The remaining tab records retain navigation history, titles and offsets. A sleeping tab reloads when selected. This earlier policy allowed a second live page for form edits. The browser caps nearby decoded images at 6 MiB per live view. Temporary decoders and network buffers can add to this.

## What was measured

- The same local VioletOS ARM64 emulator ran both builds from a fresh launch. The baseline is VioletHue before this header, CSS and menu pass. It is separate from the stock browser and the [older launch benchmark](PERFORMANCE.md).
- [Emulator measurements](src/device/metrics.rs) read VioletOS app-owned and display-surface KiB on existing event-loop wakes during page work, at least 80 ms apart for up to 128 busy samples, then once when the active page is ready and workers are idle. An idle-only step has one reading. The launch reading is the editable field. No URLs, titles or typed text go into these counters.
- The maximum is the largest observed sample, not an allocation high-water mark. Short spikes, the Windows emulator process, separate kernel costs, the keyboard, the deck and site menu overlays are outside this page-load measurement. This is not a physical phone benchmark or a guarantee about video, long sessions, large documents or other applications.
- One MiB is 1,048,576 bytes. The 4 GB comparison uses 4,000,000,000 bytes. The shared pool percent uses the emulator's reported 304,128 KiB capacity. Other apps share that space.
- [All samples by step](memory.csv) include both runs, live view counts, full KiB values and observation counts. The counters run only when the VioletOS device label is QEMU.

## Repeat the workload

Build the app in the Windows workspace with `.\violet.cmd app dev violethue` on a fresh local guest. Wait for the first field, then open these pages in order in the same tab, waiting for a new `VioletHue memory` line after each navigation.

1. [Engadget](https://www.engadget.com/gaming/nintendo/nintendo-switch-2-review-more-of-what-you-love-120048430.html)
2. [Wikipedia](https://en.wikipedia.org/wiki/Lighthouse)
3. [The Verge](https://www.theverge.com/science/1058124/spacex-orbital-data-centers-starmind-astronomy-night-sky)
4. [Ars Technica](https://arstechnica.com/space/2023/10/nasa-wants-the-voyagers-to-age-gracefully-so-its-time-for-a-software-patch/)
5. [TechCrunch](https://techcrunch.com/2026/12/24/popular-to-do-app-things-now-works-with-chatgpt-and-claude/)
6. [Hacker News](https://news.ycombinator.com/)

Leave Hacker News open. Use the deck to create a new tab for each remaining step, in order. Open Wikipedia, Engadget, TechCrunch, Ars Technica, The Verge, Hacker News, Wikipedia, Engadget, TechCrunch, Ars Technica and The Verge. With the current build, check for `live=1` after every navigation, including tab twelve. Go Home, return and check the `background` sample for `live=0` before the page reloads. Sum the `main` and `surface` KiB for settled memory. The `max` field already includes both.
