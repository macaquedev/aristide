"""Export the fixed audition.rs passage as standard MIDI for external comparisons."""

import struct
import sys
from pathlib import Path
from zipfile import ZipFile

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from make_midi import write_varlen


def score(root, ch):
    ev = []

    def note(a, h, k):
        ev.extend([(a, 1, k + root), (a + h, 0, k + root)])

    note(100, 1550, 12)
    for a, h in [(2150, 100), (2390, 190), (2630, 340)]:
        note(a, h, 12)
    for j, k in enumerate([7, 12, 14, 15, 19, 17, 15, 14, 12]):
        note(3300 + j * 300, 600 if j == 8 else 324, k)
    for a, h, keys in [
        (6700, 1100, [0, 7, 15, 19]),
        (7850, 1100, [5, 8, 12, 17]),
        (9000, 1100, [7, 11, 14, 17]),
        (10150, 2250, [0, 7, 12, 16]),
    ]:
        for k in keys:
            note(a, h, k)
    tr = bytearray(b"\0\xff\x51\3\x07\xa1\x20")
    last = 0
    for t, on, k in sorted(ev):
        tr += write_varlen(t - last) + bytes(
            [(0x90 if on else 0x80) + ch, k, 100 if on else 0]
        )
        last = t
    tr += write_varlen(19000 - last) + b"\xff\x2f\0"
    return (
        b"MThd"
        + struct.pack(">IHHH", 6, 0, 1, 500)
        + b"MTrk"
        + struct.pack(">I", len(tr))
        + tr
    )


def pack(folder):
    tracks = [
        s
        for s in (folder / "original/Tracks.txt").read_text().splitlines()
        if " | base key " in s
    ]
    assert len(tracks) == 32
    instructions = """Aristide | Comparison scores
01–23 GrandOrgue demo V1, channels 1 pedal, 2 first manual, 3 second manual.
24–32 Solignac orig, channel 1 manual. Choose the original definition in Hauptwerk.
Clear stops and couplers. Draw only the stops listed. Open all shutters.
Use recorded tuning, stereo 48 kHz, all release layers, no added room or EQ.
Record from MIDI time zero through 19 seconds. Final keys lift at 12.4 s.
Leave peak headroom. Note the version, loading settings, pitch and wind settings.
These files contain notes only. No organ samples or registration messages.

"""
    with ZipFile(folder / "scores.zip", "w") as out:
        for i, track in enumerate(tracks, 1):
            label, key, _, stops = track.split(" | ")
            channel = 0 if i <= 7 or i > 23 else 1 if i <= 15 else 2
            data = score(int(key.split()[-1]), channel)
            name = f"{i:02d}.mid"
            captured = folder / "midi" / name
            if captured.exists():
                assert captured.read_bytes() == data, name
            out.writestr(name, data)
            instructions += f"{name}  {label[:-4]}  |  {key}  |  {stops}\n"
        out.writestr("Registrations.txt", instructions)


if __name__ == "__main__":
    pack(Path("reference/Lab"))
