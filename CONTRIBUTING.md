# Contributing to VioletHue

We encourage you to use coding agents. For traceability, please consider naming the model and version you used in your pull request. This is optional.

Keep each pull request focused on one change. Read the diff, try the result yourself and be ready to explain how it works.

## Make more sites work

We welcome compatibility fixes and speed improvements, especially for script-heavy sites. Share a public URL and a small reproducible example. Include the device or emulator, whether Ladybird had finished starting, and time to the first usable page before and after your change. Test a second site that uses the same pattern.

## Test your change

Test every function you add or change, including failure cases. Add a regression test for each bug fix. For rendering fixes, use a small HTML example that works across sites.

Follow the [setup guide](GUIDE.md#build-from-the-windows-workspace), then run these checks from the folder containing `violet.cmd`.

```powershell
.\apps\violethue\tools\test.ps1 -Lint -Arm64 -Visual
.\violet.cmd emulator start
.\violet.cmd app test violethue
```

For [JavaScript changes](JAVASCRIPT.md), also run the tests with `-Full` and check the ARM64 bundle on a separate loader-enabled profile. The `app test` command above installs the lightweight build.

In the pull request, explain the problem, what changed, what you tested and anything you couldn't verify. Include a screenshot or short recording for visible changes. Say whether you used an emulator or a handset.

## Write for someone new

Update the README when behavior or setup changes. Use plain language, show a working example and check that someone starting from a fresh checkout can follow the steps. If you change the architecture, a small Mermaid diagram showing how the parts connect is encouraged.
