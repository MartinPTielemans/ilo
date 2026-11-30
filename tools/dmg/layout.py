#!/usr/bin/env python3
import os
import plistlib
import struct
import sys

WINDOW = (640, 400)
APP_AT = (176, 170)
APPLICATIONS_AT = (464, 170)
ICON_SIZE = 128
TEXT_SIZE = 13
BACKGROUND = ".background/background.tiff"

MAC_EPOCH = 2082844800


def alias(volume, name, path):
    full = os.path.join(volume, path)
    folder, filename = os.path.split(path)
    voldate = int(os.stat(volume).st_birthtime) + MAC_EPOCH
    crdate = int(os.stat(full).st_birthtime) + MAC_EPOCH
    folder_cnid = os.stat(os.path.join(volume, folder)).st_ino
    cnid = os.stat(full).st_ino

    def pascal(s, size):
        b = s.replace(":", "/").encode()
        return bytes([len(b)]) + b.ljust(size - 1, b"\0")

    def tag(t, data):
        return struct.pack(">hH", t, len(data)) + data + (b"\0" if len(data) & 1 else b"")

    def utf16(s):
        b = s.encode("utf-16-be")
        return struct.pack(">H", len(b) // 2) + b

    body = struct.pack(">h", 0)
    body += pascal(name, 28) + struct.pack(">I", voldate) + b"H+" + struct.pack(">h", 0)
    body += struct.pack(">I", folder_cnid) + pascal(filename, 64)
    body += struct.pack(">II", cnid, crdate) + b"\0" * 8
    body += struct.pack(">hhI", -1, -1, 0) + b"\0" * 12
    body += tag(0, folder.encode())
    body += struct.pack(">hHQhHQ", 16, 8, voldate << 16, 17, 8, crdate << 16)
    body += tag(1, struct.pack(">I", folder_cnid))
    body += tag(2, f"{name}:{folder}:\0{filename}".encode())
    body += tag(14, utf16(filename))
    body += tag(15, utf16(name))
    body += tag(18, f"/{path}".encode())
    body += tag(19, f"/Volumes/{name}".encode())
    body += struct.pack(">hH", -1, 0)
    return struct.pack(">4shh", b"\0" * 4, 8 + len(body), 2) + body


def record(filename, code, kind, value):
    out = struct.pack(">I", len(filename)) + filename.encode("utf-16-be") + code + kind
    if kind == b"long":
        return out + struct.pack(">I", value)
    if kind == b"type":
        return out + value
    if kind == b"blob":
        return out + struct.pack(">I", len(value)) + value
    raise ValueError(kind)


def iloc(point):
    return struct.pack(">IIII", point[0], point[1], 0xFFFFFFFF, 0xFFFF0000)


def store(records):
    records = sorted(records, key=lambda r: (r[0].lower(), r[1]))
    leaf = struct.pack(">II", 0, len(records)) + b"".join(record(*r) for r in records)
    if len(leaf) > 4096:
        raise ValueError("the records don't fit in one leaf")
    dsdb = struct.pack(">IIIII", 2, 0, len(records), 1, 0x1000)
    used = {5: 32, 11: 2048, 12: 4096}
    blocks = [2048 | 11, 32 | 5, 4096 | 12]
    root = struct.pack(">II", len(blocks), 0) + struct.pack(">256I", *blocks, *[0] * 253)
    root += struct.pack(">IB4sI", 1, 4, b"DSDB", 1)
    for width in range(32):
        free = [] if width < 5 or width > 30 or width in used else [1 << width]
        root += struct.pack(f">I{len(free)}I", len(free), *free)
    image = bytearray(4 + 4096 + 4096)
    header = struct.pack(">I4sIII", 1, b"Bud1", 2048, 2048, 2048)
    image[0 : len(header)] = header
    image[20:36] = bytes.fromhex("0000100c000000870000200b00000000")
    for offset, data in ((2048, root), (32, dsdb), (4096, leaf)):
        image[4 + offset : 4 + offset + len(data)] = data
    return bytes(image)


def main():
    volume, name, app = sys.argv[1:4]
    window = {
        "WindowBounds": "{{200, 120}, {%d, %d}}" % (WINDOW[0], WINDOW[1] + 28),
        "ShowToolbar": False,
        "ShowSidebar": False,
        "ShowPathbar": False,
        "ShowStatusBar": False,
        "ShowTabView": False,
        "ContainerShowSidebar": False,
        "PreviewPaneVisibility": False,
        "SidebarWidth": 0,
    }
    icons = {
        "viewOptionsVersion": 1,
        "backgroundType": 2,
        "backgroundImageAlias": alias(volume, name, BACKGROUND),
        "backgroundColorRed": 1.0,
        "backgroundColorGreen": 1.0,
        "backgroundColorBlue": 1.0,
        "iconSize": float(ICON_SIZE),
        "textSize": float(TEXT_SIZE),
        "labelOnBottom": True,
        "showIconPreview": True,
        "showItemInfo": False,
        "arrangeBy": "none",
        "gridSpacing": 100.0,
        "gridOffsetX": 0.0,
        "gridOffsetY": 0.0,
        "scrollPositionX": 0.0,
        "scrollPositionY": 0.0,
    }
    binary = plistlib.FMT_BINARY
    records = [
        (".", b"bwsp", b"blob", plistlib.dumps(window, fmt=binary)),
        (".", b"icvp", b"blob", plistlib.dumps(icons, fmt=binary)),
        (".", b"icvl", b"type", b"icnv"),
        (".", b"vSrn", b"long", 1),
        (app, b"Iloc", b"blob", iloc(APP_AT)),
        ("Applications", b"Iloc", b"blob", iloc(APPLICATIONS_AT)),
    ]
    with open(os.path.join(volume, ".DS_Store"), "wb") as f:
        f.write(store(records))


if __name__ == "__main__":
    main()
