# VioletHue performance

## JavaScript preload

The pre-release Full build used for this benchmark measured **231.1 MiB** (242,352,128 bytes). The [v0.2.0 Store bundle](JAVASCRIPT.md#store-compatibility) is **224.9 MiB** (235,864,064 bytes). Its offline [ARM64 test](tools/full/probe.rs) in Docker opened the guide during preload, then entered `violethue://check` in the same tab. Script detection switched renderers automatically. The test checked that the tab count stayed at one, both button taps changed the rendered page, the form accepted text, and Back returned to the lightweight guide.

| Milestone | Elapsed from test start |
| --- | ---: |
| First screen drawn | 53 ms |
| Lightweight guide ready | 199 ms |
| Ladybird worker ready | 547 ms |
| Script page drawn | 1.92 s |
| First JavaScript click reflected on screen | 2.15 s |

The clock starts after client construction. These timings exclude OS launch and web requests. Docker reported an unavailable shared font catalog. The offline checks passed. A public page that triggers a second request can take longer.

A second ARM64 run served two pages over loopback with external networking disabled. A page containing only structured JSON stayed lightweight. The second page loaded an external script, called `fetch`, and updated its title in the same tab. The last step took about 1.36 seconds from the end of the JSON test. Public websites introduce additional network and page costs.

In Windows QEMU on VioletOS `f463ad0a553a`, navigating to the local test during preload took **520 ms** to show the lightweight page (16,066 to 16,586 ms on the app clock). Once the worker was ready, a normal reload switched that same tab to Ladybird. It took **about 97 seconds** from the reload to observing the first interactive page in the cold emulator. Tapping the button changed the counter and background color. Worker readiness means the browser can accept a script page. The renderer may still need to load code and fonts. These measurements do not predict handset speed.

## Lightweight build

See [ARM64 memory measurements](MEMORY.md) for the separate twelve-tab stress test.

## Pin storage on VioletOS main

Three fresh app launches per build on the same running Windows AArch64 QEMU guest at [f463ad0a553a](https://github.com/Immortal-Protocols/VioletOS/commit/f463ad0a553aa2a6525db57d155348500a086d3d). We reinstalled before every launch in the order old, new, new, old, old, new. Times are medians from the host input command to the first matching screen pixel. They include screenshot polling and exclude installation, guest boot and network traffic.

| Measurement | Previous release | Storage build |
| --- | ---: | ---: |
| Launch to keyboard | 3.674 s | 3.725 s |
| Open `violethue://coast` | 103 ms | 67 ms |
| Confirm a link pin | 298 ms | 330 ms |
| First Reader open | 4.341 s | 4.258 s |
| Reopen Reader | 204 ms | 180 ms |
| Pin with article | — | 579 ms |
| Open saved article after Reader was used | — | 270 ms |
| App memory at keyboard, excluding the unchanged 9,088 KiB surface | 10,672 KiB | 10,728 KiB |
| ARM64 package | 7,274,581 B | 7,324,181 B |

Launch ranges overlapped (3.501–3.682 s and 3.373–3.986 s). This small sample cannot establish a startup regression or speedup. Plain pins now wait for durable storage. They took 304–530 ms on the new build. The 270 ms offline result is for a short article with Reader fonts already loaded. In a separate recovery check we pinned the same article, restarted the guest immediately after confirmation, and opened the offline pin before using Reader. That single cold open took 6.101 s. We cleared the pins, rebooted again and verified the list stayed empty. These are emulator measurements only.

## Earlier launch benchmark

Tested on 24 December 2026 in the official VioletOS ARM64 emulator supplied with Violet Agent 1.4.12 on a Windows x86-64 host. The guest used its original OS image. The release executable was 3,944,838 bytes (3.76 MiB). Its SHA-256 was `b83edc5b40f324a05584e8a488143343534308a329a8aa91244a57d539ebf12d`.

## Installed app on a fresh boot

VioletHue’s median launch time to an editable field was **0.929 seconds**. All eight launches finished below the earlier 1.86-second target. That target was a previous stock result for opening the keyboard on a development guest. The stock column below is the new baseline, measured directly on the official guest.

| Measured interval | Stock Ladybird | VioletHue |
| --- | ---: | ---: |
| Launch to visible address field | 1.300 s (1.173–1.430) | 0.929 s (0.879–1.083) |
| Launch to keyboard ready | 1.611 s (1.486–1.735) | 0.929 s (0.879–1.083) |
| Enter to first HTTP request | 2.160 s (2.136–2.170) | 0.076 s (0.063–0.083) |
| HTTP request to visible text | 0.577 s (0.544–0.642) | 0.114 s (0.079–0.133) |
| Enter to visible text | 2.739 s (2.700–2.811) | 0.190 s (0.142–0.208) |
| Launch through automatic typing to visible text | 4.356 s (4.267–4.480) | 1.161 s (1.111–1.276) |
| Link tap to second article | 0.361 s (0.328–0.390) | 0.360 s (0.329–0.393) |

Each cell shows the median followed by the observed range in seconds. [All 16 observations](timings.csv) are in execution order. Each pair alternates which app goes first. The guest reboots before every launch. The host disk cache is not flushed. Measurements start after boot, installation and the first network permission prompt. In ordinary use, the initial permission prompt can add however long it takes to answer.

The stock field requires one tap before typing. The test taps it automatically. VioletHue opens with the keyboard up. The Enter timer excludes typing. The launch-through-text timer includes automatic text entry, so it does not predict how long a person takes to type. Medians are computed per interval and may not add up.

The [comparison script](tools/compare.py) serves the same small HTML articles through a guest-only relay pointing to loopback. Responses request no caching. Each transition must produce a new request and visible text against the expected page background. The link check locates and taps the rendered link. The script samples frames about every 25 ms plus processing time. Small differences around one frame are difficult to distinguish from scheduling variation.

## Separate checks

- After Enter, a local redirect, linked stylesheet, visible text and decoded PNG took 0.398 s in VioletHue and 2.850 s in stock. The [fixture](tools/check_page.py) also verifies the relative link. Switching Reader on and off, jumping to a section and using Back made no extra requests in VioletHue.
- In one public HTTPS check, visible text on `example.com` took 0.389 s in VioletHue and 2.771 s in stock after Enter. Network conditions vary. This observation is separate from the local comparison.

## Current tab behavior

In the [one-page tests](MEMORY.md#one-live-page), the lightweight build held one live view with twelve open tabs. The switcher made no page requests. Returning from Home fetched a small loopback article once in 0.223 seconds. This timing is specific to that local page.

## Historical tab memory

These timings predate immediate tab release. Current builds unload the previous document on each switch and reload an unedited page on return from Home.

The [emulator counters](src/device/metrics.rs) report the app’s main memory and the OS display surface separately. These are point samples from a single dedicated run with small pages. They do not measure peak allocations on arbitrary sites.

| State | Stored tabs | Live views | Main memory | Display surface |
| --- | ---: | ---: | ---: | ---: |
| Address field | 0 | 0 | 7,412 KiB | 9,088 KiB |
| First article | 1 | 1 | 7,520 KiB | 9,088 KiB |
| Two pages | 2 | 2 | 7,548 KiB | 9,088 KiB |
| Two after idle | 2 | 1 | 7,532 KiB | 9,088 KiB |
| Twelve pages | 12 | 2 | 9,108 KiB | 9,088 KiB |
| Twelve after idle | 12 | 1 | 7,572 KiB | 9,088 KiB |

The app used 52 KiB more main memory with twelve idle tabs than with the first article alone. This includes allocator and UI state. When a tab sleeps, it releases its layout, decoded images and Reader content. Short-lived previews and the navigation record can remain. Edited forms can keep a view live. Previewing a sleeping tab made zero requests. Selecting it made one.

## Historical return from Home

In two separate runs per browser, the guest logged an OS freeze during 21 seconds on Home. Both apps kept their process IDs and redisplayed the first article without an extra request. The link timer below is for the tap after that pause. A retained frame can appear before interaction is fully responsive.

| Measured interval | Stock Ladybird | VioletHue |
| --- | ---: | ---: |
| Reopen to visible article | 0.031 s (0.030–0.032) | 0.031 s (0.030–0.032) |
| Link tap after return to second article | 2.429 s (2.425–2.433) | 0.378 s (0.367–0.389) |

## Why full Hue took minutes

The earlier 8 min 38 s figure was a 518.385-second first navigation using full multiprocess Ladybird in Hue’s custom ARM64 guest. The server saw the first request at 451.143 seconds. Most of that wait occurred before the server had any page to send. That experiment used a different image and an NVMe-backed guest profile.

The lightweight build uses the small native VioletOS path in a single executable. It reuses UI fonts for compatible text and starts parsing on demand. Full Hue’s dynamic engine and helper processes are absent. The timings measure the result of the whole implementation. They cannot isolate the contribution of each change or predict a physical handset’s speed. JavaScript-heavy sites have different compatibility requirements.

## Reproduce

From the [prepared workspace](README.md), build the program and install it once into the dedicated comparison profile. Setup can accept the expected VioletHue network prompt only when the complete permission panel matches its reviewed fingerprint twice. Other runs stop on an unexpected prompt. The normal viewer profile and the stock app are left alone.

```powershell
.\violet.cmd app build violethue
python apps/violethue/tools/compare.py --setup
python apps/violethue/tools/compare.py --runs 8
python apps/violethue/tools/check_page.py
python apps/violethue/tools/compare.py --stress
python apps/violethue/tools/compare.py --resume --runs 2
```

Run `python apps/violethue/tools/check_page.py --live` separately for the optional public HTTPS check. All other browser checks above use local fixtures. The benchmark profile and screenshots are stored in the ignored `apps/violethue/build/comparison/` folder. Run one comparison command at a time and repeat setup after rebuilding.
