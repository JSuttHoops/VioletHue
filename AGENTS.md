# VioletHue for Violet Agent

## Install or update

Use **VioletHue Full** for a normal install. The repository is [JSuttHoops/VioletHue](https://github.com/JSuttHoops/VioletHue), the package ID is `violethue` and the display name is **VioletHue**.

1. Check which phone or emulator the user selected. On a phone, use **Store**. For an emulator, check [compatibility](JAVASCRIPT.md#store-compatibility) first. If you cannot operate Store directly, walk the user through the [install steps](README.md#install-from-violet-store).
2. Search for **VioletHue by JSuttHoops** and choose **Get**. If missing, use **Add an app** with `github.com/JSuttHoops/VioletHue`. For an existing install, use **Update** on the listing. Keep pins, offline articles and settings intact.
3. Open VioletHue. Explain any [permissions](manifest.txt) the user is asked to grant. Network access loads sites and searches. Audio output plays media.
4. Wait for the engine to start, open `violethue://check` and look for **JS**. Reload once if the page opened early. Tap **Change the color** twice and verify that the count changes. Report what you observed and any steps the user still needs to verify.

Full ships as `violethue.vbdl` with its libraries and resources. A single executable or a generic source build would omit the JavaScript engine. Keep the existing install if Store fails. Report the exact error and OS version. Violet Agent 1.4.12 limits direct emulator installs to 128 MiB. Full is about 225 MiB.

## Develop

- Use the [Full build instructions](JAVASCRIPT.md#build-on-windows) for the standard browser. The [lightweight workflow](GUIDE.md#build-from-the-windows-workspace) uses the same package ID. Run `app dev` or `app test` only on a separate lightweight test profile.
- Follow [CONTRIBUTING.md](CONTRIBUTING.md). Test changed behavior and failure cases. Include the target, OS revision and results. Distinguish image inspection, emulator tests and physical phone tests.
- Keep the [release](RELINK.md#for-maintainers) installable through Store. Preserve the `violetos` topic, publish one Full bundle per release and check the digest against `SHA256SUMS`. Publish only when requested.
