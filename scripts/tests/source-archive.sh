#!/usr/bin/env bash
# Exercise working-tree source exports, permissions, fixtures and unsafe links.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
python3 -I - "$ROOT/scripts/lib/source-archive.py" <<'PY'
import importlib.util
import os
from pathlib import Path
import stat
import subprocess
import sys
import tempfile
import zipfile

sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("source_archive", sys.argv[1])
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)
with tempfile.TemporaryDirectory() as scratch:
    root = Path(scratch) / "repo"
    root.mkdir()
    def git(*args):
        subprocess.run(["git", "-C", str(root), *args], check=True, capture_output=True)
    def write(name, text):
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        return path
    git("init", "-q")
    write(".gitignore", "/target/\n/artifacts/\n")
    write("main.rs", "old")
    write("removed.rs", "deleted")
    write(".env", "secret")
    git("add", "-A")
    git("-c", "user.name=test", "-c", "user.email=test@example.invalid", "commit", "-qm", "fixture")
    write("main.rs", "current")
    (root / "removed.rs").unlink()
    write("new.rs", "new")
    write("scripts/build.sh", "#!/bin/sh\n").chmod(0o755)
    write("target/debug/binary", "build")
    write("artifacts/old.zip", "build")
    write("credentials.pem", "secret")
    write("data/state.sqlite3", "private")
    write(".aws/credentials", "private")
    write("tests/fixtures/key.pem", "fixture")
    os.symlink("main.rs", root / "source-link")
    target = Path(scratch) / "1.0.0.zip"
    module.source_archive(root, target, "1.0.0")
    with zipfile.ZipFile(target) as archive:
        prefix = "eCommander-1.0.0/"
        names = {name.removeprefix(prefix) for name in archive.namelist()}
        assert names == {".gitignore", "main.rs", "new.rs", "scripts/build.sh", "tests/fixtures/key.pem", "source-link"}, names
        assert archive.read(prefix + "main.rs") == b"current"
        assert archive.getinfo(prefix + "scripts/build.sh").external_attr >> 16 & stat.S_IXUSR
        assert stat.S_ISLNK(archive.getinfo(prefix + "source-link").external_attr >> 16)
        assert archive.read(prefix + "source-link") == b"main.rs"
    os.symlink("/etc/passwd", root / "external-link")
    try:
        module.source_archive(root, target, "1.0.0")
    except ValueError as error:
        assert "symlink escapes checkout" in str(error)
    else:
        raise AssertionError("external source symlink accepted")
print("source-archive: working tree, exclusions, executable modes and symlinks passed")
PY
