#!/usr/bin/env bash
set -euo pipefail
cd /workspace
mkdir -p build/ccache build/vcpkg-cache build/cargo
# Always build from the locked checkout in a disposable volume. Avoid NTFS
# symlinks, executable-bit loss and CRLF conversion of the upstream scripts.
cp -r /app/build/port/{scripts,patches,shim,chrome,manifest.txt} .
cp /app/tools/full/patches/*.patch patches/
sed -i 's/\r$//' scripts/*.sh patches/*.patch
chmod +x scripts/*.sh
# Keep the two late-loaded ANGLE libraries and avoid rewriting already
# correct paths. Changes are confined to the working copy of the packer.
git apply /app/tools/full/stage.patch
# The pinned port passes the bare word "ccache" as a CMake launcher.
# CMake may canonicalize it relative to /workspace before writing build.ninja.
if [[ ! -e /workspace/ccache ]]; then
    ln -s "$(command -v ccache)" /workspace/ccache
fi
pin=21702e463c62b3d82f1994be8726c43689713f33
if [[ -d upstream/.git ]] && [[ $(git -C upstream rev-parse HEAD) != "$pin" ]]; then
    echo 'Unexpected upstream checkout. Use a fresh Docker volume.' >&2
    exit 1
fi
export LADYBIRD_COMMIT="$pin"
export JS_JIT=OFF
./scripts/build-ladybird.sh
