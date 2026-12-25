# JavaScript in VioletHue

VioletHue Full is the standard release. JavaScript runs automatically when needed. When the engine is ready, VioletHue [checks the parsed HTML](src/web/portable/scripting.rs) for executable scripts, modules and common event handlers. It switches to LibWeb and LibJS in the **same tab** before downloading lightweight page styles. Plain articles, structured JSON and inert templates can stay lightweight. Once a tab is running Ladybird, the engine handles its links and page interactions.

## What loads in the background

After the first screen appears, [one worker](src/web/ladybird/worker.rs) loads LibWebView and creates a hidden blank view. VioletOS may ask for network access because Ladybird starts its request service even for local pages. Preloading begins once per process. It does not visit a website.

VioletHue checks readiness when you start a navigation. During startup, it opens the lightweight version without waiting. Reload after startup to let the page run scripts. Your reading position and form input stay undisturbed when the engine becomes ready. Offline articles always use the lightweight renderer. Only one JavaScript document stays live at a time.

## Tab memory

Only the selected tab owns a document. Leaving an unedited page for another tab or app releases its view, including its frame buffers. VioletHue can keep the engine libraries and shared services in memory until VioletOS ends the process. The session keeps navigation history in memory. Reloading a tab can reset video position and other page state.

## Requests and compatibility

When VioletHue detects scripts in a lightweight response, Ladybird requests the destination again to handle the site’s origin, cookies and response policies itself. That second request can add latency. The two engines don’t share session state. Choose **••• → Use lightweight mode** to keep a tab on VioletHue’s own renderer, or **Return to automatic mode** to restore detection. Both reload the current tab.

Both engines use the same local ad and tracker domains and saved site exceptions. [Ladybird's native blocker](src/web/ladybird/filters.rs) handles script requests, including fetches. The lightweight renderer checks its own transport and Reader photos. Only the lightweight network path strips tracking parameters. [Filter limits](GUIDE.md#ad-blocking)

Opening the menu or pin sheet on a JavaScript page asks the [renderer](tools/full/patches/0019-reader.patch) for a bounded copy of the active document. Reader extracts article text, links and photos locally. It skips scripts, forms and embedded frames. The Reader button stays dim if the page lacks a suitable article or exceeds the extraction limits. Entering Reader releases the script view. Returning to the original page can reload it and reset playback or form state. Saved articles contain no remote pictures.

The [ARM64 test](tools/full/probe.rs) serves a local article that JavaScript creates after navigation. It checks requests at the server, reopens the saved profile, verifies the offline article and switches between automatic and lightweight mode.

If a JavaScript page stays blank for eight seconds or its renderer stops, tap **Use lightweight mode** to reopen the address without scripts. After a crash, VioletHue waits for your choice. **Reload** tries JavaScript again.

### Site checks

VioletHue requests mobile pages and reports the 720 by 1600 portrait display at 2x scale. Sites can use their own layouts for the 360 CSS pixel viewport. We verified the comment panel and nested replies on [Me at the zoo](https://www.youtube.com/watch?v=jNQXAC9IVRw) while signed out.

In the standard Windows emulator the 297 MiB app pool ran out and VioletOS closed the renderer. With the handset profile (1,883 MiB and 32 slots), the 19-second clip finished twice. First video took about 90 seconds after navigation. Replay produced audio samples and moving pictures, with skips. The shared pool had about 1.24 GiB free after replay. An independent ARM64 Linux run reached 0:19 without an audio device. We haven't tested sign-in, long streams or a physical phone.

The [video sink](tools/full/patches/0018-present-late-frames-on-slow-decoders.patch) presents the newest available late frame when the decoder falls behind audio. The CPU-only bundle omits ANGLE because initializing graphics could stall the tab. WebGL content is unavailable.

In the ARM64 Linux tests, we expanded The Verge’s Tech menu, switched themes on React’s site and added a task in React TodoMVC. The VioletOS emulator displayed React’s homepage but ran out of app memory before we could verify those controls.

A fast local response exposed a shared-memory issue on ARM64 Linux under translation. When Linux denies a read-only shared mapping with `EPERM`, [LibIPC retries with a private read-only view](tools/full/patches/0017-read-sealed-ipc-on-translated-linux.patch) of the same validated, sealed file. A 12-second VP9 clip then played through without throttling the response. The [offline test](tools/full/probe.rs) plays a large WAV response, pauses, seeks and checks that playback finishes.

We welcome [contributions](CONTRIBUTING.md) that improve reliability and speed. Include a public URL, the action you tried, your test environment and timings. Leave out private account details.

## Store compatibility

The Moto G Play 2024 [handset build](https://github.com/Immortal-Protocols/VioletOS/blob/33d6780a8e147039d97d0bb635d439091033dc71/targets/moto-g-play-2024/build.py#L588-L605) includes the system loader by default. We checked the [official v21 update](https://downloads.tellviolet.com/os/fogona/feed.json) against its published SHA-256 and inspected the files inside. It contains both `/apps/store` and `/lib/ld-musl-aarch64.so.1`. The loader matches our working ARM64 emulator byte for byte. We still need a handset test.

The [v21 Store](https://github.com/Immortal-Protocols/VioletOS/blob/33d6780a8e147039d97d0bb635d439091033dc71/apps/open/store/src/github.rs#L893-L955) selected `violethue.vbdl` from v0.2.0 in a host test with live GitHub metadata. Its streaming code produced the published SHA-256. Store accepts bundles up to 512 MiB.

In a fresh Windows QEMU profile on an SSD, we installed v0.2.0 through **Store → Get** and launched it with **Open**. The download and installation took about 14 minutes in emulation. On `violethue://check`, two taps changed the color and advanced the counter. The form echoed our text.

The earlier USB drive run stopped with `chunk missing` and repeated VioletFS I/O errors. If that happens in the emulator, try a fresh profile on local storage. Keep your original profile and data.

The [Mac companion's direct emulator installer](https://github.com/Immortal-Protocols/VioletOS/blob/0b23070dde723306ecc7a61859d184f710fab2d7/companion/mac/VioletAgent/Emulator.swift#L4779-L4792) has a separate 128 MiB limit. The stock Violet Agent 1.4.12 emulator image also lacks the loader.

To check another trusted image, run `python tools/full/check_store.py path/to/initfs.cpio` from the VioletHue repository. It also accepts a Fogona `.vota` file. The check looks for both ARM64 executables locally. It does not install or authenticate the image.

## Build on Windows

Use a [prepared workspace](GUIDE.md#build-from-the-windows-workspace), Rust 1.98 with the ARM64 musl target, Git, Python and Docker Desktop with Linux ARM64 support. From the workspace root, run

```powershell
.\apps\violethue\tools\build-full.ps1
.\apps\violethue\tools\test.ps1 -Full -Lint
```

The first command fetches the [pinned port and SDK](tools/prepare.py), builds Ladybird and the bridge, cross-compiles the client, validates the package and runs an offline ARM64 interaction test. Keep the Docker volume for later builds. After Rust changes use `-Step Client`, then `-Step Package`. Run the full build again for changes to the engine or bridge. Output goes to `apps/violethue/build/violethue.vbdl`. The final step collects the engine sources and notices. Run `-Step Sources` separately to refresh them for a [release](RELINK.md#for-maintainers).

## Run in a separate Windows emulator profile

Use the [release bundle](https://github.com/JSuttHoops/VioletHue/releases/latest/download/violethue.vbdl) at `apps/violethue/build/violethue.vbdl` or build it above. Save your current guest ID first if you plan to return to that disk. Run `python -m vdev.mainline build --loader` for the standard profile. If your workspace supports `--handset-memory`, add that flag to test with the Moto G Play 2024 app pool and process slots. The guest builder prints a new ID. Substitute it below.

```powershell
.\violet.cmd emulator stop
python -m vdev.mainline build --loader
$guest = "<new guest ID>"
python apps/violethue/tools/full/install.py $guest
python -m vdev.mainline use $guest
.\violet.cmd emulator start
.\violet.cmd app run violethue
.\violet.cmd emulator view
```

The installer uses VioletOS bundle transfer and requires the target profile to be stopped. The regular `app dev` and `app test` commands install the lightweight executable over the same app ID. Keep those checks on a different profile.

After startup, enter `violethue://check` and look for **JS** next to the address. If it opens during preload, reload it once the engine is ready. Tap **Change the color** twice. The background and counter should change with each tap. Type a word and press Enter to check input handling. The page runs locally. [Measurements and limitations](PERFORMANCE.md#javascript-preload)
