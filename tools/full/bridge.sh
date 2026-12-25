#!/usr/bin/env bash
# Build against the exact generated LibWebView headers in the engine build.
# Only the disposable translation unit gets VioletHue's additional callbacks.
set -euo pipefail
cd /workspace
mkdir -p build/hue-bridge build/hue-shim
cp /app/build/port/shim/* build/hue-bridge/
cp /app/bridge/context.inc build/hue-bridge/
# The context-menu receiver is a virtual method on the final shim class.
# Keep the extension localized and fail on an unexpected upstream revision.
grep -q '^    void set_text_input_callback(' build/hue-bridge/violet_webview.cpp
sed -i -e '/^#include <LibWebView\/HeadlessWebView.h>/i #include <LibWebView/ContextMenuRequest.h>' \
       -e '/^    void set_text_input_callback(/i #include "context.inc"' build/hue-bridge/violet_webview.cpp
printf '\n' >> build/hue-bridge/violet_webview.cpp
cat /app/bridge/hue.inc /app/bridge/history.inc >> build/hue-bridge/violet_webview.cpp
# Keep the embedding shim within the existing three 64 KiB bundle chunks.
# Violet stages updates in a single free run while the old version is live.
cmake -S build/hue-bridge -B build/hue-shim -G Ninja \
    -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_CXX_COMPILER=clang++ \
    -DCMAKE_CXX_FLAGS_RELEASE="-Os -DNDEBUG -ffunction-sections -fdata-sections" \
    -DCMAKE_CXX_FLAGS="-march=armv8-a -mcpu=cortex-a53 -mno-outline-atomics" \
    -DCMAKE_SHARED_LINKER_FLAGS="-Wl,--gc-sections -Wl,-z,relro -Wl,-z,now -Wl,-z,noexecstack -Wl,-z,text" \
    -DLADYBIRD_SRC=/workspace/upstream \
    -DLADYBIRD_BUILD=/workspace/build/ladybird-release
target=violet_webview
if [[ "${1:-}" == "--check" ]]; then
    target=CMakeFiles/violet_webview.dir/violet_webview.cpp.o
fi
cmake --build build/hue-shim --target "$target" -j"${JOBS:-8}"
