"""Build an ad-hoc or Developer ID signed, independently checkable macOS bundle for one CPU."""
import argparse
import hashlib
import os
import plistlib
import shutil
import subprocess
import tempfile
import tomllib
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
VERSION = tomllib.loads((ROOT / 'Cargo.toml').read_text())['package']['version']
APP = 'Hasaki Browser.app'
CONTENTS = ['Info.plist', 'MacOS/hasaki', 'Resources/Hasaki.icns', '_CodeSignature/CodeResources']


def verify(app, arch):
    info = plistlib.loads((app / 'Contents/Info.plist').read_bytes())
    assert info['CFBundleIdentifier'] == 'com.hasaki.browser'
    assert info['CFBundleShortVersionString'] == VERSION and info['CFBundleExecutable'] == 'hasaki'
    exe = app / 'Contents/MacOS/hasaki'
    assert os.access(exe, os.X_OK)
    assert subprocess.check_output(['lipo', '-archs', exe], text=True).strip() == arch
    assert b'WebKit.framework' in subprocess.check_output(['otool', '-L', exe])
    assert (app / 'Contents/Resources/Hasaki.icns').read_bytes() == (ROOT / 'assets/Hasaki.icns').read_bytes()
    subprocess.run(['codesign', '--verify', '--strict', app], check=True)
    subprocess.run(['plutil', '-lint', app / 'Contents/Info.plist'], check=True)


def build(arch):
    target = ('aarch64' if arch == 'arm64' else arch) + '-apple-darwin'
    out = ROOT / 'dist'
    out.mkdir(exist_ok=True)
    package = out / f'Hasaki-{VERSION}-macOS-{arch}.zip'
    with tempfile.TemporaryDirectory() as tmp:
        app = Path(tmp) / APP
        contents = app / 'Contents'
        (contents / 'MacOS').mkdir(parents=True)
        (contents / 'Resources').mkdir()
        shutil.copy2(ROOT / 'target' / target / 'release/gio', contents / 'MacOS/hasaki')
        shutil.copyfile(ROOT / 'assets/Hasaki.icns', contents / 'Resources/Hasaki.icns')
        info = dict(CFBundleName='Hasaki Browser', CFBundleDisplayName='Hasaki Browser',
                    CFBundleExecutable='hasaki', CFBundleIdentifier='com.hasaki.browser',
                    CFBundleVersion=VERSION, CFBundleShortVersionString=VERSION,
                    CFBundlePackageType='APPL', CFBundleIconFile='Hasaki.icns',
                    LSMinimumSystemVersion='14.0', NSHighResolutionCapable=True)
        (contents / 'Info.plist').write_bytes(plistlib.dumps(info))
        identity = os.environ.get("APPLE_SIGN_IDENTITY", "").strip()
        args = ["codesign", "--force", "--sign", identity or "-"]
        if identity:
            args += ["--timestamp", "--options", "runtime"]
        subprocess.run([*args, app], check=True)
        verify(app, arch)
        if identity:
            submission = Path(tmp) / "notarize.zip"
            subprocess.run(["ditto", "-c", "-k", "--keepParent", app, submission], check=True)
            profile = os.environ.get("APPLE_NOTARY_PROFILE", "hasaki-notary")
            subprocess.run(["xcrun", "notarytool", "submit", submission,
                            "--keychain-profile", profile, "--wait"], check=True)
            subprocess.run(["xcrun", "stapler", "staple", app], check=True)
            subprocess.run(["xcrun", "stapler", "validate", app], check=True)
        parts = CONTENTS.copy()
        if (contents / "CodeResources").is_file():
            parts.append("CodeResources")
        with zipfile.ZipFile(package, 'w', zipfile.ZIP_DEFLATED) as z:
            for rel in parts:
                z.write(contents / rel, f'{APP}/Contents/{rel}')
        with zipfile.ZipFile(package) as z:
            assert z.testzip() is None and len(z.infolist()) == len(parts)
        shutil.rmtree(app)
        subprocess.run(['unzip', '-q', package, '-d', tmp], check=True)
        verify(app, arch)
        if identity:
            subprocess.run(["xcrun", "stapler", "validate", app], check=True)
        assert package.stat().st_size < 48 * 1024 * 1024
        digest = hashlib.sha256(package.read_bytes()).hexdigest()
        assert digest == subprocess.check_output(['shasum', '-a', '256', package], text=True).split()[0]
        print(f'SHA-256 ({package.name}): {digest}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('arch', choices=['arm64', 'x86_64'])
    build(parser.parse_args().arch)
