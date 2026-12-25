"""Compile a pinned, conservative subset of EasyList and EasyPrivacy for offline builds."""

import argparse
import re
from pathlib import Path
from urllib.request import urlopen

REVISION = "2657c4c8684708005658518270308e3f2709cbdc"
OUT = Path(__file__).resolve().parents[1] / "engine/filters.txt"
LISTS = [
    "easylist/easylist_adservers",
    "easyprivacy/easyprivacy_trackingservers_general",
    "easyprivacy/easyprivacy_trackingservers",
]
EXCEPTIONS = ["easylist/easylist_allowlist", "easyprivacy/easyprivacy_allowlist"]
DOMAIN = r"[a-z0-9](?:[a-z0-9-]*[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]*[a-z0-9])?)+"
RULE = re.compile(r"\|\|(" + DOMAIN + r")\^(\$document)?")
EXCEPT = re.compile(r"@@\|\|(" + DOMAIN + r")(?=[/:^$])")


def parse(sources):
    # Never turn a path, wildcard, popup or third-party rule into a blanket block.
    # Omit domains with host-anchored exceptions we can't express in this index.
    exempt = set()
    for name in EXCEPTIONS:
        for line in sources[name].splitlines():
            if m := EXCEPT.match(line):
                host = m[1]
                while "." in host:
                    exempt.add(host)
                    host = host.partition(".")[2]
    ads, docs, trackers = set(), set(), set()
    for name in LISTS:
        for line in sources[name].splitlines():
            m = RULE.fullmatch(line)
            if not m or m[1] in exempt or m[1].rsplit(".", 1)[1].isdigit():
                continue
            if name.startswith("easyprivacy/"):
                if not m[2]:
                    trackers.add(m[1])
            elif m[2]:
                docs.add(m[1])
            else:
                ads.add(m[1])
    return {"a": ads, "d": docs - ads, "t": trackers - ads}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--source", type=Path, help="Local checkout at the pinned revision"
    )
    args = parser.parse_args()
    sources = {}
    for name in LISTS + EXCEPTIONS:
        if args.source:
            raw = (args.source / (name + ".txt")).read_bytes()
        else:
            url = f"https://raw.githubusercontent.com/easylist/easylist/{REVISION}/{name}.txt"
            with urlopen(url, timeout=30) as response:
                raw = response.read(4_000_000)
        if not 100 < len(raw) < 4_000_000:
            raise ValueError(f"Unexpected list size for {name}")
        sources[name] = raw.decode("utf-8-sig")
    groups = parse(sources)
    if len(groups["a"]) < 30000 or len(groups["t"]) < 300:
        raise ValueError("Review upstream list format before updating")
    lines = [
        "# Adapted from The EasyList authors (https://easylist.to/), CC BY-SA 3.0",
        "# https://creativecommons.org/licenses/by-sa/3.0/",
        f"# https://github.com/easylist/easylist/tree/{REVISION}",
        "# tools/filter_lists.py selects bare domains. a ads, d documents only, t trackers.",
    ]
    for key, hosts in groups.items():
        lines.extend(f"{key} {host}" for host in sorted(hosts))
        print(key, len(hosts))
    OUT.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
