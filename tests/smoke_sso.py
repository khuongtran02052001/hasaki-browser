"""WebView2 popup SSO regression. Two loopback origins, no accounts or real codes."""
import argparse
import ctypes
from ctypes import wintypes
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from threading import Event, Thread
import time

from smoke_standalone import ROOT, child, visible_window


class Page(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == '/login':
            html = """
                <title>Test parent</title><button style="position:fixed;inset:0">Sign in</button>
                <script>
                localStorage.testProfile = 'parent';
                let popup, mode;
                document.querySelector('button').onclick = e => {
                    if (!e.isTrusted) return;
                    mode = mode ? 'blank' : 'direct';
                    popup = window.open(mode === 'direct' ? '/google_sso' : 'about:blank',
                                        'login', 'width=500,height=600');
                    if (popup && mode === 'blank') {
                        setTimeout(() => { popup.location.href = '/google_sso'; }, 50);
                    }
                };
                window.onmessage = e => {
                    if (e.origin !== location.origin || !popup || e.source !== popup ||
                        e.data !== 'fixture-complete') return;
                    const timer = setInterval(() => {
                        if (popup.closed) {
                            clearInterval(timer);
                            fetch('/complete-' + mode);
                        }
                    }, 50);
                };
                requestAnimationFrame(() => fetch('/ready'));
                </script>"""
        elif self.path == '/google_sso':
            # A real cross-origin document must be committed before the return.
            self.send_response(302)
            self.send_header('Location', self.server.provider + '/authorize')
            self.end_headers()
            return
        elif self.path == '/authorize':
            html = f"""<script>location.replace('{self.server.parent}/finish_google_sso?code=fixture')</script>"""
        elif self.path == '/finish_google_sso?code=fixture':
            html = """
                <title>Callback</title><script>
                if (!window.opener) fetch('/no-opener');
                else if (localStorage.testProfile !== 'parent') fetch('/wrong-profile');
                else {
                    window.opener.postMessage('fixture-complete', location.origin);
                    window.close();
                }
                </script>"""
        else:
            self.send_response(204)
            self.end_headers()
            if self.path == '/ready':
                self.server.ready.set()
            elif self.path in ('/complete-direct', '/complete-blank', '/no-opener', '/wrong-profile'):
                self.server.result = self.path
                self.server.done.set()
            return
        data = ('<!doctype html>' + html).encode()
        self.send_response(200)
        self.send_header('Content-Type', 'text/html')
        self.send_header('Content-Length', str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def click_login(view):
    # Target the disposable WebView only. No OS-wide mouse or keyboard input.
    user = ctypes.windll.user32
    targets = []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def visit(handle, _):
        name = ctypes.create_unicode_buffer(128)
        hwnd = wintypes.HWND(handle)
        user.GetClassNameW(hwnd, name, len(name))
        if user.IsWindowVisible(hwnd) and name.value == 'Chrome_RenderWidgetHostHWND':
            targets.append(hwnd)
        return True

    user.EnumChildWindows(view, visit, 0)
    if len(targets) != 1:
        raise RuntimeError(f'Expected one visible page renderer, got {len(targets)}')
    renderer = targets[0]
    for message, buttons in [(0x200, 0), (0x201, 1), (0x202, 0)]:
        if not user.IsChild(view, renderer) or not user.PostMessageW(renderer, message, buttons, 0x00400040):
            raise RuntimeError('Could not click the local login fixture')


def parent_restored(proc, main, view):
    user = ctypes.windll.user32
    if visible_window(proc.pid) != main.value or not user.IsWindowVisible(view):
        return False
    # This point is caption for one tab and client area for two. Check that
    # window.close() removed the native tab as well as the child WebView.
    scale = user.GetDpiForWindow(main) / 96
    pt = wintypes.POINT(round(330 * scale), round(21 * scale))
    user.ClientToScreen(main, ctypes.byref(pt))
    packed = (pt.x & 65535) | ((pt.y & 65535) << 16)
    return user.SendMessageW(main, 0x84, 0, packed) == 2  # WM_NCHITTEST, HTCAPTION


def smoke(exe):
    with (ThreadingHTTPServer(('127.0.0.1', 0), Page) as parent,
          ThreadingHTTPServer(('127.0.0.1', 0), Page) as provider,
          tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp):
        parent.ready, parent.done = Event(), Event()
        parent.provider = f'http://127.0.0.1:{provider.server_port}'
        provider.parent = f'http://127.0.0.1:{parent.server_port}'
        for server in [parent, provider]:
            Thread(target=server.serve_forever, daemon=True).start()
        binary = Path(tmp) / 'gio.exe'
        shutil.copyfile(exe, binary)
        env = dict(os.environ, GIO_SMOKE_TEST='1', LOCALAPPDATA=tmp)
        proc = subprocess.Popen([binary, provider.parent + '/login'], cwd=tmp, env=env)
        try:
            if not parent.ready.wait(30):
                raise TimeoutError('No response from the login fixture')
            main = wintypes.HWND(visible_window(proc.pid))
            view = child(main, 'WRY_WEBVIEW') if main else None
            if not view:
                raise RuntimeError('Parent page is missing')
            for mode in ('direct', 'blank'):
                parent.done.clear()
                click_login(view)
                if not parent.done.wait(12):
                    raise TimeoutError(f'No valid postMessage and close from the {mode} popup')
                if parent.result != '/complete-' + mode:
                    raise RuntimeError(f'{mode} popup callback failed: {parent.result}')
                deadline = time.monotonic() + 5
                while time.monotonic() < deadline and proc.poll() is None:
                    if parent_restored(proc, main, view):
                        print(f'PASS {mode} popup, original opener, shared profile, postMessage and close')
                        break
                    time.sleep(0.05)
                else:
                    raise RuntimeError(f'{mode} popup did not restore the original WebView and tab count')
        finally:
            if proc.poll() is None:
                proc.terminate()
            proc.wait(timeout=10)
            for server in [parent, provider]:
                server.shutdown()


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--target', default='x86_64-pc-windows-msvc')
    parser.add_argument('--debug', action='store_true')
    args = parser.parse_args()
    ctypes.windll.user32.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4))
    smoke(ROOT / 'target' / args.target / ('debug' if args.debug else 'release') / 'gio.exe')
