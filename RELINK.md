# Rebuilding VioletHue with FFmpeg

The ARM64 browser statically links FFmpeg 8.1.4 under [LGPL 2.1 or later](engine/LICENSE-FFmpeg). You can modify FFmpeg and relink the app for your own use. You may reverse engineer the linked work to debug those changes.

## Full bundle

The standard release is `violethue.vbdl`. Download the matching source archives, notices and checksums from the [same release](https://github.com/JSuttHoops/VioletHue/releases). The app source ZIP includes the native player and Violet Ladybird port. The engine tarball includes Ladybird sources, engine crates and notices, musl, FFmpeg 9.0.2 and other library sources. The FFmpeg overlay and patches are under `Meta/CMake/vcpkg/overlay-ports/ffmpeg` inside `ladybird.tar.gz`. The player and engine use different FFmpeg builds.

To rebuild Full, use a fresh checkout of the release tag and the [Windows instructions](JAVASCRIPT.md#build-on-windows). Build the engine first. For changes to the native player, run the custom FFmpeg command below from that checkout, then run `tools/build-full.ps1 -Step Client` and `-Step Package`. To replace the dynamic codec libraries, put ABI-compatible builds in the Docker volume at `/workspace/build/stage/lib` under the same SONAMEs and rerun the package step. The bundle runs its ARM64 tests before replacing the output.

## Standalone player from a release

Verify the files against `SHA256SUMS`. Extract `violethue-source.zip` to a short path on Windows. Use PowerShell in the extracted folder. The archive contains the browser, pinned SDK and parser sources, vendored Cargo dependencies, the original FFmpeg archive, build scripts and notices. You don't need Git, the emulator or a Violet Agent account.

Use Python 3.12 or newer, Visual Studio C++ Build Tools, Rust 1.98 with the MSVC host, and Docker Desktop running Linux containers. The first build needs the Zig packages and Docker image. Cargo uses the included sources.

```powershell
rustup target add aarch64-unknown-linux-musl
python -m pip install --target build/toolchain ziglang==0.14.1
docker pull mirror.gcr.io/library/rust:1.95-bookworm
python tools/relink.py
```

The result is `build/violethue-aarch64.elf`. The [build script](tools/media.sh) selects the MOV/MP4 demuxer, H.264 and AAC decoders and audio resampling. [The adapter](tools/media.py) edits the VioletOS shim. The bundled FFmpeg source is unmodified.

## Replace FFmpeg

Unpack `build/media/ffmpeg.tar.xz`, edit the source under `ffmpeg-8.1.4` and repack the top-level directory. Keep the original archive intact.

```powershell
tar -xf build/media/ffmpeg.tar.xz
# Edit the unpacked source before continuing.
tar -cJf custom.tar.xz ffmpeg-8.1.4
python tools/relink.py --ffmpeg custom.tar.xz
```

This recompiles the libraries and shim and relinks the browser. The replacement needs compatible headers and symbols. Run the original command without `--ffmpeg` to restore the stock build.

## For maintainers

From the root of the VioletHue repository, prepare the SDK, Zig and media inputs with `python tools/prepare.py --media`. Install Rust's `rust-docs` component and run `cargo fetch --locked`. Check `python tools/notices.py` and review any dependency changes before regenerating the inventory with `--write`.

Run `tools/build-full.ps1` and then `python tools/release.py`. The release script checks the 512 MiB Store limit, entry point, manifest and inspection report. It stages the Full bundle, both source archives, notices and checksums under `build/release-full`. Distribute all five files together. Use `python tools/release.py --lightweight` for the separate ELF in `build/release-lightweight`. Neither command publishes to GitHub.
