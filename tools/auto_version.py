"""Prepare the browser version for one trusted push to main, before the MSVC job."""
import os
from pathlib import Path
import re
import subprocess
import tomllib

MANIFEST = "Cargo.toml"
LOCK = "Cargo.lock"
SCOPE = (".",)


def parse(value):
    if not re.fullmatch(r"(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)", value):
        raise ValueError(f"Invalid release version {value!r}")
    parts = tuple(map(int, value.split(".")))
    if max(parts) > 65535:
        raise ValueError("Windows manifest component exceeds 65535")
    return parts


def planned(previous, current):
    before, now = parse(previous), parse(current)
    if now < before:
        raise ValueError(f"Refusing version regression from {previous} to {current}")
    if now > before:
        return current
    major, minor, patch = now
    value = f"{major}.{minor}.{patch + 1}"
    parse(value)
    return value


def version(raw, lock=False):
    doc = tomllib.loads(raw.decode("utf-8"))
    packages = doc["package"] if lock else [doc["package"]]
    (gio,) = [p for p in packages if p["name"] == "gio" and "source" not in p]
    return gio["version"]


def rewrite(raw, old, new, lock=False):
    """Change exactly one local package line, retaining comments and CRLF."""
    result = []
    package = False
    for line in raw.splitlines(keepends=True):
        text = line.strip()
        if text.startswith(b"["):
            package = text == b"[package]" and not lock
        if lock and text == b'name = "gio"':
            package = True
        if package and re.fullmatch(rb'version\s*=\s*"' + re.escape(old.encode()) + rb'"(?:\s*#.*)?', text):
            line = line.replace(old.encode(), new.encode(), 1)
            package = False
        result.append(line)
    data = b"".join(result)
    if version(data, lock) != new:
        raise ValueError("Could not synchronize the gio package")
    return data


def git(*args):
    return subprocess.check_output(["git", *args])


def same(*refs):
    result = subprocess.run(["git", "diff", "--quiet", *refs, "--", *SCOPE], check=False)
    if result.returncode not in (0, 1):
        result.check_returncode()
    return result.returncode == 0


def prepare(before, source):
    # Checkout pins the triggering commit. A push may span several commits.
    if not re.fullmatch("[0-9a-f]{40}", before) or before == "0" * 40:
        raise ValueError("Expected the previous main revision")
    if git("rev-parse", "HEAD").decode().strip() != source:
        raise ValueError("Checkout does not match the triggering push")
    if subprocess.run(["git", "cat-file", "-e", before], check=False).returncode:
        git("fetch", "--no-tags", "--depth=1", "origin", before)
    previous = version(git("show", f"{before}:{MANIFEST}"))
    manifest, lockfile = Path(MANIFEST), Path(LOCK)
    raw, locked = manifest.read_bytes(), lockfile.read_bytes()
    current, pinned = version(raw), version(locked, True)
    target = planned(previous, current)
    if pinned not in (previous, current, target):
        raise ValueError("Unexpected gio version in Cargo.lock")
    print(f"Hasaki {previous} -> {target}", flush=True)
    updates = {
        manifest: rewrite(raw, current, target),
        lockfile: rewrite(locked, pinned, target, True),
    }
    for path, payload in updates.items():
        if path.read_bytes() != payload:
            path.write_bytes(payload)

    # A rerun sees the existing bump. Never write over newer browser changes.
    git("add", "--", MANIFEST, LOCK)
    git("fetch", "--no-tags", "--depth=2", "origin", "refs/heads/main")
    tip = git("rev-parse", "FETCH_HEAD").decode().strip()
    if same("--cached", tip):
        return tip
    if not same(source, tip):
        raise RuntimeError("A newer Hasaki change reached main. Refusing a stale release.")
    if source != tip:
        # An unrelated tool advanced main while this job was queued.
        git("switch", "--detach", tip)
    git("-c", "user.name=github-actions[bot]",
        "-c", "user.email=41898282+github-actions[bot]@users.noreply.github.com",
        "commit", "-m", f"browser: bump Hasaki to {target} [skip ci]", "--", MANIFEST, LOCK)
    git("push", "origin", "HEAD:refs/heads/main")
    return git("rev-parse", "HEAD").decode().strip()


if __name__ == "__main__":
    if os.environ["GITHUB_EVENT_NAME"] != "push" or os.environ["GITHUB_REF"] != "refs/heads/main":
        raise SystemExit("Auto-version is only valid on a push to main")
    revision = prepare(os.environ["BEFORE_SHA"], os.environ["GITHUB_SHA"])
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
        print(f"revision={revision}", file=output)
