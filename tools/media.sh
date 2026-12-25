#!/bin/sh
set -eu
cd /tmp
python3 -m zipfile -e /media/zig.whl .
chmod +x ziglang/zig
mkdir src
tar -xJf /media/ffmpeg.tar.xz -C src --strip-components=1
cd src
export PATH="/tmp/ziglang:$PATH"
cat > /tmp/armcc <<'EOF'
#!/bin/sh
exec zig cc -target aarch64-linux-musl -mcpu=cortex_a53 -mno-outline-atomics "$@"
EOF
chmod +x /tmp/armcc
./configure --prefix=/tmp/out --target-os=linux --arch=aarch64 \
    --enable-cross-compile --cc=/tmp/armcc --as=/tmp/armcc --ld=/tmp/armcc \
    --ar="zig ar" --ranlib="zig ranlib" --nm=nm --enable-pic --enable-static \
    --disable-shared --disable-programs --disable-doc --disable-debug \
    --disable-everything --disable-autodetect --disable-network --disable-swscale \
    --disable-avdevice --disable-avfilter --disable-iconv \
    --enable-small --enable-neon --enable-pthreads --enable-swresample \
    --enable-demuxer=mov --enable-parser=h264,aac --enable-decoder=h264,aac \
    --extra-cflags="-fno-sanitize=all -ffunction-sections -fdata-sections" \
    || { tail -50 ffbuild/config.log; exit 1; }
make -j8 install-libs install-headers
/tmp/armcc -O3 -fPIC -ffunction-sections -fdata-sections -fno-sanitize=all -D_GNU_SOURCE -I/tmp/out/include -c /media/ffshim.c -o /tmp/ffshim.o
zig ar rcs /tmp/out/lib/libffshim.a /tmp/ffshim.o
cp /tmp/out/lib/*.a /media/
cp COPYING.LGPLv2.1 /media/
