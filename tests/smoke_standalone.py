"""Windows smoke test. No external site, credentials or real user profile."""
import argparse
import json
import ctypes
from ctypes import wintypes
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile
from threading import Event, Thread
import time
import uuid

ROOT = Path(__file__).resolve().parents[1]
READY = Event()
ISOLATED = Event()
FORWARDED = Event()
TOKEN = uuid.uuid4().hex
ICONS = {'/default.png': Event(), '/admin.png': Event()}
# Use the same real PNG as the GDI+ decoding test, without an external request.
ico = (ROOT / 'assets' / 'hasaki.ico').read_bytes()
size, offset = struct.unpack_from('<II', ico, 14)
PNG = ico[offset:offset + size]
assert PNG.startswith(b'\x89PNG\r\n\x1a\n') and len(PNG) <= 128 * 1024


class Page(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path in ('/', '/admin'):
            script = '''
              if (!document.cookie.includes('gio_cookie=Default') && !localStorage.getItem('gio_test')) {
                document.cookie = "gio_cookie=Admin; path=/; SameSite=Lax";
                localStorage.setItem("gio_test","Admin");
                if (document.cookie.includes('gio_cookie=Admin')) fetch("/admin/TOKEN");
              }''' if self.path == '/admin' else '''
              document.cookie = "gio_cookie=Default; path=/; SameSite=Lax";
              localStorage.setItem("gio_test","Default");
              sessionStorage.setItem("dock_test", "eyJhbGciOiJub25lIn0.eyJleHAiOjEyM30.");
              fetch("/dock-sample").then(r => r.json()).then(data => console.log(data.dock));
              if (document.cookie.includes('gio_cookie=Default') && localStorage.getItem("gio_test") === "Default")
                requestAnimationFrame(()=>fetch("/TOKEN"));'''
            expected = 'false' if self.path == '/admin' else 'true'
            script = ('window.addEventListener("load",()=>{if ((document.documentElement.dataset.hasakiTest'
                      '==="active")===' + expected + '){' + script + '}});')
            icon = '/admin.png' if self.path == '/admin' else '/default.png'
            body = ('<!doctype html><title>Gio smoke</title>'
                    f'<link rel="icon" type="image/png" href="{icon}"><p>Ready</p><script>' +
                    script.replace('TOKEN', TOKEN) + '</script>').encode()
            self.send_response(200)
            self.send_header('Content-Type', 'text/html')
            self.send_header('Content-Length', str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        elif self.path == '/dock-sample':
            self.send_response(200)
            self.send_header('Content-Type', 'application/json')
            self.send_header('Cache-Control', 'no-store')
            self.end_headers()
            self.wfile.write(b'{"dock":"local response"}')
        elif self.path in ICONS:
            self.send_response(200)
            self.send_header('Content-Type', 'image/png')
            self.send_header('Content-Length', str(len(PNG)))
            self.send_header('Cache-Control', 'public, max-age=3600')
            self.end_headers()
            self.wfile.write(PNG)
            ICONS[self.path].set()
        elif self.path == '/favicon.ico':
            self.send_response(204)
            self.end_headers()
        elif self.path == '/open/' + TOKEN:
            self.send_response(200)
            self.send_header('Content-Type', 'text/html')
            self.end_headers()
            self.wfile.write(b'<title>Hasaki External Link</title>')
            if 'gio_cookie=Default' in self.headers.get('Cookie', ''):
                FORWARDED.set()
        elif self.path == '/admin/' + TOKEN:
            self.send_response(204)
            self.end_headers()
            ISOLATED.set()
        elif self.path == '/' + TOKEN:
            self.send_response(204)
            self.end_headers()
            READY.set()
        else:
            self.send_error(404)


def visible_window(pid):
    user = ctypes.windll.user32
    found = False

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def visit(handle, _):
        nonlocal found
        owner = wintypes.DWORD()
        hwnd = wintypes.HWND(handle)
        user.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and user.IsWindowVisible(hwnd) and not user.IsHungAppWindow(hwnd):
            rect = wintypes.RECT()
            user.GetClientRect(hwnd, ctypes.byref(rect))
            if rect.right > 500:
                found = handle
        return True

    user.EnumWindows(visit, 0)
    return found


def check_frame(hwnd):
    user = ctypes.windll.user32
    handle = wintypes.HWND(hwnd)
    scale = user.GetDpiForWindow(handle) / 96
    rect = wintypes.RECT()
    user.GetClientRect(handle, ctypes.byref(rect))
    for x, y, expected in [(91, 21, 1), (rect.right/scale - 164, 21, 2),
                           (rect.right/scale - 23, 20, 1), (1, 100, 10)]:
        pt = wintypes.POINT(round(x*scale), round(y*scale))
        user.ClientToScreen(handle, ctypes.byref(pt))
        packed = (pt.x & 65535) | ((pt.y & 65535) << 16)
        actual = user.SendMessageW(handle, 0x84, 0, packed)
        if actual != expected:
            raise RuntimeError(f'WM_NCHITTEST ({x}, {y}) returned {actual}, expected {expected}')
    print('PASS native tab, caption, window control and resize hit tests')


def child(main, name):
    user = ctypes.windll.user32
    user.FindWindowExW.restype = wintypes.HWND
    window = wintypes.HWND(user.FindWindowExW(main, None, name, None))
    if window and user.IsWindowVisible(window):
        rect = wintypes.RECT()
        user.GetWindowRect(window, ctypes.byref(rect))
        if rect.right - rect.left > 80:
            return window


def launch_from_first_tab(proc, url):
    # Messages go only to the private test process. No global keyboard hooks.
    user = ctypes.windll.user32
    deadline = time.monotonic() + 35
    while time.monotonic() < deadline and proc.poll() is None:
        main = wintypes.HWND(visible_window(proc.pid))
        if main and (edit := child(main, 'Edit')) and not child(main, 'WRY_WEBVIEW'):
            if not user.SendMessageW(edit, 0x0C, 0, ctypes.c_wchar_p(url)):  # WM_SETTEXT
                raise RuntimeError('Cannot enter local URL')
            user.PostMessageW(main, 6, 0, 0)  # WM_ACTIVATE, WA_INACTIVE
            user.PostMessageW(main, 6, 1, 0)  # WA_ACTIVE
            user.PostMessageW(edit, 0x100, 13, 1)  # VK_RETURN in the first tab
            return
        time.sleep(0.1)
    raise RuntimeError(f'First tab never became ready, exit={proc.poll()}')


def check_content(hwnd):
    user = ctypes.windll.user32
    main = wintypes.HWND(hwnd)
    scale = user.GetDpiForWindow(main) / 96
    origin = wintypes.POINT(0, 0)
    user.ClientToScreen(main, ctypes.byref(origin))
    web, edit = child(main, 'WRY_WEBVIEW'), child(main, 'Edit')
    content, address = wintypes.RECT(), wintypes.RECT()
    if not web or not edit:
        raise RuntimeError('Page or native edit not visible after first navigation')
    user.GetWindowRect(web, ctypes.byref(content))
    user.GetWindowRect(edit, ctypes.byref(address))
    if (abs((content.top - origin.y) / scale - 78) > 2
            or address.bottom > content.top or content.bottom <= content.top + 100):
        raise RuntimeError('The address field and web content bounds overlap or are stale')
    print('PASS first-tab navigation after simulated WM_ACTIVATE and visible WebView bounds')


def owned_window(hwnd, class_name, title=None) -> wintypes.HWND | None:
    """Return a typed handle ready to pass directly to user32."""
    user = ctypes.windll.user32
    user.GetWindow.restype = user.FindWindowExW.restype = wintypes.HWND
    item = wintypes.HWND()
    while True:
        item = wintypes.HWND(user.FindWindowExW(None, item, class_name, title))
        if not item:
            return None
        if user.GetWindow(item, 4) == hwnd and user.IsWindowVisible(item):  # GW_OWNER
            return item


def check_dev_dock(hwnd):
    """Drive the real keyboard path and native split buttons on the disposable frame."""
    user = ctypes.windll.user32
    main = wintypes.HWND(hwnd)
    user.FindWindowExW.restype = wintypes.HWND
    title = 'Hasaki Dev Dock'
    web = child(main, 'WRY_WEBVIEW')

    def bounds(handle):
        r = wintypes.RECT()
        if not handle or not user.GetWindowRect(handle, ctypes.byref(r)):
            raise RuntimeError('Missing window during Dev Dock test')
        return r.left, r.top, r.right, r.bottom

    original = bounds(web)

    def wait_for(side):
        deadline = time.monotonic() + 10
        while time.monotonic() < deadline:
            attached = wintypes.HWND(user.FindWindowExW(main, None, 'Static', title))
            detached = owned_window(hwnd, 'Static', title)
            content = bounds(web)
            if side == 'closed' and not attached and not detached and content == original:
                return
            if side == 'undock' and detached and not attached and content == original:
                return detached
            if attached and not detached and user.IsWindowVisible(attached):
                left, top, right, bottom = bounds(attached)
                x1, y1, x2, y2 = content
                if (right > left and bottom > top and x2 > x1 and y2 > y1
                        and ((side == 'right' and abs(x2 - left) <= 1
                              and (top, bottom) == (y1, y2))
                             or (side == 'bottom' and abs(y2 - top) <= 1
                                 and (left, right) == (x1, x2))
                             or (side == 'left' and abs(right - x1) <= 1
                                 and (top, bottom) == (y1, y2)))):
                    if child(attached, 'WRY_WEBVIEW'):
                        raise RuntimeError('Dev Dock created a second WebView')
                    return attached
            time.sleep(0.05)
        raise TimeoutError(f'Dev Dock did not reach {side}, viewport={content}, initial={original}')

    # PostMessage alone does not affect GetKeyState. Temporarily share just
    # the test UI queue and its modifier state. Never send system-wide input.
    caller = ctypes.windll.kernel32.GetCurrentThreadId()
    target = user.GetWindowThreadProcessId(main, None)
    if not user.AttachThreadInput(caller, target, True):
        raise RuntimeError('Cannot attach to disposable browser input queue')
    try:
        saved = (ctypes.c_ubyte * 256)()
        if not user.GetKeyboardState(saved):
            raise RuntimeError('Cannot snapshot test keyboard state')
        keys = (ctypes.c_ubyte * 256)()
        keys[0x10] = keys[0xA0] = keys[0x11] = keys[0xA2] = 0x80  # Shift and Ctrl
        try:
            for side in ('right', 'closed', 'right'):
                if (not user.SetKeyboardState(keys)
                        or not user.PostMessageW(main, 0x100, ord('D'), 1)
                        or not user.PostMessageW(main, 0x101, ord('D'), 0xC0000001)):
                    raise RuntimeError('Cannot send Ctrl+Shift+D to test frame')
                dock = wait_for(side)
        finally:
            user.SetKeyboardState(saved)
    finally:
        user.AttachThreadInput(caller, target, False)

    if not user.IsZoomed(main):
        x, y, r, b = bounds(main)
        for dx, dy in ((13, 8), (0, 0)):
            if not user.SetWindowPos(main, None, x + dx, y + dy,
                                     r - x - dx, b - y - dy, 0x0014):
                raise RuntimeError('Dev Dock frame resize failed')
            dock = wait_for('right')

    scale = user.GetDpiForWindow(dock) / 96

    def click(x, y):
        pos = round(x * scale) | (round(y * scale) << 16)
        user.PostMessageW(dock, 0x201, 1, pos)
        user.PostMessageW(dock, 0x202, 0, pos)

    def wait_text(needle, point):
        # WM_GETTEXT reads only the read-only detail EDIT on this disposable page.
        deadline = time.monotonic() + 8
        while time.monotonic() < deadline:
            click(*point)
            time.sleep(0.12)
            buf = ctypes.create_unicode_buffer(4096)
            user.SendMessageW(details, 0x0D, len(buf), buf)
            if needle in buf.value:
                return
        raise TimeoutError(f'Missing local CDP data for {needle!r}')

    query = wintypes.HWND(user.FindWindowExW(dock, None, 'Edit', None))
    details = wintypes.HWND(user.FindWindowExW(dock, query, 'Edit', None))
    if not user.GetWindowLongW(details, -16) & 0x800:  # ES_READONLY
        query, details = details, query
    user.SendMessageW(query, 0x0C, 0, ctypes.c_wchar_p('dock-sample'))
    user.PostMessageW(main, 0x100, 0x74, 1)  # F5 after Network.enable
    wait_text('/dock-sample', (94, 115))
    detail_y = (bounds(details)[1] - bounds(dock)[1]) / scale
    wait_text('local response', (262, detail_y - 18))
    click(252, 52)  # Storage & JWT
    wait_text('gio_cookie', (94, 115))
    click(155, 84)
    wait_text('gio_test', (94, 115))
    click(300, 84)
    wait_text('exp (Unix) 123', (94, 115))
    print('PASS live CDP Network, JSON response, Cookies, LocalStorage, SessionStorage and JWT')

    for side, inset in [('bottom', 122), ('left', 150), ('undock', 178)]:
        area = wintypes.RECT()
        user.GetClientRect(dock, ctypes.byref(area))
        scale = user.GetDpiForWindow(dock) / 96
        pos = (area.right - round(inset * scale)) | (round(18 * scale) << 16)
        user.PostMessageW(dock, 0x201, 1, pos)
        user.PostMessageW(dock, 0x202, 0, pos)
        dock = wait_for(side)
    user.PostMessageW(dock, 0x10, 0, 0)  # WM_CLOSE on the owned window
    wait_for('closed')
    print('PASS Ctrl+Shift+D, right/bottom/left splits, owned Dev Dock and restored viewport')


def check_flyouts(hwnd):
    """Exercise only the disposable browser. Do not send global input."""
    user = ctypes.windll.user32
    main = wintypes.HWND(hwnd)
    scale = user.GetDpiForWindow(main) / 96

    def wait_closed(dialog):
        until = time.monotonic() + 10
        while time.monotonic() < until:
            if not user.IsWindow(dialog):
                return
            time.sleep(0.05)
        raise TimeoutError('Previous native panel did not close')

    def wait_for(title):
        until = time.monotonic() + 10
        while time.monotonic() < until:
            dialog = owned_window(hwnd, '#32770', title)
            if dialog and not user.IsWindowEnabled(main):
                rect = wintypes.RECT()
                user.GetClientRect(dialog, ctypes.byref(rect))
                if abs(rect.right / scale - 368) > 2 or child(dialog, 'WRY_WEBVIEW'):
                    raise RuntimeError(f'Invalid native panel for {title}')
                return dialog
            time.sleep(0.05)
        other = owned_window(hwnd, '#32770')
        seen = ''
        if other:
            buf = ctypes.create_unicode_buffer(64)
            user.GetWindowTextW(other, buf, len(buf))
            seen = f' (visible dialog: {buf.value!r})'
        raise TimeoutError(f'Missing native panel for {title}{seen}')

    user.PostMessageW(main, 0x100, 0x79, 1)  # F10 in the main frame
    menu = wait_for('Hasaki Browser')
    for key in (0x24, 0x28, 0x28, 0x0D):  # Home, Down, Down, Enter opens Profiles
        user.PostMessageW(menu, 0x100, key, 1)
    wait_closed(menu)
    profiles = wait_for('Hồ sơ')
    user.PostMessageW(profiles, 0x100, 0x25, 1)  # Left returns to the main menu
    wait_closed(profiles)
    menu = wait_for('Hasaki Browser')
    # Fourth row after one group separator. Use actual client pixels.
    pos = round(80 * scale) | (round(169 * scale) << 16)
    user.PostMessageW(menu, 0x201, 1, pos)
    user.PostMessageW(menu, 0x202, 0, pos)
    wait_closed(menu)
    network = wait_for('Proxy & DNS · Hasaki')
    for control, label in [(15, 'Hệ thống'), (16, 'Cloudflare'), (17, 'AdGuard')]:
        text = ctypes.create_unicode_buffer(32)
        user.GetDlgItemTextW(network, control, text, len(text))
        if text.value != label:
            raise RuntimeError(f'Missing DNS choice {label}')
    user.PostMessageW(network, 0x111, 2, 0)  # IDCANCEL, no network change
    until = time.monotonic() + 10
    while time.monotonic() < until:
        if user.IsWindowEnabled(main) and not user.IsWindow(network):
            print('PASS native menu, keyboard profile switcher, back and proxy/DNS controls')
            return
        time.sleep(0.05)
    raise TimeoutError('Network settings did not close')


def check_close_dialog(hwnd, outside=False):
    user = ctypes.windll.user32
    main = wintypes.HWND(hwnd)
    user.PostMessageW(main, 0x10, 0, 0)  # WM_CLOSE
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline:
        dialog = owned_window(hwnd, '#32770')
        layer = owned_window(hwnd, 'Static', 'Hasaki.Dismiss')
        if dialog and layer and not user.IsWindowEnabled(main):
            for control, expected in [(2, 'Giữ lại'), (101, 'Đóng')]:
                text = ctypes.create_unicode_buffer(40)
                user.GetDlgItemTextW(dialog, control, text, len(text))
                if text.value != expected:
                    raise RuntimeError(f'Unexpected close action {control}: {text.value!r}')
            if outside:
                user.PostMessageW(layer, 0x201, 1, 0x00080008)  # WM_LBUTTONDOWN
            else:
                user.PostMessageW(dialog, 0x111, 2, 0)  # WM_COMMAND, IDCANCEL
            while time.monotonic() < deadline:
                if (user.IsWindowEnabled(main) and user.IsWindowVisible(main)
                        and not user.IsWindow(layer) and not user.IsWindow(dialog)):
                    print('PASS native close dialog, ' + ('outside click' if outside else 'cancel button'))
                    return
                time.sleep(0.05)
            raise TimeoutError('Cancel did not restore the browser or leaked a popup')
        time.sleep(0.05)
    raise TimeoutError('Missing modal close dialog or outside-click target')


def check_recovery(proc, hwnd, profile):
    """Crash only this test's disposable WebView2 browser, then retry via the frame."""
    user = ctypes.windll.user32
    main = wintypes.HWND(hwnd)
    folder = profile / 'GioBrowser' / 'preview-03'
    # Never match by name alone. Both the live test parent and the exact temporary
    # user data directory must match. Leave all other processes untouched.
    stop_test_child = r"""
        $ErrorActionPreference = 'Stop'
        $filter = "ParentProcessId = $env:GIO_SMOKE_PID AND Name = 'msedgewebview2.exe'"
        $children = @(Get-CimInstance Win32_Process -Filter $filter | Where-Object {
            $_.CommandLine -and $_.CommandLine.IndexOf($env:GIO_SMOKE_DIR,
                [StringComparison]::OrdinalIgnoreCase) -ge 0
        })
        if ($children.Count -ne 1) { throw 'Expected one isolated test WebView2 process' }
        $child = Get-Process -Id $children[0].ProcessId
        if ($child.ProcessName -ne 'msedgewebview2') { throw 'Unexpected test process' }
        $child.Kill()
        $child.WaitForExit(10000) | Out-Null
    """
    READY.clear()
    subprocess.run(['powershell.exe', '-NoProfile', '-NonInteractive', '-Command', stop_test_child],
                   env=dict(os.environ, GIO_SMOKE_PID=str(proc.pid), GIO_SMOKE_DIR=str(folder / 'webview')),
                   timeout=35, check=True)
    deadline = time.monotonic() + 20
    while time.monotonic() < deadline:
        if proc.poll() is not None:
            raise RuntimeError('Hasaki exited with its web process')
        if (folder / 'last-failure.txt').exists() and not child(main, 'WRY_WEBVIEW'):
            break
        time.sleep(0.1)
    else:
        raise TimeoutError('No recovery screen after test WebView2 exited')
    note = (folder / 'last-failure.txt').read_text(encoding='utf-8').split()
    if len(note) != 4 or note[-1] not in ('webview-page', 'webview-browser'):
        raise RuntimeError('Unexpected local diagnostic format')
    user.PostMessageW(main, 0x100, 0x74, 1)  # WM_KEYDOWN, F5 on the frame, no new tab
    if not READY.wait(45) or proc.poll() is not None:
        raise RuntimeError('F5 did not restore the local page after WebView2 exited')
    check_content(hwnd)
    print('PASS isolated WebView2 process exit, live Hasaki window, frame F5 and restored local JS')


def compare_memory(exe):
    """Keep this optional diagnostic out of the automatic release pipeline."""
    tool = exe.with_name('do-ram-20-tab.exe')
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
        folder = Path(tmp)
        for source in [exe, tool]:
            shutil.copyfile(source, folder / source.name)
        result = subprocess.run([folder / tool.name], cwd=folder, input=b'\n', timeout=360,
                                env=dict(os.environ, LOCALAPPDATA=str(folder)))
        reports = list(folder.glob('Ket-qua-RAM-20-tab-*.txt'))
        if result.returncode or not reports:
            print('INCONCLUSIVE 20-tab memory comparison, no verified report')
        else:
            print('PASS 20-tab measurement completed in disposable profiles')


def install_test_extension(profile):
    # An isolated MV3 content script must run only in Default, never in Admin.
    root = profile / 'GioBrowser' / 'preview-03'
    key = 'a' * 32
    folder = root / 'extensions' / key
    folder.mkdir(parents=True)
    meta = dict(name='Hasaki fixture', version='1.0')
    manifest = dict(meta, manifest_version=3, content_scripts=[dict(
        matches=['http://127.0.0.1/*'], js=['stamp.js'], run_at='document_start')])
    (folder / 'manifest.json').write_text(json.dumps(manifest), encoding='utf8')
    (folder / 'stamp.js').write_text(
        "document.addEventListener('DOMContentLoaded',()=>document.documentElement.dataset.hasakiTest='active');",
        encoding='utf8')
    entry = dict(meta, id=key, runtime='b' * 32, popup=None, enabled=True)
    (root / 'extensions.json').write_text(json.dumps(dict(entries=[entry])), encoding='utf8')


def smoke(source, extended=False):
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
        root = Path(tmp)
        app = root / 'standalone'
        app.mkdir()
        exe = app / 'gio.exe'
        shutil.copyfile(source, exe)
        if list(app.iterdir()) != [exe]:
            raise RuntimeError('Expected only gio.exe')
        profile = root / 'profile'
        profile.mkdir()
        install_test_extension(profile)
        with ThreadingHTTPServer(('127.0.0.1', 0), Page) as server:
            Thread(target=server.serve_forever, daemon=True).start()
            url = f'http://127.0.0.1:{server.server_port}/'
            env = dict(os.environ, LOCALAPPDATA=str(profile), GIO_SMOKE_TEST='1')
            proc = subprocess.Popen([exe], cwd=app, env=env)
            try:
                launch_from_first_tab(proc, url)
                deadline = time.monotonic() + 60
                while time.monotonic() < deadline:
                    if proc.poll() is not None:
                        raise RuntimeError(f'gio.exe exited early with {proc.returncode:#x}')
                    if READY.is_set() and visible_window(proc.pid):
                        time.sleep(2)
                        if proc.poll() is None and visible_window(proc.pid) and list(app.iterdir()) == [exe]:
                            if not ICONS['/default.png'].wait(10):
                                raise TimeoutError('Missing default profile favicon request')
                            main = visible_window(proc.pid)
                            check_frame(main)
                            check_flyouts(main)
                            check_content(main)
                            check_dev_dock(main)
                            check_close_dialog(main)
                            check_close_dialog(main, outside=True)
                            check_content(main)
                            if extended:
                                check_recovery(proc, main, profile)
                            print('PASS standalone gio.exe, visible responsive window and WebView2 JS callback')
                            admin = subprocess.Popen([exe, '--profile', 'Admin', url+'admin'], cwd=app, env=env)
                            try:
                                if not ISOLATED.wait(45) or admin.poll() is not None or proc.poll() is not None:
                                    raise RuntimeError("Profile isolation or second launch failed")
                                if not ICONS['/admin.png'].wait(10):
                                    raise TimeoutError('Missing named profile favicon request')
                                assert not (profile / 'GioBrowser' / 'preview-03' / 'profiles' /
                                            'p-admin' / 'extensions.json').exists()
                                print('PASS MV3 script active in Default, absent in Admin on the same origin')
                                print('PASS local PNG favicon responses for both profiles')
                                print('PASS simultaneous Default and Admin profiles, isolated cookies and localStorage')
                                # A second URL invocation must delegate, exit, and load in Default.
                                subprocess.run([exe, url + 'open/' + TOKEN], cwd=app, env=env,
                                               check=True, timeout=15)
                                if not FORWARDED.wait(30) or proc.poll() is not None:
                                    raise RuntimeError('External URL did not reach the running Default window')
                                if (profile / 'GioBrowser' / 'preview-03' / 'hasaki-shortcuts-offered').exists():
                                    raise RuntimeError('Smoke session attempted first-run integration')
                                print('PASS external URL forwarded to Default with Admin open, no shortcut prompt')
                            finally:
                                if admin.poll() is None:
                                    admin.terminate()
                                admin.wait(timeout=10)
                            return
                    time.sleep(0.25)
                raise TimeoutError(f'No responsive window or WebView2 callback (ready={READY.is_set()})')
            finally:
                if proc.poll() is None:
                    proc.terminate()
                proc.wait(timeout=10)
                server.shutdown()


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--target', default='x86_64-pc-windows-msvc')
    parser.add_argument('--extended', action='store_true',
                        help='Use disposable profiles to test WebView2 exit, F5 and 20-tab RAM')
    args = parser.parse_args()
    if os.name != 'nt':
        raise SystemExit('This test requires Windows')
    ctypes.windll.user32.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4))
    exe = ROOT / 'target' / args.target / 'release' / 'gio.exe'
    manual_branch = (os.environ.get('GITHUB_EVENT_NAME') == 'workflow_dispatch'
                     and os.environ.get('RUNNER_ENVIRONMENT') == 'github-hosted'
                     and os.environ.get('GITHUB_REF', '').startswith('refs/heads/')
                     and os.environ['GITHUB_REF'] != 'refs/heads/main')
    extended = args.extended or manual_branch
    if extended:
        compare_memory(exe)
    smoke(exe, extended)
