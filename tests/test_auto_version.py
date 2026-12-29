"""Version policy and idempotency in an isolated local Git repository."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from tools import auto_version as av

SOURCE = Path(__file__).resolve().parents[1]
SCRIPT = SOURCE / "tools" / "auto_version.py"


class VersionTests(unittest.TestCase):
    def test_numeric_patch_and_manual_versions(self):
        for old, current, expected in [
            ("0.6.1", "0.6.2", "0.6.2"),
            ("0.6.2", "0.6.2", "0.6.3"),
            ("0.6.9", "0.6.9", "0.6.10"),
            ("0.6.2", "0.7.0", "0.7.0"),
            ("0.6.2", "1.0.0", "1.0.0"),
        ]:
            self.assertEqual(av.planned(old, current), expected)

    def test_reject_invalid_and_older_versions(self):
        for current in ["0.6.1", "01.2.3", "0.6.2-beta", "0.6", "x.y.z", "1.65536.2"]:
            with self.assertRaises(ValueError):
                av.planned("0.6.2", current)
        with self.assertRaises(ValueError):
            av.planned("0.6.65535", "0.6.65535")

    def test_change_only_local_gio_package(self):
        for file, lock in [("Cargo.toml", False), ("Cargo.lock", True)]:
            raw = (SOURCE / file).read_bytes()
            old = av.version(raw, lock)
            new = av.planned(old, old)
            revised = av.rewrite(raw, old, new, lock)
            self.assertEqual(av.version(revised, lock), new)
            lines = zip(raw.splitlines(True), revised.splitlines(True), strict=True)
            self.assertEqual(sum(a != b for a, b in lines), 1)
            self.assertEqual(av.rewrite(revised, new, old, lock), raw)

    def test_tag_and_manual_runs_cannot_write(self):
        for event, ref in [("push", "refs/tags/browser-v0.6.2"), ("workflow_dispatch", "refs/heads/main")]:
            with tempfile.TemporaryDirectory() as tmp:
                env = dict(os.environ, GITHUB_EVENT_NAME=event, GITHUB_REF=ref)
                result = subprocess.run([sys.executable, "-I", SCRIPT], cwd=tmp, env=env, capture_output=True)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn(b"only valid on a push to main", result.stderr)

    def test_real_push_and_rerun(self):
        # Tests use only a new local bare remote and a temporary working copy.
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            remote = root / "origin.git"
            work = root / "repo"

            def git(*args):
                return subprocess.check_output(["git", *args], cwd=work).decode().strip()

            work.mkdir()
            git("init", "-q", "-b", "main")
            git("init", "-q", "--bare", "-b", "main", remote)
            git("config", "user.email", "test@example.invalid")
            git("config", "user.name", "test")
            git("config", "core.autocrlf", "false")
            git("remote", "add", "origin", remote.as_uri())
            for name, header in [(av.MANIFEST, "[package]"), (av.LOCK, "[[package]]")]:
                (work / name).write_bytes(f'{header}\r\nname = "gio"\r\nversion = "0.6.2"\r\n'.encode())
            git("add", ".")
            git("commit", "-qm", "baseline")
            before = git("rev-parse", "HEAD")
            (work / "example.rs").write_text("// change\n")
            git("add", ".")
            git("commit", "-qm", "code only")
            sha = git("rev-parse", "HEAD")
            git("push", "-q", "origin", "main")
            output = root / "job-output"
            env = dict(os.environ, GITHUB_EVENT_NAME="push", GITHUB_REF="refs/heads/main",
                       BEFORE_SHA=before, GITHUB_SHA=sha, GITHUB_OUTPUT=str(output))
            for attempt in range(2):
                git("switch", "-q", "--detach", sha)
                result = subprocess.run([sys.executable, "-I", SCRIPT], cwd=work, env=env, capture_output=True)
                self.assertEqual(result.returncode, 0, result.stderr.decode(errors="replace"))
                tip = git("ls-remote", "origin", "refs/heads/main").split()[0]
                if attempt == 0:
                    first = tip
                self.assertEqual(tip, first)
                self.assertEqual(output.read_text().splitlines()[-1], f"revision={tip}")
                self.assertEqual(git("rev-parse", f"{tip}^"), sha)
                changed = git("diff", "--name-only", sha, tip).splitlines()
                self.assertCountEqual(changed, [av.MANIFEST, av.LOCK])
                self.assertIn('version = "0.6.3"', git("show", f"{tip}:{av.MANIFEST}"))


if __name__ == "__main__":
    unittest.main()
