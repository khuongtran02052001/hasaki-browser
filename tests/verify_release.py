"""Validate the ship target. Install tests/requirements-release.txt first."""
import argparse
import hashlib
import json
import pathlib
import re
import statistics as stats
import tomllib
import xml.etree.ElementTree as ET
import zipfile

import pefile

ROOT = pathlib.Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument('--target', default='x86_64-pc-windows-msvc', help='Rust target triple')
parser.add_argument('--zip', type=pathlib.Path, help='Also verify the packaged release')
args = parser.parse_args()
out = ROOT / 'target' / args.target / 'release'
version = tomllib.loads((ROOT / 'Cargo.toml').read_text(encoding='utf8'))['package']['version']
if not __debug__:
    raise SystemExit("Run verification without Python -O")


def resource(pe, kind, number):
    for entry in pe.DIRECTORY_ENTRY_RESOURCE.entries:
        if entry.id == kind:
            for item in entry.directory.entries:
                if item.id == number:
                    record = item.directory.entries[0].data.struct
                    return pe.get_data(record.OffsetToData, record.Size)
    raise AssertionError(f'Missing resource type {kind} id {number}')


def embedded(path, blob):
    # Windows Git may have converted line endings on checkout. Compare the
    # complete file with either newline style, but never rewrite dictionary data.
    data = path.read_bytes()
    if data in blob:
        return True
    if path.suffix not in ('.txt', '.json', '.js', ''):
        return False
    lf = data.replace(b'\\r\\n', b'\\n')
    return lf in blob or lf.replace(b'\\n', b'\\r\\n') in blob


def verify_exe(data):
    with pefile.PE(data=data, fast_load=True) as pe:
        assert pe.FILE_HEADER.Machine == 0x8664 and not pe.is_dll()
        assert pe.OPTIONAL_HEADER.Magic == 0x20B and pe.OPTIONAL_HEADER.Subsystem == 2
        pe.parse_data_directories(directories=[pefile.DIRECTORY_ENTRY['IMAGE_DIRECTORY_ENTRY_' + name]
                                              for name in ('IMPORT', 'DELAY_IMPORT', 'RESOURCE')])
        imports = list(pe.DIRECTORY_ENTRY_IMPORT) + getattr(pe, 'DIRECTORY_ENTRY_DELAY_IMPORT', [])
        dlls = {entry.dll.decode('ascii').lower() for entry in imports}
        forbidden = ('webview2loader.', 'vcruntime140', 'msvcp140', 'ucrtbase.',
                     'api-ms-win-crt-', 'libgcc_s_', 'libwinpthread')
        assert not any(d.startswith(forbidden) for d in dlls), sorted(dlls)
        assert any(imp.name == b'GdiplusStartup' for entry in imports
                   if entry.dll.lower() == b'gdiplus.dll' for imp in entry.imports)
        icons = resource(pe, 14, 1)  # RT_GROUP_ICON
        assert int.from_bytes(icons[4:6], 'little') == 7
        assert {icons[6 + 14 * i] or 256 for i in range(7)} == {16, 24, 32, 48, 64, 128, 256}
        version_info = resource(pe, 16, 1)  # RT_VERSION
        assert 'Hasaki Browser'.encode('utf-16le') in version_info
        assert version.encode('utf-16le') in version_info
        manifest = resource(pe, 24, 1)  # RT_MANIFEST
        root = ET.fromstring(manifest)
        identity = root.find('{urn:schemas-microsoft-com:asm.v1}assemblyIdentity')
        assert identity.get('version') == f'{version}.0' and identity.get('name') == 'Gio.Desktop'
        marker = f'<assemblyIdentity version="{version}.0" processorArchitecture="*" name="Gio.Desktop"'
        assert marker.encode() in manifest, 'Updater version marker missing'
        assert root.find('{urn:schemas-microsoft-com:asm.v1}description').text == f'Hasaki Browser v{version}'
        dpi = root.find('.//{http://schemas.microsoft.com/SMI/2016/WindowsSettings}dpiAwareness')
        assert dpi.text.split(',')[0] == 'PerMonitorV2'
        notices = resource(pe, 10, 100)
        for path in [ROOT / 'LICENSE', *(ROOT / 'licenses').glob('*.txt')]:
            assert embedded(path, notices), path
    print('PASS x64 GUI, static CRT and loader, GdiplusStartup, icon, RT_MANIFEST, DPI, notices')
    print('gio.exe SHA-256:', hashlib.sha256(data).hexdigest())


gio = (out / 'gio.exe').read_bytes()
verify_exe(gio)
for unsafe_flag in ('msSmartScreenProtection', 'CalculateNativeWinOcclusion',
                    'disable-client-side-phishing-detection', 'ClientSidePhishingDetection',
                    '--autoplay-policy=no-user-gesture-required'):
    for encoding in ('utf-8', 'utf-16le'):
        assert unsafe_flag.encode(encoding) not in gio, f'Unsafe browser flag in gio.exe: {unsafe_flag}'
print('PASS SmartScreen, phishing protection, occlusion and autoplay guardrails')
if args.zip:
    with zipfile.ZipFile(args.zip) as archive:
        assert archive.namelist() == ['gio.exe']
        assert archive.getinfo('gio.exe').file_size == len(gio) <= 64 * 1024 * 1024
        assert archive.read('gio.exe') == gio
    assert args.zip.stat().st_size <= 48 * 1024 * 1024
    print('PASS one-file ZIP SHA-256:', hashlib.sha256(args.zip.read_bytes()).hexdigest())
repositories = set(re.findall(rb'khuongtran02052001/[A-Za-z0-9_.-]+', gio))
assert repositories == {b'khuongtran02052001/hasaki-browser'}, repositories
assert b'translate.google.com/?' not in gio
assert b'api.dictionary.cambridge.org' not in gio
assert b'Urban VPN cho Windows' in gio
for marker in ['api.github.com','khuongtran02052001/hasaki-browser','--gio-apply-update','Kiểm tra cập nhật Hasaki','Cài đặt và mở lại']:
    assert marker.encode('utf-8') in gio, marker
print('PASS update entry points, repository and embedded version', version)
assert 'Đóng cửa sổ'.encode() in gio
files=[p for p in (ROOT/'extension'/'translate').rglob('*') if p.is_file()]
for path in files:
    assert embedded(path, gio), path
print('PASS embedded all',len(files),'translation assets including the current manifest and JS')
runner = out / 'do-ram-20-tab.exe'
if runner.is_file():
    assert (ROOT / 'tests/benchmark.html').read_bytes() in runner.read_bytes()
    print('PASS separate developer benchmark page')
observations=json.loads((ROOT/'logs/measure20.json').read_text())
assert len(observations)==10 and sum(r['ready'] for r in observations)==200
assert len({r['url'] for r in observations})==1
for n in range(1,6):
    assert {r['live'] for r in observations if r['pair']==n}=={20,3}
for r in observations:
    assert len(r['all_PSS_MiB'])==len(r['settled_PSS_MiB'])==7
med=[stats.median(stats.median(r['settled_PSS_MiB']) for r in observations if r['live']==k) for k in [20,3]]
print('PASS Linux simulation only, 200 pages, five pairs. Medians',med,'MiB')
