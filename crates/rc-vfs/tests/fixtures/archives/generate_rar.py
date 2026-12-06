"""Regenerate committed RAR fixtures; only generation requires RARLAB's `rar` on PATH.

RAR5 fixtures use the independent reference compressor. RAR4 stored fixtures are written
from the public header layout, since current rar versions no longer create RAR4 archives.
Passwords are test-only: `test-password`. Runtime tests need no external programs.
"""

from pathlib import Path
import os
import struct
import subprocess
import tempfile
import zlib

HERE = Path(__file__).resolve().parent
MTIME = 1715949296


def header(kind, flags, body):
    data = struct.pack("<BHH", kind, flags, 7 + len(body)) + body
    return struct.pack("<H", zlib.crc32(data) & 0xFFFF) + data


def rar4(name, entries):
    archive = bytearray(b"Rar!\x1a\x07\x00")
    archive += header(0x73, 0, bytes(6))
    for stored, data in entries:
        encoded = stored.encode("ascii")
        body = struct.pack(
            "<IIBIIBBHI", len(data), len(data), 3, zlib.crc32(data),
            0, 20, 0x30, len(encoded), 0o100644,
        ) + encoded
        archive += header(0x74, 0x8000, body) + data
    archive += header(0x7B, 0, b"")
    (HERE / name).write_bytes(archive)


rar4("stored-rar4.rar", [("docs/hello.txt", b"hello rar4\n"), ("empty.txt", b"")])
rar4("unsafe-rar4.rar", [("../escape.txt", b"unsafe"), ("/absolute.txt", b"unsafe")])

with tempfile.TemporaryDirectory() as temp:
    root = Path(temp)
    (root / "docs").mkdir()
    (root / "docs/hello.txt").write_bytes(b"hello rar5\n")
    (root / "first.bin").write_bytes(b"first pattern\n" * 65536)
    (root / "second.bin").write_bytes(b"second pattern\n" * 65536)
    (root / "empty.txt").write_bytes(b"")
    (root / "link.txt").symlink_to("docs/hello.txt")
    for path in root.rglob("*"):
        os.utime(path, (MTIME, MTIME), follow_symlinks=False)
    cases = [
        ("solid-rar5.rar", ["-s", "-ol"], ["docs", "empty.txt", "first.bin", "second.bin", "link.txt"]),
        ("encrypted-rar5.rar", ["-ptest-password"], ["docs/hello.txt"]),
        ("encrypted-header-rar5.rar", ["-hptest-password"], ["docs/hello.txt"]),
    ]
    for name, options, files in cases:
        output = HERE / name
        if output.exists():
            output.unlink()
        subprocess.run(
            ["rar", "a", "-idq", "-m3", "-md1m", "-r", *options, str(output), *files],
            cwd=root, check=True,
        )
