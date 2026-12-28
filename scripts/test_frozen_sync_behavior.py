"""Behavioral checks for frozen sync; network tests require CODEX_TEST_BINARY.

Run against a freshly built binary:
CODEX_TEST_BINARY=/path/to/codex python3 -m unittest discover -s scripts -p test_frozen_sync_behavior.py -v
"""

import contextlib
import hashlib
import importlib.util
import io
import json
import os
from pathlib import Path
import queue
import shutil
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from unittest.mock import patch


SCRIPTS = Path(__file__).resolve().parent
FORK = SCRIPTS.parent


class Receiver:
    """Record traffic observed by a local server, including failed protocol handshakes."""

    def __init__(self):
        self.requests = []
        self.connections = []
        self.changed = threading.Condition()
        receiver = self

        class Handler(BaseHTTPRequestHandler):
            def setup(self):
                super().setup()
                with receiver.changed:
                    receiver.connections.append(self.client_address)
                    receiver.changed.notify_all()

            def respond(self):
                self.rfile.read(int(self.headers.get("Content-Length", "0")))
                with receiver.changed:
                    receiver.requests.append((self.command, self.path))
                    receiver.changed.notify_all()
                body = b'{"models": []}' if self.command == "GET" else b"{}"
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            do_GET = respond
            do_POST = respond

            def log_message(self, *_):
                pass

        self.server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.server.daemon_threads = True
        self.url = f"http://127.0.0.1:{self.server.server_port}"

    def __enter__(self):
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)
        self.thread.start()
        return self

    def __exit__(self, *_):
        self.server.shutdown()
        self.server.server_close()
        self.thread.join()

    def signals(self):
        with self.changed:
            return {path.rsplit("/", 1)[-1] for _, path in self.requests}

    def wait_for_signals(self, signals, timeout=10):
        with self.changed:
            return self.changed.wait_for(
                lambda: signals.issubset({path.rsplit("/", 1)[-1] for _, path in self.requests}),
                timeout=timeout,
            )


class Session:
    """Use only the executable's documented stdio JSON-RPC interface."""

    def __init__(self, binary, home):
        # Never use the developer's credentials, exporter settings or runtime bridge.
        env = {key: value for key, value in os.environ.items()
               if not key.startswith(("CODEX_", "OPENAI_", "OTEL_"))}
        env.update(CODEX_HOME=str(home), NO_PROXY="127.0.0.1,localhost",
                   no_proxy="127.0.0.1,localhost", OTEL_METRIC_EXPORT_INTERVAL="500",
                   OTEL_BSP_SCHEDULE_DELAY="500", OTEL_BLRP_SCHEDULE_DELAY="500")
        self.stderr = tempfile.TemporaryFile()
        self.process = subprocess.Popen(
            [binary, "app-server", "--stdio"], env=env, cwd=home,
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.stderr,
            text=True,
        )
        self.messages = queue.Queue()
        self.next_id = 0

        def read():
            for line in self.process.stdout:
                try:
                    self.messages.put(json.loads(line))
                except json.JSONDecodeError:
                    continue
            self.messages.put(None)

        self.reader = threading.Thread(target=read, daemon=True)
        self.reader.start()

    def __enter__(self):
        try:
            self.request("initialize", {"clientInfo": {"name": "frozen-sync-test", "version": "1"}})
            self.notify("initialized")
            return self
        except BaseException:
            self.__exit__(*sys.exc_info())
            raise

    def notify(self, method):
        self.process.stdin.write(json.dumps({"method": method}) + "\n")
        self.process.stdin.flush()

    def request(self, method, params, allow_error=False):
        self.next_id += 1
        self.process.stdin.write(json.dumps({"id": self.next_id, "method": method, "params": params}) + "\n")
        self.process.stdin.flush()
        deadline = time.monotonic() + 20
        while True:
            message = self.messages.get(timeout=max(0.01, deadline - time.monotonic()))
            if message is None:
                self.stderr.seek(0)
                raise AssertionError("Codex exited before responding: " + self.stderr.read().decode(errors="replace")[-2000:])
            if message.get("id") == self.next_id:
                if not allow_error and "error" in message:
                    raise AssertionError(f"{method} failed: {message['error']}")
                return message

    def __exit__(self, *_):
        try:
            self.process.stdin.close()
            self.process.wait(timeout=20)  # EOF exercises graceful export/flush on shutdown.
        except (BrokenPipeError, subprocess.TimeoutExpired):
            self.process.kill()
            self.process.wait()
            raise
        finally:
            self.process.stdout.close()
            self.reader.join(timeout=2)
            self.stderr.close()


def profile(home, receiver, *, telemetry=None, force=False, catalog=False, grpc=False):
    settings = [
        'model_provider = "fixture"',
        '[model_providers.fixture]',
        'name = "Local test provider"',
        f'base_url = "{receiver.url}/v1"',
        'wire_api = "responses"',
        'requires_openai_auth = false',
        '[sync]',
        'enabled = false',
        f'model_catalog = {str(catalog).lower()}',
        f'force_disable = {str(force).lower()}',
    ]
    if telemetry is not None:
        settings.append(f'telemetry = {str(telemetry).lower()}')
    settings += ['[analytics]', 'enabled = true', '[feedback]', 'enabled = true', '[otel]']
    for key, signal in [("exporter", "logs"), ("trace_exporter", "traces"), ("metrics_exporter", "metrics")]:
        endpoint = json.dumps(f"{receiver.url}/{signal}")
        exporter = ('{ otlp-grpc = { endpoint = ' + endpoint + ' } }' if grpc else
                    '{ otlp-http = { endpoint = ' + endpoint + ', protocol = "json" } }')
        settings.append(f"{key} = {exporter}")
    # Both cases have the same request-capable provider; only its sync permission differs.
    provider = settings.index('wire_api = "responses"')
    settings[provider:provider] = [f'model_catalog_url = "{receiver.url}/models"',
                                  'experimental_bearer_token = "local-fixture-only"']
    (home / "config.toml").write_text("\n".join(settings) + "\n")


class FrozenSyncBehaviorTests(unittest.TestCase):
    def binary(self):
        binary = os.environ.get("CODEX_TEST_BINARY")
        if not binary:
            self.skipTest("Set CODEX_TEST_BINARY to a freshly built Codex executable")
        binary = shutil.which(binary) or str(Path(binary).resolve())
        self.assertTrue(Path(binary).is_file(), f"Executable missing: {binary}")
        return binary

    def test_telemetry_transmission(self):
        binary = self.binary()
        for telemetry, force, grpc in [(None, False, False), (True, False, False),
                                        (True, True, False), (None, False, True)]:
            with self.subTest(telemetry=telemetry, force=force, grpc=grpc):
                with tempfile.TemporaryDirectory() as name, Receiver() as receiver:
                    home = Path(name)
                    profile(home, receiver, telemetry=telemetry, force=force, grpc=grpc)
                    allowed = telemetry is True and not force
                    with Session(binary, home) as session:
                        session.request("account/read", {"refreshToken": False})
                        if allowed:
                            session.request("model/list", {}, allow_error=True)
                            time.sleep(1.5)
                        else:
                            response = session.request("feedback/upload", {"classification": "bug"}, allow_error=True)
                            self.assertIn("error", response)
                            time.sleep(1.5)
                    # Observe the complete run, including its shutdown flush.
                    if allowed:
                        self.assertTrue(receiver.wait_for_signals({"logs", "traces", "metrics"}),
                                        f"Enabled control observed only {receiver.signals()}")
                    else:
                        self.assertEqual(receiver.connections, [])

    def test_blocked_catalog_request(self):
        binary = self.binary()
        for allowed in [True, False]:
            with self.subTest(catalog_allowed=allowed):
                with tempfile.TemporaryDirectory() as name, Receiver() as receiver:
                    home = Path(name)
                    profile(home, receiver, telemetry=False, catalog=allowed)
                    with Session(binary, home) as session:
                        session.request("model/list", {}, allow_error=not allowed)
                    if allowed:
                        self.assertTrue(any(method == "GET" and path.split("?")[0] == "/models"
                                            for method, path in receiver.requests),
                                        "Enabled control did not request the local catalog")
                    else:
                        self.assertEqual(receiver.connections, [])

    def test_unsafe_snapshot_handling(self):
        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            outside = root / "outside"
            outside.mkdir()
            sentinel = outside / "sentinel"
            sentinel.write_bytes(b"untouched")
            valid = root / "valid"
            valid.mkdir()
            (valid / "data").write_bytes(sentinel.read_bytes())
            manifest = {"schema_version": 1, "baseline_date": "2099-12-17",
                        "files": {"data": hashlib.sha256(sentinel.read_bytes()).hexdigest()}}
            (valid / "manifest.json").write_text(json.dumps(manifest))
            (outside / "manifest.json").write_text(json.dumps(manifest))

            def verify(path):
                return subprocess.run([sys.executable, str(SCRIPTS / "frozen_snapshot.py"),
                                       str(FORK), "--verify", "--snapshot", str(path)],
                                      capture_output=True, timeout=15).returncode

            self.assertEqual(verify(valid), 0)  # A valid fixture must be usable.
            for case in ["corrupt", "unlisted", "missing", "traversal", "root-link", "manifest-link", "data-link"]:
                with self.subTest(snapshot=case):
                    target = root / case
                    if case == "root-link":
                        target.symlink_to(valid, target_is_directory=True)
                    else:
                        shutil.copytree(valid, target)
                        if case == "corrupt":
                            (target / "data").write_bytes(b"modified")
                        elif case == "unlisted":
                            (target / "extra").write_bytes(b"new")
                        elif case == "missing":
                            (target / "data").unlink()
                        elif case == "traversal":
                            bad = dict(manifest, files={"../outside/sentinel": manifest["files"]["data"]})
                            (target / "manifest.json").write_text(json.dumps(bad))
                        else:
                            path = target / ("manifest.json" if case == "manifest-link" else "data")
                            path.unlink()
                            path.symlink_to(outside / ("manifest.json" if case == "manifest-link" else "sentinel"))
                    self.assertNotEqual(verify(target), 0)
                    self.assertEqual(sentinel.read_bytes(), b"untouched")

            # Exercise acquisition through its public entry point. Only external HTTP
            # responses are fixtures; no call counts, private helpers or staging names
            # are asserted.
            repo = root / "repo"
            repo.mkdir()
            def git(*args):
                return subprocess.check_output(["git", "-C", str(repo), *args], stderr=subprocess.DEVNULL)
            git("init", "-q")
            for relative in ["codex-rs/models-manager/models.json", "announcement_tip.toml"]:
                path = repo / relative
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("fixture")
            git("add", ".")
            git("-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid", "commit", "-qm", "fixture")
            spec = importlib.util.spec_from_file_location("snapshot_fixture", SCRIPTS / "frozen_snapshot.py")
            acquisition = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(acquisition)
            commits = [{"sha": "fixture", "commit": {"committer": {"date": "2099-12-17T00:00:00Z"}}}]
            for kind in ["valid", "corrupt", "traversal", "symlink", "hardlink"]:
                with self.subTest(archive=kind):
                    archive = io.BytesIO()
                    if kind == "corrupt":
                        archive.write(b"not a gzip archive")
                    else:
                        with tarfile.open(fileobj=archive, mode="w:gz") as bundle:
                            good = tarfile.TarInfo("repo/plugins/demo/SKILL.md")
                            good.size = 4
                            bundle.addfile(good, io.BytesIO(b"safe"))
                            if kind != "valid":
                                bad = tarfile.TarInfo("repo/plugins/bad")
                                if kind == "traversal":
                                    bad.name = "repo/plugins/" + "../" * 64 + str(sentinel).lstrip("/")
                                    bad.size = 7
                                    bundle.addfile(bad, io.BytesIO(b"changed"))
                                else:
                                    bad.type = tarfile.SYMTYPE if kind == "symlink" else tarfile.LNKTYPE
                                    bad.linkname = str(sentinel)
                                    bundle.addfile(bad)
                    destination = root / ("acquired-" + kind)
                    responses = [io.BytesIO(json.dumps(commits).encode()), io.BytesIO(archive.getvalue())]
                    with patch("urllib.request.urlopen", side_effect=responses), contextlib.redirect_stdout(io.StringIO()):
                        if kind == "valid":
                            acquisition.main([str(repo), "--create", "2099-12-17", "--snapshot", str(destination)])
                        else:
                            with self.assertRaises(Exception):
                                acquisition.main([str(repo), "--create", "2099-12-17", "--snapshot", str(destination)])
                    if kind == "valid":
                        self.assertEqual(verify(destination), 0)
                    else:
                        self.assertFalse(destination.exists())
                    self.assertEqual(sentinel.read_bytes(), b"untouched")


if __name__ == "__main__":
    unittest.main()
