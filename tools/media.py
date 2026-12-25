"""Prepare optional ARM64-only video libraries without modifying the SDK."""

import hashlib
import subprocess
from pathlib import Path
from urllib.request import urlopen

APP = Path(__file__).resolve().parents[1]
OUT = APP / "build/media"
FILES = {
    "ffmpeg.tar.xz": (
        "https://ffmpeg.org/releases/ffmpeg-8.1.4.tar.xz",
        "8155bdaf6640bfcec206d543a152832d1737a225eb64edf7d9e4f912f0f04bac",
    ),
    "zig.whl": (
        "https://files.pythonhosted.org/packages/9d/ef/494f128ea7ec3345850bbd75d2cb7b987006fb5601c37543e8fa83e5e3d4/ziglang-0.14.1-py3-none-manylinux_2_12_x86_64.manylinux2010_x86_64.musllinux_1_1_x86_64.whl",
        "6eb9d4d759b292c83810dbee2e9e8e3fbfbf01d864e6e9811bae711fd74e1c2f",
    ),
}


def shim():
    """Keep the SDK byte-for-byte intact and fail on a changed decoder contract."""
    source = (APP / "build/sdk/apps/open/ladybird/src/ffshim.c").read_text(
        encoding="utf-8"
    )
    edits = {
        "s->fmt->pb = s->avio;": """s->fmt->max_streams = 16;
    s->fmt->max_index_size = 1048576;
    s->fmt->pb = s->avio;""",
        "if (avformat_find_stream_info(s->fmt, NULL) < 0) goto fail;": """if (s->fmt->nb_streams > 16) goto fail;
    AVDictionary *opts[16] = {0};
    for (unsigned i = 0; i < s->fmt->nb_streams; ++i) {
        av_dict_set(&opts[i], "max_pixels", "983040", 0);
        av_dict_set(&opts[i], "threads", "1", 0);
    }
    int probe = avformat_find_stream_info(s->fmt, opts);
    for (int i = 0; i < 16; ++i) av_dict_free(&opts[i]);
    if (probe < 0) goto fail;""",
        "s->v_ctx->skip_loop_filter = AVDISCARD_ALL;": """s->v_ctx->max_pixels = 983040;
                    s->v_ctx->skip_loop_filter = AVDISCARD_ALL;""",
        "if (s->v_idx < 0 && s->a_idx < 0) goto fail;": "if (s->v_idx < 0) goto fail;",
        "int sw = s->frame->width;": """if (s->frame->format != AV_PIX_FMT_YUV420P &&
                    s->frame->format != AV_PIX_FMT_YUVJ420P) return -2;
                int sw = s->frame->width;""",
        "int need_samples = max_out * 2;": """if (max_out <= 0 || max_out > 16384) return -2;
                int need_samples = max_out * 2;""",
    }
    for old, new in edits.items():
        if source.count(old) != 1:
            raise ValueError(f"Unexpected SDK shim near {old}")
        source = source.replace(old, new)
    (OUT / "ffshim.c").write_text(source, encoding="utf-8", newline="\n")


def build(replacement=None):
    OUT.mkdir(exist_ok=True, parents=True)
    shim()
    for filename, (url, sha) in FILES.items():
        if replacement and filename == "ffmpeg.tar.xz":
            continue
        path = OUT / filename
        if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != sha:
            with urlopen(url, timeout=120) as response:
                data = response.read(120_000_000)
            if hashlib.sha256(data).hexdigest() != sha:
                raise ValueError(f"Unexpected archive for {filename}")
            path.write_bytes(data)
    source = replacement or OUT / "ffmpeg.tar.xz"
    if not source.is_file():
        raise FileNotFoundError(source)
    subprocess.run(
        [
            "docker",
            "run",
            "--rm",
            "--network",
            "none",
            "--cpus=8",
            "--memory=8g",
            "-v",
            f"{OUT}:/media",
            "-v",
            f"{source.resolve()}:/ffmpeg.tar.xz:ro",
            "-v",
            f"{APP}/tools/media.sh:/build-media.sh:ro",
            "mirror.gcr.io/library/rust:1.95-bookworm",
            "sh",
            "/build-media.sh",
        ],
        check=True,
    )


if __name__ == "__main__":
    build()
