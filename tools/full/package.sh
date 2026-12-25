#!/usr/bin/env bash
set -euo pipefail
cd /workspace
test -e build/stage/libexec/ladybird-render
test -e /result/ld-musl-aarch64.so.1
client=/result/full-target/aarch64-unknown-linux-musl/release/violethue
bash /app/tools/full/check-client.sh "$client"
# Keep a failed screen, script or media probe from replacing a working build.
candidate="$(mktemp -d)"
resources="$candidate/Lagom"
python3 /app/tools/full/resources.py build/stage/share/Lagom "$resources"
install -d "$resources/violethue"
install -m 0644 /app/pages/*.html "$resources/violethue/"
# This target paints on the CPU and has no native EGL driver. Let the
# compositor decline WebGL immediately so feature probes during playback
# cannot block presentation. Keep the media codecs in the normal closure.
python3 scripts/pack-bundle.py \
    --bundle-root /apps/violethue --violetos /violetos --chrome "$client" --shim build/hue-shim/libviolet_webview.so \
    --skip-helpers ladybird-hub,ladybird-reaper,violethue \
    --res "$resources" \
    --loader /result/ld-musl-aarch64.so.1 --entry bin/violethue --name violethue --title VioletHue \
    --manifest /app/manifest.txt --output "$candidate/violethue.vbdl"
python3 /violetos/tools/vbundle.py --inspect "$candidate/violethue.vbdl" > "$candidate/violethue-inspect.txt"
if grep -Eq 'liblib(EGL|GLESv2)_angle[.]so$' "$candidate/violethue-inspect.txt"; then
    echo "Unexpected ANGLE dependency in the CPU-only bundle" >&2
    exit 1
fi
head -5 "$candidate/violethue-inspect.txt"
ulimit -c 0
install -m 0755 "$(dirname "$client")/examples/libjs" /tmp/libjs
timeout -k 6 300 env LD_LIBRARY_PATH=/apps/violethue/lib /tmp/libjs
cp "$candidate/violethue.vbdl" "$candidate/violethue-inspect.txt" /result/
