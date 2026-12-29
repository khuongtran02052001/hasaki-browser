"""Open an extracted Hasaki bundle and require a JavaScript callback from WebKit."""
import argparse
import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import secrets
import subprocess
import tempfile
from threading import Event, Thread
import time


def smoke(app: Path):
    token = secrets.token_hex(6)
    ready = Event()
    background = Event()

    class Page(BaseHTTPRequestHandler):
        def do_GET(self):
            if self.path == "/sleeping":
                background.set()
                self.send_error(404)
            elif self.path == "/" + token:
                self.send_response(200)
                self.send_header("Content-Type", "text/html; charset=utf-8")
                self.end_headers()
                self.wfile.write(b'<title>Hasaki smoke</title><p>Testing WebKit</p>'
                                 b'<script>window.onload=()=>fetch("/pass-"+location.pathname.slice(1))</script>')
            elif self.path == "/pass-" + token:
                self.send_response(204)
                self.end_headers()
                ready.set()
            else:
                self.send_error(404)

    exe = app.resolve() / "Contents/MacOS/hasaki"
    with tempfile.TemporaryDirectory() as home, ThreadingHTTPServer(("127.0.0.1", 0), Page) as server:
        url = f"http://127.0.0.1:{server.server_port}/{token}"
        Thread(target=server.serve_forever, daemon=True).start()
        profile = "Test" + token
        session = Path(home) / "Library/Application Support/HasakiBrowser/profiles" / ("p-" + profile.lower()) / "session.json"
        try:
            for args in ([url], []):
                ready.clear()
                with subprocess.Popen([exe, "--profile", profile, *args], env=dict(os.environ, HOME=home)) as proc:
                    try:
                        deadline = time.monotonic() + 30
                        while not ready.wait(0.2):
                            if proc.poll() is not None:
                                raise RuntimeError(f"Hasaki exited before loading the page ({proc.returncode})")
                            if time.monotonic() >= deadline:
                                raise RuntimeError("WKWebView did not run the local page's JavaScript")
                        if proc.poll() is not None or background.wait(0.35):
                            raise RuntimeError("Unexpected exit or request from a sleeping tab")
                        # Ask only this test process to quit, leaving any other profiles open.
                        script = ('ObjC.import("AppKit"); '
                                  f'$.NSRunningApplication.runningApplicationWithProcessIdentifier({proc.pid}).terminate')
                        subprocess.run(["/usr/bin/osascript", "-l", "JavaScript", "-e", script],
                                       timeout=5, check=True)
                        if proc.wait(timeout=5) != 0:
                            raise RuntimeError(f"Hasaki failed to quit cleanly ({proc.returncode})")
                    finally:
                        if proc.poll() is None:
                            proc.kill()
                snapshot = json.loads(session.read_text())
                if snapshot["tabs"][snapshot["active"]]["url"] != url or session.stat().st_mode & 0o077:
                    raise RuntimeError("Invalid restored page or session file permissions")
                if args:
                    sleeping = dict(snapshot["tabs"][0], url=url.replace(token, "sleeping"), title="Sleeping")
                    snapshot["tabs"].insert(0, sleeping)
                    snapshot["active"] = 1
                    session.write_text(json.dumps(snapshot))
                elif len(snapshot["tabs"]) != 2 or snapshot["active"] != 1 or background.is_set():
                    raise RuntimeError("Tabs or selection did not survive the round trip")
        finally:
            server.shutdown()
    print(f"PASS {app} loaded and lazily restored a local session, ran JavaScript twice and exited with code 0")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("app", type=Path, help="Path to the extracted Hasaki Browser.app")
    smoke(parser.parse_args().app)
