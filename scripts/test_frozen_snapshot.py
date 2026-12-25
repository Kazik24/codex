"""Offline fixtures for historical snapshot acquisition and integrity checks."""
import contextlib
import hashlib
import importlib.util
import io
import json
from pathlib import Path
import subprocess
import tarfile
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("frozen_snapshot", Path(__file__).with_name("frozen_snapshot.py"))
snapshot = importlib.util.module_from_spec(spec)
spec.loader.exec_module(snapshot)


class FrozenSnapshotTests(unittest.TestCase):
    def make_repository(self, root):
        def git(*args):
            return subprocess.check_output(["git", "-C", str(root), *args], stderr=subprocess.DEVNULL)
        git("init", "-q")
        for path, data in [("codex-rs/models-manager/models.json", '{"models": []}'), ("announcement_tip.toml", 'tip = "historical"')]:
            target = root / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(data)
        git("add", ".")
        git("-c", "user.name=Snapshot fixture", "-c", "user.email=fixture@example.invalid", "commit", "-qm", "historical fixture")
        return git

    def archive(self, name="repo/plugins/demo/SKILL.md", kind=None):
        output = io.BytesIO()
        with tarfile.open(fileobj=output, mode="w:gz") as archive:
            entry = tarfile.TarInfo(name)
            payload = b"historical instructions"
            entry.mode = 0o755
            if kind is not None:
                entry.type = kind
                entry.linkname = "../../outside"
                archive.addfile(entry)
            else:
                entry.size = len(payload)
                archive.addfile(entry, io.BytesIO(payload))
        return output.getvalue()

    def test_acquires_then_verifies_without_any_account_cache(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            self.make_repository(root)
            destination = root / "snapshot"
            commits = [{"sha": "fixture-sha", "commit": {"committer": {"date": "2026-12-17T23:00:00Z"}}}]
            # Use a future cutoff so the local fixture commit is eligible regardless of clock.
            with patch.object(snapshot.urllib.request, "urlopen", side_effect=[io.BytesIO(json.dumps(commits).encode()), io.BytesIO(self.archive())]) as fetch:
                with contextlib.redirect_stdout(io.StringIO()):
                    snapshot.main([str(root), "--create", "2099-12-17", "--snapshot", str(destination)])
                self.assertEqual(fetch.call_count, 2)
            payload = destination / "plugins/plugins/demo/SKILL.md"
            self.assertEqual(payload.read_bytes(), b"historical instructions")
            self.assertTrue(payload.stat().st_mode & 0o111)
            with patch.object(snapshot.urllib.request, "urlopen", side_effect=AssertionError("verification must be offline")):
                with contextlib.redirect_stdout(io.StringIO()):
                    with self.assertRaises(SystemExit) as result:
                        snapshot.main([str(root), "--verify", "--snapshot", str(destination)])
                    self.assertEqual(result.exception.code, 0)
            payload.write_text("modified")
            with self.assertRaisesRegex(RuntimeError, "hash mismatch"):
                snapshot.verify(destination)

    def test_existing_destination_is_never_downloaded_over(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            with patch.object(snapshot.urllib.request, "urlopen", side_effect=AssertionError("must not download")):
                with self.assertRaises(SystemExit):
                    snapshot.main([str(root), "--create", "2026-12-17", "--snapshot", str(root)])

    def test_rejects_archive_symlinks_and_cleans_up_staging(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            self.make_repository(root)
            destination = root / "snapshot"
            commits = [{"sha": "fixture-sha", "commit": {"committer": {"date": "2026-12-17T23:00:00Z"}}}]
            with patch.object(snapshot.urllib.request, "urlopen", side_effect=[io.BytesIO(json.dumps(commits).encode()), io.BytesIO(self.archive(kind=tarfile.SYMTYPE))]):
                with self.assertRaisesRegex(RuntimeError, "unsafe archive"):
                    snapshot.main([str(root), "--create", "2099-12-17", "--snapshot", str(destination)])
            self.assertFalse(destination.exists())
            self.assertEqual(list(root.glob(".snapshot-*")), [])

    def test_extra_files_are_not_accepted_as_snapshot_content(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "data").write_bytes(b"pinned")
            (root / "manifest.json").write_text(json.dumps({"schema_version": 1, "baseline_date": "2026-12-17", "files": {"data": hashlib.sha256(b"pinned").hexdigest()}}))
            (root / "extra").write_bytes(b"new")
            with self.assertRaisesRegex(RuntimeError, "inventory mismatch"):
                snapshot.verify(root)


if __name__ == "__main__":
    unittest.main()
