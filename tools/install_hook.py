#!/usr/bin/env python3
"""Opt-in local pre-push check. Never publish a release before a push succeeds."""
import stat
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
HOOK_SCRIPT = """#!/usr/bin/env bash
# Hasaki local pre-push check
set -euo pipefail
[[ "${HASAKI_SKIP_RELEASE:-0}" == "1" ]] && exit 0
cd "$(git rev-parse --show-toplevel)"
while read -r local_ref local_sha remote_ref remote_sha; do
  [[ "$remote_ref" == "refs/heads/main" && ! "$local_sha" =~ ^0+$ ]] || continue
  [[ "$local_sha" == "$(git rev-parse HEAD)" ]] || { echo "Check out the commit first"; exit 1; }
  python=python
  for candidate in .venv/Scripts/python.exe .venv/bin/python python3; do
    if command -v "$candidate" >/dev/null; then python="$candidate"; break; fi
  done
  "$python" tools/release.py --dry-run </dev/null
done
"""


def main():
    hook = Path(subprocess.check_output(
        ["git", "rev-parse", "--path-format=absolute", "--git-path", "hooks/pre-push"],
        cwd=ROOT, text=True).strip())
    hook.parent.mkdir(parents=True, exist_ok=True)
    if hook.exists() and hook.read_bytes() != HOOK_SCRIPT.encode():
        raise SystemExit(f"Refusing to overwrite existing hook: {hook}")
    hook.write_bytes(HOOK_SCRIPT.encode())
    hook.chmod(hook.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    print(f"Installed local pre-push checks: {hook}")


if __name__ == "__main__":
    main()
