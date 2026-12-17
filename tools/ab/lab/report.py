"""Compile local WAV measurements and reader probes into the listening room."""

import csv
import hashlib
import json
import re
from collections import defaultdict
from pathlib import Path
from statistics import median

from controls import audit
from measure import ROOT, STUDIES, blocks, db, read
from music import build_music
from score import pack


def rows(name):
    with (ROOT / (name + ".csv")).open() as f:
        return list(csv.DictReader(f))


def reader_stats():
    groups = defaultdict(list)
    for row in rows("pipes"):
        groups[float(row["rate"])].append(row)
    stats = []
    for speed, group in sorted(groups.items()):
        errors = [
            [float(r[key]) for r in group]
            for key in ("Aristide", "GO polyphase", "GO linear")
        ]
        stats.append(
            [
                speed,
                *(round(median(e), 1) for e in errors),
                sum(a < b for a, b in zip(*errors[:2], strict=True)),
                len(group),
            ]
        )
    return stats


def build():
    audit()
    pack(ROOT)
    data = {}
    files = ["scores.zip", "pipes.csv", "tones.csv", "go-timing.csv", "controls.csv"]
    for study in [*STUDIES, "go"]:
        files.append(study + ".csv")
        for r in rows(study):
            name = r["file"]
            assert Path(name).name == name and name.endswith(".wav")
            path = study + "/" + name
            assert hashlib.sha256((ROOT / path).read_bytes()).hexdigest() == r["sha256"]
            if study == "repeat":
                assert r["sha256"] == data[r["track"]]["original"]["hash"]
                continue
            files.append(path)
            _, organ, manual, stop = name[:-4].split(" - ", 3)
            stop = re.sub(r"^\d{4}[ _]", "", stop).replace("- ", "").replace("'", "′")
            prefix = {
                "Pedal": "Pedal",
                "First Manual": "I",
                "Second Manual": "II",
                "Hauptwerk": "Solignac",
            }[manual]
            take = data.setdefault(
                r["track"], {"label": f"{prefix} · {stop}", "organ": organ}
            )
            y = read(ROOT / path)
            power = blocks(y[48 * 11400 :], 2400)
            take[study] = {
                "decay": db(power / power[:20].mean()).round(1).tolist(),
                "url": path,
                "hash": r["sha256"],
                "same": r["identical"] == "True",
                **{
                    k: float(r[k])
                    for k in (
                        "lufs",
                        "true_peak",
                        "treble_db",
                        "side_mid_db",
                        "tail_ms",
                        "release_db",
                        "residual_db",
                    )
                },
            }
    assert len(data) == 32 and all(len(rows(s)) == 32 for s in STUDIES)
    controls = rows("controls")
    deltas = []
    for field, title in [
        ("treble_db", "Treble, dB"),
        ("side_mid_db", "Side / mid, dB"),
        ("release_db", "Release, dB"),
        ("tail_ms", "Decay, ms"),
    ]:
        deltas.append(
            [
                title,
                *(
                    round(
                        median(
                            abs(float(r["go_minus_" + other + "_" + field]))
                            for r in controls
                        ),
                        3,
                    )
                    for other in ["aristide", "pilot"]
                ),
            ]
        )
    build_music(data, files)
    model = json.dumps(
        {
            "takes": data,
            "controls": deltas,
            "readers": reader_stats(),
            "files": [p for p in files if p.endswith(".csv")],
        },
        allow_nan=False,
    ).replace("<", "\\u003c")
    template = Path(__file__).with_name("player.html").read_text()
    (ROOT / "index.html").write_text(template.replace("/*DATA*/", model))
    (ROOT / "public.json").write_text(json.dumps(["index.html", *files]))
    print(len(files), "assets")


if __name__ == "__main__":
    build()
