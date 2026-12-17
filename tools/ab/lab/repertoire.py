"""Extract notes from private SCPOP performance files and prepare both players."""

import json
from pathlib import Path

import mido

ROOT = Path("reference/Lab/music")
# Source, start, end, title, player, draw numbers in the demo audition list.
PROGRAM = [
    (
        0,
        320.18,
        360,
        "Bach · Fugue in G minor, BWV 542",
        "R. Diodati",
        [1, 3, 6, 8, 12, 13, 16, 18, 19],
    ),
    (2, 169.35, 205, "Bach · Wachet auf, BWV 645", "R. Diodati", [2, 4, 9, 11, 16, 21]),
    (
        3,
        771,
        807,
        "Franck · Choral III in A minor",
        "R. Diodati",
        [1, 2, 3, 5, 8, 9, 10, 12, 13, 16, 17, 18, 20, 21, 22],
    ),
    (
        5,
        438.7,
        477,
        "Franck · Cantabile in B major",
        "A. Amici",
        [2, 4, 9, 11, 16, 17, 20],
    ),
    (
        6,
        290,
        335,
        "Widor · Toccata from Symphony V",
        "W. Shattuck · sequenced",
        [1, 3, 5, 6, 8, 9, 10, 12, 13, 16, 17, 18, 19, 20, 21, 22],
    ),
    (
        1,
        16,
        48,
        "Bach · Toccata in D minor, BWV 565",
        "R. Diodati",
        [1, 3, 5, 8, 9, 10, 12, 13, 14],
    ),
]


def prepare(i, start, end, title, player, stops):
    events = []
    held = set()
    t = 0
    for msg in mido.MidiFile(ROOT / f"piece{i}.mid", clip=True):
        t += msg.time
        if not start <= t < end or msg.type not in ("note_on", "note_off"):
            continue
        manual = (msg.channel + 1) % 3
        if i == 2 and manual:
            manual = 3 - manual
        key = msg.note
        if not 36 <= key <= (67 if manual == 0 else 96):
            continue
        down = msg.type == "note_on" and msg.velocity > 0
        if down == ((manual, key) in held):
            continue
        if down:
            held.add((manual, key))
        else:
            held.remove((manual, key))
        events.append((round(t * 1000), manual, key, int(down)))
    assert not held, (title, held)
    origin = events[0][0] - 350
    events = [(ms - origin, m, k, v) for ms, m, k, v in events]
    release = events[-1][0]
    duration = release + 6000
    midi = mido.MidiFile(type=0, ticks_per_beat=500)
    tr = midi.add_track()
    last = 0
    for ms, m, k, v in events:
        tr.append(
            mido.Message(
                "note_on" if v else "note_off",
                channel=m,
                note=k,
                velocity=100 * v,
                time=ms - last,
            )
        )
        last = ms
    tr.append(mido.MetaMessage("end_of_track", time=duration - last))
    midi.save(ROOT / f"{i}.mid")
    print(
        i,
        title,
        duration,
        len(events) // 2,
        [sum(m == j and v for _, m, _, v in events) for j in range(3)],
    )
    return {
        "id": i,
        "title": title,
        "player": player,
        "stops": stops,
        "duration": duration,
        "release": release,
        "events": events,
    }


if __name__ == "__main__":
    (ROOT / "program.json").write_text(json.dumps([prepare(*row) for row in PROGRAM]))
