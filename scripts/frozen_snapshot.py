import argparse
import datetime
import hashlib
import json
from pathlib import Path
import subprocess
import tarfile
import tempfile
import urllib.request


def verify(root):
    if root.is_symlink():
        raise RuntimeError("snapshot root must not be a symlink")
    manifest_path = root / "manifest.json"
    if manifest_path.is_symlink():
        raise RuntimeError("manifest must not be a symlink")
    manifest = json.loads(manifest_path.read_text())
    if manifest.get("schema_version") != 1:
        raise RuntimeError("unsupported snapshot manifest version")
    files = manifest["files"]
    actual = set()
    for path in root.rglob("*"):
        if path.is_symlink():
            raise RuntimeError(f"symlink in snapshot: {path}")
        if path.is_file() and path != manifest_path:
            actual.add(path.relative_to(root).as_posix())
    if actual != set(files):
        raise RuntimeError(f"snapshot inventory mismatch: missing={sorted(set(files)-actual)}, extra={sorted(actual-set(files))}")
    for name, digest in files.items():
        path = Path(name)
        if path.is_absolute() or ".." in path.parts:
            raise RuntimeError("invalid manifest path")
        if hashlib.sha256((root / path).read_bytes()).hexdigest() != digest:
            raise RuntimeError(f"snapshot hash mismatch: {name}")
    print(f"Verified {len(files)} files in {root} (baseline {manifest['baseline_date']}).")


def main(argv=None):
    parser = argparse.ArgumentParser(description="Verify or vendor a dated Codex content snapshot. Never reads credentials or live account caches.")
    parser.add_argument("--create", metavar="YYYY-MM-DD", help="explicitly acquire historical public content; existing destinations are never overwritten")
    parser.add_argument("--snapshot", type=Path, help="snapshot directory; defaults to ../resources/frozen/<date> beside the fork")
    parser.add_argument("--verify", action="store_true", help="verify hashes and reject symlinks, missing files and extra files (default)")
    parser.add_argument("fork", type=Path)
    args = parser.parse_args(argv)
    if args.create and args.verify:
        parser.error("--create and --verify are mutually exclusive")
    date = args.create or "2026-12-17"
    datetime.date.fromisoformat(date)
    target = args.snapshot or args.fork.resolve().parent / "resources/frozen" / date

    if not args.create:
        verify(target)
        raise SystemExit(0)
    if target.exists():
        raise SystemExit(f"Refusing to overwrite {target}; verify it or choose a new --snapshot directory.")

    def git(*arguments):
        return subprocess.check_output(["git", "-C", str(args.fork), *arguments])

    cutoff = f"{date}T23:59:59Z"
    commit = git("log", "-1", f"--before={cutoff}", "--format=%H").decode().strip()
    if not commit:
        raise SystemExit("No matching historical Codex commit in the local repository.")
    request = urllib.request.Request(f"https://api.github.com/repos/openai/plugins/commits?until={cutoff}&per_page=1", headers={"User-Agent": "codex-frozen-snapshot"})
    with urllib.request.urlopen(request, timeout=60) as response:
        commits = json.load(response)
    if not commits:
        raise SystemExit("No matching historical plugin commit available.")
    plugin = commits[0]
    target.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".snapshot-", dir=target.parent) as temp:
        stage = Path(temp) / "snapshot"
        stage.mkdir()
        for source, name in [("codex-rs/models-manager/models.json", "models.json"), ("announcement_tip.toml", "announcement_tip.toml")]:
            (stage / name).write_bytes(git("show", f"{commit}:{source}"))
        url = f"https://api.github.com/repos/openai/plugins/tarball/{plugin['sha']}"
        with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "codex-frozen-snapshot"}), timeout=120) as response:
            with tarfile.open(fileobj=response, mode="r|gz") as archive:
                for member in archive:
                    relative = Path(*Path(member.name).parts[1:])
                    if not relative.parts or relative.parts[0] not in {"plugins", ".agents", "README.md", "LICENSE", "LICENSE.txt", "LICENSE.md"}:
                        continue
                    if relative.is_absolute() or ".." in relative.parts or member.issym() or member.islnk():
                        raise RuntimeError("unsafe archive member")
                    if member.isfile():
                        destination = stage / "plugins" / relative
                        destination.parent.mkdir(parents=True, exist_ok=True)
                        destination.write_bytes(archive.extractfile(member).read())
                        destination.chmod(0o755 if member.mode & 0o111 else 0o644)
        manifest = {
            "schema_version": 1,
            "baseline_date": date,
            "sources": {
                "codex": {"commit": commit, "timestamp": git("show", "-s", "--format=%cI", commit).decode().strip()},
                "plugins": {"url": "https://github.com/openai/plugins", "commit": plugin["sha"], "timestamp": plugin["commit"]["committer"]["date"]},
            },
            "unavailable": ["account_installed_plugin_inventory", "cloud_skills", "cloud_plugins", "managed_configuration", "apps_tool_catalog", "connector_directory", "connector_metadata", "workspace_routing", "pet_assets", "mcp_tool_catalog", "feature_evaluations", "account_preferences", "third_party_marketplaces"],
            "files": {p.relative_to(stage).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(stage.rglob("*")) if p.is_file()},
        }
        (stage / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
        verify(stage)
        # Rename is deliberately not allowed to replace a nonempty existing snapshot.
        if target.exists():
            raise RuntimeError("snapshot destination appeared during acquisition")
        stage.rename(target)
    print(f"Created {target}. Review and commit it explicitly; no runtime configuration was modified.")

if __name__ == "__main__":
    main()
