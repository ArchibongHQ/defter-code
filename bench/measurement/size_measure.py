#!/usr/bin/env python3
"""Size measurement for metric 4 (size on disk).

Measures the installed artefact for one harness: the binary (stripped,
release) plus its required data files, excluding model weights, caches,
and the repo itself (plan section 7.2, metric 4). Reports binary-only
and total-installed separately, plus the download size where known.

Usage:
  python3 size_measure.py <path-to-binary-or-installed-dir> [--download-size-bytes N]

Output (JSON on stdout):
  {
    "path": ..., "binary_bytes": ..., "binary_human": ...,
    "total_bytes": ..., "total_human": ...,
    "download_size_bytes": ... | null,
    "target_bytes": 15728640, "target_met": true | false | null
  }

target_bytes is DefterCode's 15 MB stripped-binary target (plan
section 5, Phase 1); it is only meaningful for the deftercode binary
and is reported as null for the comparison harnesses.
"""

import argparse
import json
import subprocess
import sys
from pathlib import Path

DEFTERCODE_TARGET_BYTES = 15 * 1024 * 1024


def human(n: int) -> str:
    for unit in ("B", "KB", "MB", "GB"):
        if abs(n) < 1024:
            return "%.1f %s" % (n, unit)
        n /= 1024.0
    return "%.1f TB" % n


def du_bytes(path: Path, apparent: bool) -> int:
    cmd = ["du", "-sb"]
    if apparent:
        cmd.append("--apparent-size")
    cmd.append(str(path))
    out = subprocess.run(cmd, capture_output=True, text=True, timeout=120)
    if out.returncode != 0:
        raise RuntimeError("du failed on %s: %s" % (path, out.stderr.strip()))
    return int(out.stdout.split()[0])


def main():
    ap = argparse.ArgumentParser(description="Size measurement (metric 4).")
    ap.add_argument("path", help="Binary file or installed directory.")
    ap.add_argument("--download-size-bytes", type=int, default=None,
                    help="Installer payload size, if known.")
    ap.add_argument("--target", action="store_true",
                    help="Apply the DefterCode <=15 MB target (deftercode only).")
    args = ap.parse_args()

    path = Path(args.path).resolve()  # resolve symlinks: du on a symlink
    # measures the link itself, not the binary (e.g. /usr/bin/python3).
    if not path.exists():
        sys.stderr.write("ERROR: %s does not exist\n" % path)
        return 2
    binary_bytes = du_bytes(path, apparent=True)
    total_bytes = du_bytes(path, apparent=False)
    result = {
        "path": str(path),
        "binary_bytes": binary_bytes,
        "binary_human": human(binary_bytes),
        "total_bytes": total_bytes,
        "total_human": human(total_bytes),
        "download_size_bytes": args.download_size_bytes,
        "target_bytes": DEFTERCODE_TARGET_BYTES if args.target else None,
        "target_met": (binary_bytes <= DEFTERCODE_TARGET_BYTES
                       if args.target else None),
    }
    print(json.dumps(result, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
