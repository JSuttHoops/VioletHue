# JavaScript in VioletHue

The experimental Full build runs Ladybird on the device. Open a page, tap **••• → Open with JavaScript**, and look for **JS** next to the address. The original tab stays available. Navigation in the new tab uses LibWeb and LibJS. **••• → Open in lightweight tab** switches back by opening a new copy. New searches in fresh tabs default to lightweight browsing.

## What loads in the background

After the first screen is presented, [one worker](src/web/ladybird/worker.rs) opens the bundle’s LibWebView library and creates a hidden, blank view. This starts the engine and its helpers without visiting a site. VioletOS may ask for network access because Ladybird starts its request service even for local pages. Preloading begins once per process, when you open VioletHue.

If you open a JavaScript tab early, the worker receives its latest address when startup finishes. Stop or close the tab to cancel a waiting address. There is one live script view. Sleeping tabs release their renderer and may retain a short in-memory history. Unsaved site state can be lost. An unavailable library leaves lightweight browsing usable. An OS image without the required loader cannot start the Full build.

**Privacy and compatibility** — JavaScript tabs use Ladybird’s requests, cookies and page rendering. Sessions use memory-only mode. VioletHue’s ad and redirect filters, Reader and article downloads only apply to lightweight pages. Opening a page in the other mode makes a new request. The two modes don’t transfer form contents. LibJS runs with its JIT disabled. YouTube playback, logins and arbitrary web applications are unverified.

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

Enter `violethue://check`. Tap **Change the color** twice. The background and counter should change with each tap. Type a word and press Enter to check input handling. The page runs locally. [Measurements and limitations](PERFORMANCE.md#javascript-preload)
