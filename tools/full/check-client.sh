#!/usr/bin/env bash
# An exported Rust allocator or std function can make Ladybird allocate a
# buffer in one heap and release it in another. Check the actual linked ELF.
set -euo pipefail
readelf -lW "$1" | grep '/lib/ld-musl-aarch64.so.1'
if readelf -dW "$1" | grep -E 'NEEDED' | grep -Ev '\[(libgcc_s\.so\.1|libc\.musl-aarch64\.so\.1)\]'; then
    echo "Only libc and libgcc may precede the first frame." >&2
    exit 1
fi
readelf -W --dyn-syms "$1" | grep -E 'UND[[:space:]]+dlopen$'
for lib in liblagom-ak.so.0 libmimalloc-secure.so.2; do
    relocations=$(readelf -rW "/workspace/build/stage/lib/$lib")
    if grep -Fq 'R_AARCH64_TLS_TPREL' <<< "$relocations"; then
        echo "Static TLS in $lib. Rebuild the Engine step before packaging VioletHue." >&2
        exit 1
    fi
done
echo "PASS: deferred engine dependencies and dynamic TLS"
readelf -W --dyn-syms "$1" | awk '
    $7 != "UND" && ($5 == "WEAK" || $5 == "GLOBAL") && $8 ~ /^(_R|_ZN|__rust)/ {
        if (!failures) print "Unexpected Rust export in VioletHue:", $8 > "/dev/stderr"
        failures++
    }
    END {
        if (failures) exit 1
        print "PASS: private Rust symbols"
    }
'
