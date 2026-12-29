"""Offline tests for packaging, signing selection and the draft boundary."""
import contextlib
import hashlib
import io
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import zipfile

from tools import release as r


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.enterContext(patch.object(r, "DIST_DIR", self.root))
        self.exe = self.root / "gio.exe"
        self.exe.write_bytes(b"fixture")
        self.zip = self.root / "Hasaki-1.2.3-Windows-x64.zip"
        with zipfile.ZipFile(self.zip, "w") as z:
            z.write(self.exe, "gio.exe")
        self.files = r.checksum_assets([self.zip], {})
        self.revision = "a" * 40
        self.notes = r.write_notes("1.2.3", self.revision, "windows", self.files, {})
        self.draft = dict(
            id=7, draft=True, prerelease=False, target_commitish=self.revision,
            tag_name="browser-v1.2.3", name=r.release_title("1.2.3", "windows"),
            body=self.notes.read_text(encoding="utf8"),
            assets=[dict(name=p.name, size=p.stat().st_size,
                         state="uploaded", digest="sha256:" + r.sha256_file(p)) for p in self.files])

    def test_unsigned_default_and_manifest(self):
        with patch.object(r, "run") as run:
            r.sign_windows(self.exe, {})
            run.assert_not_called()
        self.assertIn("More info → Run anyway", self.draft["body"])
        self.assertEqual(self.files[-1].read_bytes(),
                         f"{hashlib.sha256(self.zip.read_bytes()).hexdigest()}  {self.zip.name}\n".encode())
        r.verify_uploaded_assets(self.draft, self.files)
        self.assertEqual(r.RELEASE_REPO, "khuongtran02052001/hasaki-browser")

    def test_cask_refreshes_both_pinned_architectures(self):
        cask = r.render_cask("99.2.1", self.zip, self.exe)
        self.assertIn('version "99.2.1"', cask)
        self.assertRegex(cask, rf'sha256 arm:\s+"{r.sha256_file(self.zip)}"')
        self.assertRegex(cask, rf'intel:\s+"{r.sha256_file(self.exe)}"')
        self.assertIn('browser-v#{version}/Hasaki-#{version}-macOS-#{arch}.zip', cask)

    def test_stale_cask_never_committed(self):
        for arch in ("arm64", "x86_64"):
            (self.root / f"Hasaki-1.2.4-macOS-{arch}.zip").write_bytes(self.zip.read_bytes())
        (self.root / "hasaki-browser.rb").write_text("stale", encoding="utf-8")
        with patch.object(r, "ensure_clean_git"), patch.object(r, "run", return_value=self.revision) as run:
            with self.assertRaisesRegex(SystemExit, "Generated cask"):
                r.sync_cask({}, "1.2.4", self.revision)
            run.assert_called_once_with(["git", "rev-parse", "HEAD"], env={}, capture=True)

    def test_invalid_upload_never_promoted(self):
        for key, value in [("size", 0), ("digest", "sha256:bad"), ("state", "new")]:
            with self.subTest(key=key), patch.dict(self.draft["assets"][1], {key:value}):
                with self.assertRaises(SystemExit):
                    r.verify_uploaded_assets(self.draft, self.files)
        with self.assertRaises(SystemExit):
            r.verify_uploaded_assets(dict(self.draft, assets=self.draft["assets"]*2), self.files)
        with self.assertRaises(SystemExit):
            r.verify_uploaded_assets(dict(self.draft, body=""), self.files)
        with patch.object(r, "github", return_value={"visibility":"private"}), self.assertRaises(SystemExit):
            r.require_public({})

    def test_publisher_verifies_draft_before_patch(self):
        repo = dict(visibility="public", full_name=r.RELEASE_REPO)
        data = {"": repo, "/commits/main": {"sha": self.revision},
                "/git/matching-refs/tags/browser-v1.2.3": [], "/releases?per_page=100": [self.draft],
                "/releases/7": self.draft}
        self.draft["assets"][0]["digest"] = None
        with patch.object(r, "github", side_effect=lambda env, path: data[path]), \
                patch.object(r, "run", return_value="") as run:
            with self.assertRaisesRegex(SystemExit, "Digest"):
                r.publish_release({}, "1.2.3","windows",self.files,self.notes,self.revision)
            self.assertTrue(any("--draft" in c.args[0] for c in run.call_args_list))
            self.assertFalse(any("PATCH" in c.args[0] for c in run.call_args_list))

    def test_pfx_and_azure_do_not_silently_fall_back(self):
        with self.assertRaises(SystemExit):
            r.sign_windows(self.exe, {"HASAKI_TRUSTED_SIGNING_DLIB": "provider"})
        with patch.object(r.subprocess, "run") as proc, patch.object(r,"run") as verify:
            proc.return_value.returncode = 0
            r.sign_windows(self.exe, {"HASAKI_TRUSTED_SIGNING_DLIB":"provider",
                                     "HASAKI_TRUSTED_SIGNING_METADATA":"metadata"})
            self.assertIn("/dmdf", proc.call_args.args[0])
            self.assertIn("verify",verify.call_args.args[0])
            proc.return_value.returncode = 1
            output = io.StringIO()
            with contextlib.redirect_stdout(output), self.assertRaises(SystemExit):
                r.sign_windows(self.exe, {"HASAKI_WIN_SIGN_PFX":"file", "HASAKI_WIN_SIGN_PASSWORD":"fixture-secret"})
            self.assertNotIn("fixture-secret",output.getvalue())
