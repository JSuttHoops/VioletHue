# JavaScript in VioletHue

The Full build supports JavaScript by default. When the engine is ready, VioletHue [checks the parsed HTML](src/web/portable/scripting.rs) for executable scripts, modules and common event handlers. It switches to LibWeb and LibJS in the **same tab** before downloading lightweight page styles. Plain articles, structured JSON and inert templates can stay lightweight. Once a tab is running Ladybird, the engine handles its links and page interactions.

## What loads in the background

After the first screen appears, [one worker](src/web/ladybird/worker.rs) loads LibWebView and creates a hidden blank view. VioletOS may ask for network access because Ladybird starts its request service even for local pages. Preloading begins once per process. It does not visit a website.

VioletHue checks readiness when you start a navigation. During startup, it opens the lightweight version without waiting. Reload after startup to let the page run scripts. Your reading position and form input stay undisturbed when the engine becomes ready. Offline articles always use the lightweight renderer. Only one JavaScript document stays live at a time.

## Requests and compatibility

When VioletHue detects scripts in a lightweight response, Ladybird requests the destination again to handle the site’s origin, cookies and response policies itself. That second request can add latency. The two engines don’t share session state. Choose **••• → Use lightweight mode** to keep a tab on VioletHue’s own renderer, or **Return to automatic mode** to restore detection. Both reload the current tab.

VioletHue’s ad and redirect filters, Reader and article downloads apply to lightweight pages. Ladybird’s requests use its own networking. The Full build uses memory-only sessions and the LibJS interpreter. JavaScript support alone doesn’t establish compatibility with every web API, media format or sign-in flow.

If a JavaScript page stays blank for eight seconds or its renderer stops, tap **Use lightweight mode** to reopen the address without scripts. After a crash, VioletHue waits for your choice. **Reload** tries JavaScript again.

### Site checks

In the Windows VioletOS emulator, the system ran out of app memory and closed the renderer while opening [Me at the zoo](https://www.youtube.com/watch?v=jNQXAC9IVRw). In a separate ARM64 Linux test with more memory, the signed-out watch page loaded. After we tapped Play, YouTube reported a playback error at 0:00. We haven’t tested sign-in or a physical phone.

In the ARM64 Linux tests, we expanded The Verge’s Tech menu, switched themes on React’s site and added a task in React TodoMVC. The VioletOS emulator displayed React’s homepage but ran out of app memory before we could verify those controls.

A local 12-second VP9 clip exposed a separate media issue on ARM64 Linux. The media process rejected a shared-memory transfer on a fast local response. Sending the same file in paced 16 KiB writes let us play, pause, seek and finish it. We haven’t confirmed whether this explains YouTube’s error.

We welcome [contributions](CONTRIBUTING.md) that improve reliability and speed. Include a public URL, the action you tried, your test environment and timings. Leave out private account details.

## Build on Windows

Use a [prepared workspace](GUIDE.md#build-from-the-windows-workspace), Rust 1.98 with the ARM64 musl target, Git, Python and Docker Desktop with Linux ARM64 support. From the workspace root, run

```powershell
.\apps\violethue\tools\build-full.ps1
.\apps\violethue\tools\test.ps1 -Full -Lint
```

The first command fetches the [pinned port and SDK](tools/prepare.py), builds Ladybird and the bridge, cross-compiles the client, validates the package and runs an offline ARM64 interaction test. Keep the Docker volume for later builds. After Rust changes use `-Step Client`, then `-Step Package`. Run the full build again for changes to the engine or bridge. Output goes to `apps/violethue/build/violethue.vbdl`. The standard release process only packages the lightweight version.

## Run in a separate Windows emulator profile

Use a workspace with `vdev.mainline build --loader`. Save your current guest ID first if you plan to return to that disk. The guest builder prints a new ID. Substitute it below.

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
