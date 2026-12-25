#!/usr/bin/env bash
# Link the Windows-built Rust client against the same dynamic musl ABI as
# the engine. These files are host-side linker inputs only.
set -euo pipefail
mkdir -p /result/link
cd /result/link
cp -L /usr/lib/{Scrt1.o,crti.o,crtn.o,libm.a,libpthread.a,librt.a,libdl.a,libutil.a} .
cp -L /lib/libc.musl-aarch64.so.1 libc.so
cp -L /usr/lib/libgcc_s.so.1 libgcc_s.so
cp "$(cc -print-libgcc-file-name)" libgcc.a
