"""Generate committed multipart fixtures with independent zip, 7zz and rar tools.

Only regeneration needs these programs; automated tests read the committed volumes.
RAR4 stored volumes follow the public header layout and are checked by reference UnRAR.
All encrypted fixtures use the test-only password `secret`.
"""
from pathlib import Path
import struct
import shutil
import subprocess
import tempfile
import zlib

HERE = Path(__file__).resolve().parent / "multipart"
PAYLOAD = bytes((i * 73 + i // 251) % 256 for i in range(180_000))


def run(args, cwd):
    subprocess.run(args, cwd=cwd, check=True, stdout=subprocess.DEVNULL, stdin=subprocess.DEVNULL)


def prepare(case):
    out = HERE / case
    out.mkdir(parents=True, exist_ok=True)
    for path in out.glob("data.*"):
        path.unlink()
    return out


def header(kind, flags, body):
    data = struct.pack("<BHH", kind, flags, 7 + len(body)) + body
    return struct.pack("<H", zlib.crc32(data) & 0xFFFF) + data


def zip64_fixture():
    """Promote the reference ZIP's directory and local offsets to ZIP64 without changing data."""
    source = HERE / "zip"
    out = prepare("zip64")
    for path in source.glob("data.z*"):
        if path.suffix != ".zip":
            shutil.copyfile(path, out / path.name)
    data = (source / "data.zip").read_bytes()
    at = data.rfind(b"PK\x05\x06")
    end = bytearray(data[at:])
    disk, cd_disk, count_disk, count, size, start = struct.unpack_from("<HHHHII", end, 4)
    assert disk == cd_disk
    directory = bytearray()
    cursor = start
    for _ in range(count):
        fixed = bytearray(data[cursor:cursor + 46])
        assert fixed[:4] == b"PK\x01\x02"
        n, e, c = struct.unpack_from("<HHH", fixed, 28)
        name = data[cursor + 46:cursor + 46 + n]
        extra = data[cursor + 46 + n:cursor + 46 + n + e]
        comment = data[cursor + 46 + n + e:cursor + 46 + n + e + c]
        offset = struct.unpack_from("<I", fixed, 42)[0]
        entry_disk = struct.unpack_from("<H", fixed, 34)[0]
        extra += struct.pack("<HHQI", 1, 12, offset, entry_disk)
        struct.pack_into("<HH", fixed, 30, len(extra), c)
        struct.pack_into("<H", fixed, 6, 45)
        struct.pack_into("<H", fixed, 34, 0xFFFF)
        struct.pack_into("<I", fixed, 42, 0xFFFFFFFF)
        directory += fixed + name + extra + comment
        cursor += 46 + n + e + c
    record_at = start + len(directory)
    record = b"PK\x06\x06" + struct.pack("<QHHIIQQQQ", 44, 45, 45, disk, cd_disk, count_disk, count, len(directory), start)
    locator = b"PK\x06\x07" + struct.pack("<IQI", disk, record_at, disk + 1)
    struct.pack_into("<HHHHII", end, 4, 0xFFFF, 0xFFFF, 0xFFFF, 0xFFFF, 0xFFFFFFFF, 0xFFFFFFFF)
    (out / "data.zip").write_bytes(data[:start] + directory + record + locator + end)
    run(["7zz", "t", str(out / "data.zip")], HERE)


with tempfile.TemporaryDirectory() as temp:
    root = Path(temp)
    (root / "docs").mkdir()
    (root / "docs/readme.txt").write_bytes(b"multipart fixture\n")
    (root / "payload.bin").write_bytes(PAYLOAD)
    for case, encrypted in [("zip", False), ("zip-encrypted", True)]:
        out = prepare(case)
        run(["zip", "-q", "-0", "-r", "-s", "64k", *(["-P", "secret"] if encrypted else []), str(out / "data.zip"), "docs", "payload.bin"], root)
    for case, encrypted in [("7z", False), ("7z-encrypted", True)]:
        out = prepare(case)
        run(["7zz", "a", "-mx=0", "-v64k", *(["-psecret", "-mhe=on"] if encrypted else []), str(out / "data.7z"), "docs", "payload.bin"], root)
    for case, encrypted in [("rar5", False), ("rar5-encrypted", True)]:
        out = prepare(case)
        run(["rar", "a", "-idq", "-m0", "-v64k", "-r", *(["-hpsecret"] if encrypted else []), str(out / "data.rar"), "docs", "payload.bin"], root)

out = prepare("rar4")
chunks = [PAYLOAD[i:i + 60_000] for i in range(0, len(PAYLOAD), 60_000)]
for index, chunk in enumerate(chunks):
    more = index + 1 < len(chunks)
    name = b"payload.bin"
    crc = zlib.crc32(chunk if more else PAYLOAD)
    body = struct.pack("<IIBIIBBHI", len(chunk), len(PAYLOAD), 3, crc, 0, 20, 0x30, len(name), 0o100644) + name
    data = b"Rar!\x1a\x07\x00" + header(0x73, 1 | (0x100 if index == 0 else 0), bytes(6))
    data += header(0x74, 0x8000 | (1 if index else 0) | (2 if more else 0), body) + chunk
    data += header(0x7B, 1 if more else 0, b"")
    (out / ("data.rar" if index == 0 else f"data.r{index - 1:02}")).write_bytes(data)
run(["rar", "t", "-idq", str(out / "data.rar")], HERE)
zip64_fixture()
