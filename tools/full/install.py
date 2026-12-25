"""Install the full build into a verified loader-enabled Windows test guest."""

import argparse
import re
import sys
import time
from pathlib import Path
from types import SimpleNamespace

APP = Path(__file__).resolve().parents[2]
ROOT = APP.parents[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "identity", help="guest ID from python -m vdev.mainline build --loader"
    )
    identity = parser.parse_args().identity
    if not re.fullmatch("[a-f0-9]{64}", identity):
        parser.error("Expected a custom guest ID")
    sys.path.insert(0, str(ROOT))
    from vdev import mainline
    from vdev.config import CACHE, HOST, LOCAL, QEMU
    from vdev.transport import Channel

    sys.path.insert(0, str(HOST))
    import emulator as host
    from emulator_push import WINDOW, push_memory

    host.CACHE = CACHE
    bundle = LOCAL / "guests" / identity
    state = LOCAL / "profiles" / identity
    args = SimpleNamespace(qemu=None, bundle=bundle, state=state)
    if host.resolve_launch(args) != (QEMU, bundle, state, identity):
        raise SystemExit("Guest identity changed")
    if b"lib/ld-musl-aarch64.so.1\0" not in (bundle / "image/initfs.cpio").read_bytes():
        raise SystemExit("Build a guest with the musl loader first")
    package = APP / "build/violethue.vbdl"
    if package.stat().st_size > 512 << 20:
        raise SystemExit("Bundle exceeds the emulator app area")
    data = package.read_bytes()
    if not data.startswith(b"VBDL1\0\0\0") or b"bin/violethue" not in data[:4096]:
        raise SystemExit("Build VioletHue first")

    state.mkdir(parents=True, exist_ok=True)
    with host.StateLock(state):
        host.bind_profile(state, identity)
        pending = state / "studio-pending"
        if not (state / "emulator.disk").exists():
            pending.touch()
        if hasattr(mainline, "launch"):
            guest = mainline.launch(host, QEMU, bundle, state)
        else:
            # Workspaces predating handset profiles support standard guests.
            guest = host.Emulator(QEMU, bundle, state)
        try:
            guest.wait_frame()
            if pending.exists():
                host.apply_studio_preferences(guest, timeout=120)
                pending.unlink()
            link = Channel(guest)
            deadline = time.monotonic() + 120
            while time.monotonic() < deadline:
                if guest.keyboard.ready():
                    status = link.command(2)
                    if status.get("locked"):
                        raise SystemExit("Unlock this profile in the viewer first")
                    if status.get("fg") and status.get("presents"):
                        break
                time.sleep(0.25)
            else:
                raise TimeoutError("VioletOS did not reach Home")
            mailbox = host.MemoryWindow(guest.ram, host.RAM_BASE + WINDOW, 0x11000)
            previous = 0

            def progress(sent, total):
                nonlocal previous
                percent = 10 * (10 * sent // total)
                if percent > previous:
                    print(f"{percent}%", flush=True)
                    previous = percent

            if not push_memory(
                mailbox, "bundle/violethue\tVioletHue", data, progress=progress
            ):
                raise SystemExit(
                    "VioletOS refused the bundle. Check free space for a staged update."
                )
            print(f"Installed VioletHue ({len(data):,} bytes) on {identity}")
        finally:
            guest.close()


if __name__ == "__main__":
    main()
