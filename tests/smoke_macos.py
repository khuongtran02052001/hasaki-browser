"""Open an extracted Hasaki bundle and require a JavaScript callback from WebKit."""
import argparse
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

    class Page(BaseHTTPRequestHandler):
        def do_GET(self):
            if self.path == "/" + token:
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
        with subprocess.Popen([exe, "--profile", "Test" + token, url], env=dict(os.environ, HOME=home)) as proc:
            try:
                deadline = time.monotonic() + 30
                while not ready.wait(0.2):
                    if proc.poll() is not None:
                        raise RuntimeError(f"Hasaki exited before loading the page ({proc.returncode})")
                    if time.monotonic() >= deadline:
                        raise RuntimeError("WKWebView did not run the local page's JavaScript")
                if proc.poll() is not None:
                    raise RuntimeError("Hasaki exited unexpectedly")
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
                server.shutdown()
    print(f"PASS {app} loaded a local page, ran JavaScript and exited with code 0")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("app", type=Path, help="Path to the extracted Hasaki Browser.app")
    smoke(parser.parse_args().app)
