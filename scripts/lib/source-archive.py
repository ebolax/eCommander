#!/usr/bin/env python3
"""Package current Git working-tree sources without build outputs or local credentials."""

import os
from pathlib import Path, PurePosixPath
import stat
import subprocess
import sys
import zipfile


EXCLUDED_DIRS = {
    ".git", ".agents", ".codex", ".claude", ".aws", ".ssh", ".gnupg",
    "target", "artifacts", "node_modules", "__pycache__",
}
LOCAL_DATA_DIRS = {"org.ebolax.ecommander", "data"}
PRIVATE_SUFFIXES = {".pem", ".key", ".p12", ".pfx", ".db", ".sqlite", ".sqlite3"}


def excluded(name):
    """Test fixtures remain source material; developer credentials and runtime data do not."""
    parts = PurePosixPath(name).parts
    if any(part in EXCLUDED_DIRS or part.endswith(".app") for part in parts):
        return True
    if parts[0] in LOCAL_DATA_DIRS:
        return True
    leaf = parts[-1]
    if leaf in {".DS_Store", "YAPILACAK.md"} or leaf == ".env" or leaf.startswith(".env."):
        return True
    if "fixtures" in parts:
        return False
    return (
        Path(leaf).suffix.lower() in PRIVATE_SUFFIXES
        or leaf.endswith((".db-wal", ".db-shm", ".sqlite-wal", ".sqlite-shm"))
        or leaf in {"id_rsa", "id_ed25519", "id_ecdsa", "id_dsa"}
    )


def source_archive(root, target, version):
    root = Path(root).resolve()
    target = Path(target)
    if not version or any(c not in "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ.-+" for c in version):
        raise ValueError("invalid source archive version")
    listing = subprocess.check_output(
        ["git", "-C", str(root), "ls-files", "--cached", "--others", "--exclude-standard", "-z"]
    )
    names = sorted(set(os.fsdecode(name) for name in listing.split(b"\0") if name))
    prefix = f"eCommander-{version}"
    with zipfile.ZipFile(target, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
        for name in names:
            relative = PurePosixPath(name)
            if relative.is_absolute() or ".." in relative.parts:
                raise ValueError(f"source path escapes checkout: {name}")
            if excluded(name):
                continue
            path = root / name
            if not path.parent.resolve().is_relative_to(root):
                raise ValueError(f"source parent escapes checkout: {name}")
            try:
                mode = path.lstat().st_mode
            except FileNotFoundError:
                continue  # A tracked file deleted in the working tree must stay deleted.
            member = f"{prefix}/{relative.as_posix()}"
            if stat.S_ISLNK(mode):
                link = os.readlink(path)
                if not path.resolve().is_relative_to(root):
                    raise ValueError(f"source symlink escapes checkout: {name}")
                info = zipfile.ZipInfo(member)
                info.create_system = 3
                info.external_attr = (stat.S_IFLNK | 0o777) << 16
                archive.writestr(info, os.fsencode(link))
            elif stat.S_ISREG(mode):
                archive.write(path, member)  # Keep executable modes for build scripts.
            else:
                raise ValueError(f"unsupported source entry: {name}")
        if not archive.namelist():
            raise ValueError("no source files to package")


if __name__ == "__main__":
    try:
        source_archive(*sys.argv[1:])
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        print(f"source archive failed: {error}", file=sys.stderr)
        sys.exit(1)
