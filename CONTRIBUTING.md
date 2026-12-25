# Contributing to VioletHue

We encourage you to use coding agents. For traceability, please consider naming the model and version you used in your pull request. This is optional.

Keep each pull request focused on one change. Read the diff, try the result yourself and be ready to explain how it works.

## Test your change

Test every function you add or change, including failure cases. Add a regression test for each bug fix. For rendering fixes, use a small HTML example that works across sites.

Follow the [setup guide](GUIDE.md#build-from-the-windows-workspace), then run these checks from the folder containing `violet.cmd`.

```powershell
.\apps\violethue\tools\test.ps1 -Lint -Arm64 -Visual
.\violet.cmd emulator start
.\violet.cmd app test violethue
```

In the pull request, explain the problem, what changed, what you tested and anything you couldn't verify. Include a screenshot or short recording for visible changes. Say whether you used an emulator or a handset.

## Write for someone new

Update the README when behavior or setup changes. Use plain language, show a working example and check that someone starting from a fresh checkout can follow the steps. If you change the architecture, a small Mermaid diagram showing how the parts connect is encouraged.
