"""Prepare an isolated, reproducible checkout of the VioletOS browser and SDK."""

import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parents[1]
SDK = HERE / "build/sdk"
SOURCE = "https://github.com/Immortal-Protocols/VioletOS.git"
REVISION = "f463ad0a553aa2a6525db57d155348500a086d3d"
PARSER = "c87319cd8b89404aff26d791fb6a2c8007fe1b65"


def run(*args):
    subprocess.run(args, cwd=HERE, check=True)


def git(*args):
    run("git", "-C", SDK, *args)


def verify(folder, revision):
    head = subprocess.check_output(
        ["git", "-C", folder, "rev-parse", "HEAD"], text=True
    ).strip()
    if head != revision:
        raise SystemExit(
            f"{folder} at {head}, expected {revision}. Use a fresh build directory."
        )


def main():
    if "--check-main" in sys.argv:
        upstream = subprocess.check_output(
            ["git", "ls-remote", "--exit-code", SOURCE, "refs/heads/main"], text=True
        ).split()[0]
        if upstream != REVISION:
            raise SystemExit(f"VioletOS main is {upstream}, SDK pin is {REVISION}")
        print(f"VioletOS main matches {REVISION}")
        return
    if not (SDK / ".git").is_dir():
        SDK.mkdir(parents=True, exist_ok=True)
        git("init", "-q")
        git("remote", "add", "origin", SOURCE)
    # Fetch again if an earlier connection failed before the checkout. Keep
    # an existing HEAD intact so verify() can flag a different SDK revision.
    if subprocess.run(
        ["git", "-C", SDK, "rev-parse", "--quiet", "--verify", "HEAD"],
        stdout=subprocess.DEVNULL,
        check=False,
    ).returncode:
        git("sparse-checkout", "init", "--cone")
        git(
            "sparse-checkout",
            "set",
            "apps/open/ladybird",
            "apps/lib/violet",
            "tools",
            "targets/moto-g-pure",
        )
        git("fetch", "--depth", "1", "--filter=blob:none", "origin", REVISION)
        git("checkout", "--detach", REVISION)
    elif "--update-sdk" in sys.argv:

        def read(*args):
            return subprocess.check_output(["git", "-C", SDK, *args], text=True).strip()

        if (
            read("status", "--porcelain")
            or read("remote", "get-url", "origin") != SOURCE
        ):
            raise SystemExit("Expected a clean SDK checkout from VioletOS")
        if read("rev-parse", "HEAD") != REVISION:
            git("fetch", "--depth", "1", "--filter=blob:none", "origin", REVISION)
            git("checkout", "--detach", REVISION)
    verify(SDK, REVISION)
    if not (SDK / "targets/moto-g-pure/credential.rs").is_file():
        git("sparse-checkout", "add", "targets/moto-g-pure")
    if "--full" in sys.argv:
        if not (SDK / "runtime/open/bundle.rs").is_file():
            git("sparse-checkout", "add", "runtime/open")
        port = HERE / "build/port"
        remote = "https://github.com/nskpaun/violet-ladybird.git"
        revision = "87027179b20eb77ca7313b6fac64d8f5db18805b"
        if not (port / ".git").is_dir():
            run("git", "init", "-q", port)
            run("git", "-C", port, "remote", "add", "origin", remote)
        if subprocess.run(
            ["git", "-C", port, "rev-parse", "--quiet", "--verify", "HEAD"],
            stdout=subprocess.DEVNULL,
            check=False,
        ).returncode:
            run("git", "-C", port, "fetch", "--depth", "1", remote, revision)
            run("git", "-C", port, "checkout", "--detach", revision)
        verify(port, revision)
        if subprocess.check_output(["git", "-C", port, "status", "--porcelain"]):
            raise SystemExit("Expected a clean Ladybird port checkout")
    parser = SDK / "build/ladybird"
    if (parser / ".git").exists():
        verify(parser, PARSER)
    run(sys.executable, SDK / "tools/fetch_ladybird.py")
    verify(parser, PARSER)
    tools = HERE / "build/toolchain"
    if os.name == "nt" and not (tools / "ziglang/zig.exe").is_file():
        run(
            sys.executable, "-m", "pip", "install", "--target", tools, "ziglang==0.14.1"
        )
    if "--media" in sys.argv:
        run(sys.executable, HERE / "tools/media.py")
    print(f"VioletOS {REVISION[:12]} / Ladybird {PARSER[:12]} ready")


if __name__ == "__main__":
    main()
