#!/usr/bin/env python3
"""Local automated build, verification, and GitHub Release publisher for Hasaki Browser.

Supports:
- macOS host: builds macOS (arm64 + x86_64) AND Windows x64 (via cargo-xwin + llvm-rc) by default
  (`--platform all`), or `--platform macos` / `--platform windows`.
- Windows host: builds Windows x64 natively (cargo + rc.exe + verify_release.py + smoke_standalone.py)
  by default (`--platform windows`).

Only publish a new tag on the canonical public repository after verifying its draft.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

BROWSER_DIR = Path(__file__).resolve().parents[1]
REPO_ROOT = BROWSER_DIR
TOOLS_DIR = BROWSER_DIR / "tools"
DIST_DIR = BROWSER_DIR / "dist"
RELEASE_REPO = "khuongtran02052001/hasaki-browser"
TOOLCHAIN = "1.91.1"
MACOS_MIN = "14.0"
IS_WINDOWS = os.name == "nt"
IS_MACOS = sys.platform == "darwin"

sys.path.insert(0, str(TOOLS_DIR))


def build_env() -> dict[str, str]:
    env = os.environ.copy()
    if IS_WINDOWS:
        extra_paths = [str(Path.home() / ".cargo" / "bin")]
        kits = Path(os.environ.get("ProgramFiles(x86)", r"C:\Program Files (x86)")) / "Windows Kits" / "10" / "bin"
        if kits.is_dir():
            rcs = sorted(kits.glob("*/x64/rc.exe"), reverse=True)
            if rcs:
                extra_paths.append(str(rcs[0].parent))
        env["RUSTUP_TOOLCHAIN"] = f"{TOOLCHAIN}-x86_64-pc-windows-msvc"
    else:
        extra_paths = [
            str(Path.home() / ".cargo" / "bin"),
            "/opt/homebrew/opt/rustup/bin",
            "/opt/homebrew/opt/llvm/bin",
            "/opt/homebrew/opt/lld/bin",
            "/usr/local/opt/llvm/bin",
            "/usr/local/opt/lld/bin",
            "/opt/homebrew/bin",
            "/usr/local/bin",
        ]
        env["RUSTUP_TOOLCHAIN"] = TOOLCHAIN
        env["MACOSX_DEPLOYMENT_TARGET"] = MACOS_MIN
        if "RC" not in env:
            for candidate in ("/opt/homebrew/opt/llvm/bin/llvm-rc", "/usr/local/opt/llvm/bin/llvm-rc"):
                if Path(candidate).is_file():
                    env["RC"] = candidate
                    break

    sep = os.pathsep
    existing = env.get("PATH", "")
    valid_extra = [p for p in extra_paths if Path(p).is_dir()]
    if valid_extra:
        env["PATH"] = sep.join(valid_extra) + (f"{sep}{existing}" if existing else "")
    env["PYTHONUTF8"] = "1"
    if env.get("RELEASES_TOKEN") and not env.get("GH_TOKEN"):
        env["GH_TOKEN"] = env["RELEASES_TOKEN"]
    return env


def venv_python() -> str:
    if IS_WINDOWS:
        candidate = BROWSER_DIR / ".venv" / "Scripts" / "python.exe"
    else:
        candidate = BROWSER_DIR / ".venv" / "bin" / "python"
    return str(candidate) if candidate.is_file() else sys.executable


def run(cmd: list[str], *, cwd: Path = BROWSER_DIR, env: dict[str, str], capture: bool = False) -> str:
    print(f"+ ({cwd.name}) {' '.join(cmd)}", flush=True)
    if capture:
        return subprocess.check_output(cmd, cwd=cwd, env=env, text=True)
    subprocess.run(cmd, cwd=cwd, env=env, check=True)
    return ""


def current_version() -> str:
    import tomllib
    import auto_version

    data = tomllib.loads((BROWSER_DIR / "Cargo.toml").read_text(encoding="utf-8"))
    ver = data["package"]["version"]
    auto_version.parse(ver)
    return ver


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def ensure_clean_git(env: dict[str, str]) -> None:
    dirty = run(["git", "status", "--porcelain"],
                cwd=REPO_ROOT, env=env, capture=True).strip()
    if dirty:
        raise SystemExit(f"Uncommitted changes:\n{dirty}")


def bump_patch_version(env: dict[str, str], *, commit: bool, push: bool) -> str:
    import auto_version

    ensure_clean_git(env)
    manifest = BROWSER_DIR / "Cargo.toml"
    lockfile = BROWSER_DIR / "Cargo.lock"
    raw, locked = manifest.read_bytes(), lockfile.read_bytes()
    cur = auto_version.version(raw)
    pinned = auto_version.version(locked, True)
    if cur != pinned:
        raise SystemExit("Version mismatch in Cargo.lock")
    major, minor, patch = auto_version.parse(cur)
    target = f"{major}.{minor}.{patch + 1}"
    auto_version.parse(target)
    print(f"Bumping Hasaki {cur} -> {target}", flush=True)
    manifest.write_bytes(auto_version.rewrite(raw, cur, target))
    lockfile.write_bytes(auto_version.rewrite(locked, pinned, target, True))
    if commit:
        run(["git", "add", "--", "Cargo.toml", "Cargo.lock"], cwd=REPO_ROOT, env=env)
        run(["git", "commit", "-m", f"browser: bump Hasaki to {target}"], cwd=REPO_ROOT, env=env)
        if push:
            push_env = env.copy()
            push_env["HASAKI_SKIP_RELEASE"] = "1"
            run(["git", "push", "origin", "HEAD:refs/heads/main"], cwd=REPO_ROOT, env=push_env)
    return target


def resolve_platform(choice: str) -> str:
    if choice == "auto":
        return "all" if IS_MACOS else "windows"
    if choice in ("all", "macos") and not IS_MACOS:
        raise SystemExit(f"--platform {choice} requires a macOS host (Apple SDK + codesign).")
    return choice


def check_preflight(env: dict[str, str], *, plat: str, need_gh: bool) -> None:
    required = ["cargo", "rustup"]
    if plat in ("all", "windows"):
        if IS_WINDOWS:
            required.append("rc.exe")
        elif not env.get("CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER"):
            required.extend(["cargo-xwin", "llvm-rc", "lld-link"])
    if need_gh:
        required.append("gh")
    missing = [tool for tool in required if not shutil.which(tool, path=env["PATH"])]
    if missing:
        raise SystemExit(f"Missing required tools in PATH: {', '.join(missing)}")


def run_checks(env: dict[str, str], py: str) -> None:
    if not IS_MACOS:
        host_target = "x86_64-pc-windows-msvc"
    else:
        host_arch = platform.machine()
        host_target = ("aarch64" if host_arch == "arm64" else host_arch) + "-apple-darwin"
    run([py, "-m", "unittest", "discover", "-s", "tests", "-p", "test_*.py"], env=env)
    run(["cargo", "fmt", "--all", "--", "--check"], env=env)
    run(["cargo", "test", "--locked", "--target", host_target], env=env)
    run(["cargo", "clippy", "--locked", "--target", host_target, "--all-targets", "--", "-D", "warnings"], env=env)


def render_cask(ver: str, arm: Path, intel: Path) -> str:
    # The checked-in cask must also work directly as a Homebrew tap.
    cask = (BROWSER_DIR / "Casks/hasaki-browser.rb").read_text(encoding="utf-8")
    for field, value in (("version", ver), ("sha256 arm:", sha256_file(arm)),
                         ("intel:", sha256_file(intel))):
        pattern = rf'^([ \t]*{re.escape(field)}[ \t]+")[^"]+"'
        cask, count = re.subn(pattern, rf'\g<1>{value}"', cask, flags=re.MULTILINE)
        if count != 1:
            raise SystemExit(f"Expected exactly one {field} field in Homebrew cask")
    return cask


def build_macos(env: dict[str, str], py: str, ver: str) -> list[Path]:
    outputs: list[Path] = []
    for arch, target in (("arm64", "aarch64-apple-darwin"), ("x86_64", "x86_64-apple-darwin")):
        run(["cargo", "build", "--release", "--locked", "--bin", "gio", "--target", target], env=env)
        run([py, "tools/macos.py", arch], env=env)
        pkg = DIST_DIR / f"Hasaki-{ver}-macOS-{arch}.zip"
        if not pkg.is_file():
            raise SystemExit(f"Expected macOS package missing: {pkg}")
        outputs.append(pkg)
    generated = DIST_DIR / "hasaki-browser.rb"
    generated.write_text(render_cask(ver, *outputs), encoding="utf-8")
    return [*outputs, generated]


def sync_cask(env: dict[str, str], ver: str, revision: str) -> str:
    """Keep the tap and the tag on the same checked, freshly packaged bytes."""
    ensure_clean_git(env)
    head = ["git", "rev-parse", "HEAD"]
    if run(head, env=env, capture=True).strip() != revision:
        raise SystemExit("HEAD changed during packaging")
    generated = (DIST_DIR / "hasaki-browser.rb").read_bytes()
    expected = render_cask(ver, DIST_DIR / f"Hasaki-{ver}-macOS-arm64.zip",
                           DIST_DIR / f"Hasaki-{ver}-macOS-x86_64.zip").encode("utf-8")
    if generated != expected:
        raise SystemExit("Generated cask differs from the packaged ZIPs")
    path = "Casks/hasaki-browser.rb"
    target = BROWSER_DIR / path
    if target.read_bytes() == generated:
        return revision
    target.write_bytes(generated)
    run(["git", "commit", "-m", f"release: pin Homebrew packages for Hasaki {ver}", "--", path], env=env)
    ensure_clean_git(env)
    revision = run(head, env=env, capture=True).strip()
    run(["git", "push", "origin", "HEAD:refs/heads/main"], env=dict(env, HASAKI_SKIP_RELEASE="1"))
    return revision


def sign_windows(exe: Path, env: dict[str, str]) -> None:
    pfx = env.get("HASAKI_WIN_SIGN_PFX")
    dlib = env.get("HASAKI_TRUSTED_SIGNING_DLIB")
    metadata = env.get("HASAKI_TRUSTED_SIGNING_METADATA")
    if not any((pfx, dlib, metadata)):
        print("Unsigned Windows build (no signing identity configured).")
        return
    if bool(dlib) != bool(metadata) or (pfx and dlib):
        raise SystemExit("Configure a PFX or both Trusted Signing variables, never both providers.")
    tool = env.get("HASAKI_SIGNTOOL", "signtool")
    stamp = env.get("HASAKI_TIMESTAMP_URL", "http://timestamp.acs.microsoft.com" if dlib
                    else "http://timestamp.digicert.com")
    cmd = [tool, "sign", "/fd", "SHA256", "/tr", stamp, "/td", "SHA256"]
    if pfx:
        cmd += ["/f", pfx]
        if env.get("HASAKI_WIN_SIGN_PASSWORD"):
            cmd += ["/p", env["HASAKI_WIN_SIGN_PASSWORD"]]
    else:
        cmd += ["/dlib", dlib, "/dmdf", metadata]
    # The normal command logger and CalledProcessError would include the password.
    if subprocess.run([*cmd, str(exe)], env=env, check=False).returncode:
        raise SystemExit("SignTool signing failed. Refusing to publish.")
    run([tool, "verify", "/pa", "/all", str(exe)], env=env)


def build_windows(env: dict[str, str], py: str, ver: str, *, skip_smoke: bool) -> list[Path]:
    win_env = env.copy()
    win_env["RUSTFLAGS"] = "-C target-feature=+crt-static"
    target = "x86_64-pc-windows-msvc"
    if IS_WINDOWS or env.get("CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER"):
        run(["cargo", "build", "--release", "--locked", "--target", target], env=win_env)
    else:
        run(["cargo", "xwin", "build", "--release", "--locked", "--target", target], env=win_env)

    sign_windows(BROWSER_DIR / "target" / target / "release" / "gio.exe", win_env)
    run([py, "tests/dictionary.py"], env=win_env)
    run([py, "tests/verify_release.py", "--target", target], env=win_env)
    if IS_WINDOWS and not skip_smoke:
        run([py, "tests/smoke_standalone.py"], env=win_env)
        run([py, "tests/smoke_sso.py"], env=win_env)

    DIST_DIR.mkdir(parents=True, exist_ok=True)
    win_zip = DIST_DIR / f"Gio-{ver}-Windows-x64.zip"
    alias_zip = DIST_DIR / f"Hasaki-{ver}-Windows-x64.zip"
    for p in (win_zip, alias_zip):
        if p.exists():
            p.unlink()
    run([py, "tools/checkpoint.py", "--windows-only", "--target", target, "--out", "dist"], env=win_env)
    run([py, "tests/verify_release.py", "--target", target, "--zip", str(win_zip)], env=win_env)
    with zipfile.ZipFile(win_zip) as zf:
        if zf.namelist() != ["gio.exe"]:
            raise SystemExit(f"Unexpected Windows ZIP layout: {zf.namelist()}")
    shutil.copy2(win_zip, alias_zip)
    return [win_zip, alias_zip]


def release_title(ver: str, plat: str) -> str:
    if plat == "windows":
        return f"Hasaki Browser {ver} · Windows x64"
    if plat == "macos":
        return f"Hasaki Browser {ver} · macOS"
    return f"Hasaki Browser {ver} · Windows x64 + macOS"


def checksum_assets(files: list[Path], env: dict[str, str]) -> list[Path]:
    if not files or len({p.name for p in files}) != len(files):
        raise SystemExit("Missing or duplicate packages")
    sums = DIST_DIR / "SHA256SUMS.txt"
    text = "".join(f"{sha256_file(p)}  {p.name}\n" for p in sorted(files))
    sums.write_bytes(text.encode("ascii"))
    signature = sums.with_suffix(".txt.sig")
    signature.unlink(missing_ok=True)
    mini, gpg = env.get("HASAKI_MINISIGN_KEY"), env.get("HASAKI_GPG_KEY")
    if mini and gpg:
        raise SystemExit("Select one checksum signer")
    if mini:
        run(["minisign", "-S", "-s", mini, "-m", str(sums), "-x", str(signature)], env=env)
    elif gpg:
        run(["gpg", "--local-user", gpg, "--output", str(signature), "--detach-sign", str(sums)], env=env)
        run(["gpg", "--verify", str(signature), str(sums)], env=env)
    if mini or gpg:
        if not signature.is_file() or not signature.stat().st_size:
            raise SystemExit("Missing checksum signature")
        return [*files, sums, signature]
    return [*files, sums]


def write_notes(ver: str, revision: str, plat: str, files: list[Path], env: dict[str,str]) -> Path:
    lines = [release_title(ver, plat), "", f"Source revision: {revision}", "",
             "Đối chiếu SHA256SUMS.txt trước khi cài. Chỉ sử dụng gói đúng hệ điều hành và kiến trúc."]
    highlights = BROWSER_DIR / "docs" / "releases" / f"{ver}.md"
    if highlights.is_file():
        lines.extend(["", highlights.read_text(encoding="utf-8").strip(), "", "### Cài đặt", ""])
    if plat in ("all", "windows"):
        lines.append("Windows x64 cần WebView2 Evergreen. Hai ZIP Windows chứa cùng gio.exe.")
        if env.get("HASAKI_WIN_SIGN_PFX") or env.get("HASAKI_TRUSTED_SIGNING_DLIB"):
            lines.append("gio.exe đã ký Authenticode và qua SignTool verify.")
        else:
            lines.append("EXE chưa ký số. Nếu SmartScreen cảnh báo lần đầu, chỉ khi đã xác minh "
                         "nguồn và SHA-256, chọn More info → Run anyway. Không tắt SmartScreen.")
            lines.append("Dự án OSS có thể kiểm tra điều kiện, chuẩn bị URL kho công khai, giấy phép "
                         "và quy trình build rồi [nộp đơn SignPath](https://signpath.org/apply).")
    if plat in ("all", "macos"):
        lines.append("macOS 14+ dùng WKWebView. Giải nén đúng kiến trúc vào /Applications.")
        if env.get("APPLE_SIGN_IDENTITY"):
            lines.append("Đã ký Developer ID, notarize và xác minh vé stapler.")
        else:
            lines.append('Chữ ký ad-hoc, chưa notarize. Chỉ sau khi xác minh nguồn và SHA-256, '
                         'nếu macOS chặn ứng dụng, có thể bỏ quarantine riêng cho bản đã kiểm tra '
                         'bằng `xattr -dr com.apple.quarantine "/Applications/Hasaki Browser.app"`.')
    lines.append("")
    for f in files:
        if f.suffix == ".zip":
            with zipfile.ZipFile(f) as zf:
                if zf.testzip() is not None:
                    raise SystemExit(f"Corrupt ZIP: {f}")
        if f.name == f"Gio-{ver}-Windows-x64.zip":
            lines.append(f"SHA-256: {sha256_file(f)}")
        lines.append(f"SHA-256 ({f.name}): {sha256_file(f)}")
    notes = DIST_DIR / f"notes-{ver}.md"
    notes.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return notes


def verify_uploaded_assets(release: dict, files: list[Path]) -> None:
    assets = release.get("assets", [])
    if sorted(a.get("name", "") for a in assets) != sorted(p.name for p in files):
        raise SystemExit("Unexpected, duplicate or missing assets")
    lines = release["body"].splitlines()
    for f in files:
        digest = sha256_file(f)
        asset = next(a for a in assets if a["name"] == f.name)
        if asset.get("state") != "uploaded" or asset.get("size") != f.stat().st_size:
            raise SystemExit(f"Incomplete upload or wrong size: {f.name}")
        if asset.get("digest") != f"sha256:{digest}":
            raise SystemExit(f"Digest mismatch: {f.name}")
        prefix = f"SHA-256 ({f.name}):"
        if [line for line in lines if line.strip().startswith(prefix)] != [f"{prefix} {digest}"]:
            raise SystemExit(f"Wrong or duplicate checksum in notes: {f.name}")


def github(env, endpoint):
    return json.loads(run(["gh", "api", f"repos/{RELEASE_REPO}{endpoint}"], env=env, capture=True))


def require_public(env):
    repo = github(env, "")
    if repo.get("visibility") != "public" or repo.get("full_name") != RELEASE_REPO:
        raise SystemExit(f"Refusing to publish outside public {RELEASE_REPO}")


def publish_release(env, ver, plat, files, notes, revision):
    tag = f"browser-v{ver}"
    require_public(env)
    if github(env, "/commits/main")["sha"] != revision:
        raise SystemExit("Release revision differs from main")
    if any(r["ref"] == f"refs/tags/{tag}" for r in github(env, f"/git/matching-refs/tags/{tag}")):
        raise SystemExit(f"Existing tag {tag}. Never replace published assets.")
    releases = run(["gh", "api", "--paginate", f"repos/{RELEASE_REPO}/releases?per_page=100",
                    "--jq", ".[].tag_name"], env=env, capture=True).splitlines()
    if tag in releases:
        raise SystemExit(f"Existing release or draft: {tag}")
    title = release_title(ver, plat)
    cmd = ["gh", "release", "create", tag, *map(str, files), "--repo", RELEASE_REPO,
           "--target", revision, "--draft", "--title", title, "--notes-file", str(notes)]
    if ver.startswith("0."):
        cmd.append("--prerelease")
    run(cmd, env=env)
    ids = [r["id"] for r in github(env, "/releases?per_page=100")
           if r["draft"] and r["tag_name"] == tag]
    if len(ids) != 1:
        raise SystemExit("Expected exactly one release draft")
    endpoint = f"/releases/{ids[0]}"
    draft = github(env, endpoint)
    if (draft.get("draft") is not True or draft["tag_name"] != tag or draft["name"] != title
            or draft["target_commitish"] != revision):
        raise SystemExit("Unexpected draft identity or source")
    verify_uploaded_assets(draft, files)
    require_public(env)
    if github(env, "/commits/main")["sha"] != revision:
        raise SystemExit("main changed during upload. Draft retained.")
    run(["gh", "api", "--method", "PATCH", f"repos/{RELEASE_REPO}{endpoint}",
         "-F", "draft=false", "--silent"], env=env)
    final = github(env, f"/releases/tags/{tag}")
    if (final["id"] != ids[0] or final["draft"] or final["prerelease"] != ver.startswith("0.")
            or final["name"] != title or github(env, f"/git/ref/tags/{tag}")["object"]["sha"] != revision):
        raise SystemExit("Published release metadata differs from verified draft")
    verify_uploaded_assets(final, files)
    print(f"PUBLISHED {final['html_url']}", flush=True)


def main() -> None:
    parser = argparse.ArgumentParser(description="Build, verify, and publish Hasaki Browser locally.")
    parser.add_argument("--platform", choices=["auto", "all", "windows", "macos"], default="auto",
                        help="Target platform(s). Default 'auto': 'all' on macOS, 'windows' on Windows.")
    parser.add_argument("--bump", action="store_true", help="Bump patch version in Cargo.toml & Cargo.lock and commit")
    parser.add_argument("--push", action="store_true", help="Push main after --bump (sets HASAKI_SKIP_RELEASE=1)")
    parser.add_argument("--publish", action="store_true", help="Publish verified assets to hasaki-browser")
    parser.add_argument("--dry-run", action="store_true", help="Build and verify without bumping or publishing")
    parser.add_argument("--skip-tests", action="store_true", help="Skip cargo fmt/test/clippy and Python unit tests")
    parser.add_argument("--skip-smoke", action="store_true", help="Skip Windows WebView2 smoke_standalone.py")
    args = parser.parse_args()

    if args.dry_run:
        args.bump = False
        args.push = False
        args.publish = False

    plat = resolve_platform(args.platform)
    env = build_env()
    py = venv_python()
    check_preflight(env, plat=plat, need_gh=args.publish)

    if args.publish and (args.skip_tests or args.skip_smoke or not __debug__ or env.get("PYTHONOPTIMIZE")):
        parser.error("Publication requires all checks and enabled Python assertions")
    if args.publish or args.push:
        ensure_clean_git(env)
        origin = run(["git","remote","get-url","--push","origin"],env=env,capture=True).strip()
        if origin.removesuffix(".git") not in (f"https://github.com/{RELEASE_REPO}", f"git@github.com:{RELEASE_REPO}"):
            raise SystemExit("Unexpected origin")
        if run(["git","branch","--show-current"],env=env,capture=True).strip() != "main":
            raise SystemExit("Publish from main")
    if args.push and not args.bump:
        parser.error("--push requires --bump")
    if args.bump:
        bump_patch_version(env, commit=True, push=args.push)

    ver = current_version()
    revision = run(["git", "rev-parse", "HEAD"], cwd=REPO_ROOT, env=env, capture=True).strip()
    if not re.fullmatch(r"[0-9a-f]{40}", revision):
        raise SystemExit(f"Invalid git revision: {revision!r}")

    print(f"=== Hasaki Browser {ver} ({revision[:10]}) · platform={plat} ===", flush=True)
    if not args.skip_tests:
        run_checks(env, py)

    files: list[Path] = []
    if plat in ("all", "windows"):
        files.extend(build_windows(env, py, ver, skip_smoke=args.skip_smoke))
    if plat in ("all", "macos"):
        files.extend(build_macos(env, py, ver))

    files = checksum_assets(files, env)
    if args.bump and args.push and args.publish and plat in ("all", "macos"):
        revision = sync_cask(env, ver, revision)
    notes = write_notes(ver, revision, plat, files, env)
    print(f"=== Verified {len(files)} packages; notes at {notes} ===", flush=True)

    if args.publish:
        publish_release(env, ver, plat, files, notes, revision)


if __name__ == "__main__":
    main()
