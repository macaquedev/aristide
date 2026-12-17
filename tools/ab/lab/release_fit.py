"""Fit and evaluate a short-note release envelope on paired Aristide renders."""

import argparse
import json
from pathlib import Path

import numpy as np
from scipy.io import wavfile

HOLDS = [50, 90, 130]
GRID = [(0, k, d) for d in HOLDS for k in range(42, 85, 3)]
KNOTS = [0, 30, 70, 130, 210, 310, 410, 700]
FRAMES_MS = 48
STRIDE = 3200
START = 100


def prepare(folder, widor):
    """Write a private, isolated recital manifest for the ignored Rust renderer."""
    sets = Path("testsets").resolve()
    folder.mkdir(parents=True, exist_ok=False)
    # Bygdsiljum uses numeric flags. Normalize just the private fixture.
    bygd = sets / "BygdsiljumChurch/BygdsiljumChurch.organ"
    copy = folder.resolve() / "bygd" / bygd.name
    copy.parent.mkdir()
    for path in bygd.parent.iterdir():
        if path.is_dir():
            (copy.parent / path.name).symlink_to(path, target_is_directory=True)
    flags = bygd.read_bytes().replace(b"IsTremulant=0", b"IsTremulant=N")
    copy.write_bytes(flags.replace(b"IsTremulant=1", b"IsTremulant=Y"))

    items = []

    def add(name, path, manual, stops, piece):
        divisions = [["Pedal", []], [manual, stops], [manual, []]]
        for kind in ["ref", "long"]:
            items.append(
                {
                    "organ": str(path),
                    "piece": piece,
                    "output": f"{name}-{kind}",
                    "divisions": divisions,
                }
            )

    add(
        "TestBygd",
        copy,
        "Huvudverk",
        ["Rörflöjt 8'", "Principal 4'", "Waldflöjt 2'"],
        1,
    )
    add(
        "TestJukk",
        sets / "JukkasjarviChurchNC20250613/JukkasjarviChurchNC.organ",
        "Manual I",
        [
            "Principal 8' Bas",
            "Principal 8' Disk.",
            "Oktava 4' Bas",
            "Oktava 4' Disk.",
            "Oktava 2'",
        ],
        1,
    )
    add(
        "Pitea",
        sets / "PiteaMHS20250727/PiteaMHS_MultipleReleases.organ",
        "Huvudverk",
        ["PRINCIPAL 8'", "OKTAVA 4'", "OKTAVA 2'"],
        2,
    )

    test = GRID.copy()
    if widor:
        piece = next(p for p in json.loads(widor.read_text()) if p["id"] == 6)
        held = {}
        for t, manual, key, down in piece["events"]:
            if manual == 1 and 8000 <= t < 16400:
                if down:
                    held[key] = t
                else:
                    start = held.pop(key)
                    test.append((start - 7800, key, t - start))
        if held or len(test) != len(GRID) + 56:
            raise ValueError("Expected the local Widor sequence")
    program = []
    for piece_id, notes in enumerate([GRID, test], 1):
        events = [
            [i * STRIDE + START + offset, 1, key, down]
            for i, (_, key, hold) in enumerate(notes)
            for offset, down in [(0, 1), (hold, 0)]
        ]
        program.append(
            {
                "id": piece_id,
                "stops": [],
                "duration": len(notes) * STRIDE,
                "events": events,
            }
        )
    if widor:
        # Check articulation separately with two continuous performances.
        pitea = next(row for row in items if row["output"] == "Pitea-ref")
        phrase = test[len(GRID) :]
        for piece_id, label in [(3, "original"), (4, "longer")]:
            events = []
            for i, (at, key, hold) in enumerate(phrase):
                if label == "longer" and i + 1 < len(phrase):
                    hold = max(hold, min(120, phrase[i + 1][0] - at - 23))
                events.extend([[at, 1, key, 1], [at + hold, 1, key, 0]])
            items.append({**pitea, "piece": piece_id, "output": label})
            program.append(
                {"id": piece_id, "stops": [], "duration": 12200, "events": events}
            )
    for name, data in [("recital", items), ("program", program), ("test", test)]:
        (folder / f"{name}.json").write_text(json.dumps(data))


def read_pair(folder, name, notes):
    def read(kind):
        rate, data = wavfile.read(folder / f"{name}-{kind}.wav")
        if rate != 48000 or data.shape != (len(notes) * STRIDE * FRAMES_MS, 2):
            raise ValueError(f"Unexpected recording layout for {name}")
        return (data.astype(np.float32) / 2**31).reshape(
            len(notes), STRIDE, FRAMES_MS, 2
        )

    ref, long = read("ref"), read("long")
    for a, b, (_, key, hold) in zip(ref, long, notes):
        # A different attack, note timing or carry-over invalidates this comparison.
        if np.max(np.abs(a[START : START + hold] - b[START : START + hold])) > 1e-5:
            raise ValueError(f"{name} key {key} has a different attack")
        if np.max(np.abs(a[START : START + hold])) < 1e-5:
            raise ValueError(f"{name} key {key} is silent")
    return ref, long


def db(x):
    return 10 * np.log10(np.mean(x * x, axis=-1) + 1e-16)


def envelope(audio, notes):
    return np.stack(
        [
            db(note[START + d : START + d + 420].reshape(21, -1))
            for note, (_, _, d) in zip(audio, notes)
        ]
    )


def fit(pairs):
    # Equal weight per organ. Median over nearby 20 ms bins and keys
    # reduces the influence of beats between individual pipe recordings.
    curves = []
    centers = np.arange(10, 420, 20)
    for ref, long in pairs:
        delta = envelope(ref, GRID) - envelope(long, GRID)
        rows = []
        for hold in HOLDS:
            batch = delta[[d == hold for _, _, d in GRID]]
            rows.append(
                [0]
                + [np.median(batch[:, np.abs(centers - t) <= 20]) for t in KNOTS[1:-1]]
                + [0]
            )
        curves.append(rows)
    return np.clip(np.mean(curves, axis=0), -6, 6)


def correct(audio, notes, model):
    # Operate on each note independently before summing. A single
    # gain preserves stereo balance. The attack remains bit-identical.
    out = audio.copy()
    for note, (_, _, hold) in zip(out, notes):
        gains = [np.interp(hold, HOLDS, col) for col in model.T]
        lift = START + hold
        tail = note[lift : lift + KNOTS[-1]].reshape(-1, 2)
        t = np.arange(len(tail)) / FRAMES_MS
        tail *= 10 ** (np.interp(t, KNOTS, gains)[:, None] / 20)
    return out


def evaluate(name, pair, notes, model):
    ref, long = pair
    candidate = correct(long, notes, model)
    target = envelope(ref, notes)
    # Limit the comparison to the reference above the chosen level floor.
    anchor = np.array(
        [db(a[START + d - 40 : START + d].ravel()) for a, (_, _, d) in zip(ref, notes)]
    )
    keep = target >= anchor[:, None] - 45
    if not keep.any(axis=1).all():
        raise ValueError("Reference includes an empty tail")

    def errors(audio):
        diff = np.abs(envelope(audio, notes) - target)
        return (diff * keep).sum(axis=1) / keep.sum(axis=1)

    old, new = errors(long), errors(candidate)
    print(
        f"{name}: {old.mean():.3f} -> {new.mean():.3f} dB, {sum(new < old)}/{len(old)} closer"
    )
    return candidate


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("stage", choices=["prepare", "fit", "test"])
    parser.add_argument(
        "--widor", type=Path, help="Optional local performance program.json"
    )
    args = parser.parse_args()
    folder = args.folder
    frozen = folder / "model.json"
    if args.stage == "prepare":
        prepare(folder, args.widor)
    elif args.stage == "fit":
        training = {
            name: read_pair(folder, name, GRID) for name in ["TestJukk", "TestBygd"]
        }
        model = fit(training.values())
        for name, pair in training.items():
            evaluate(name, pair, GRID, model)
        frozen.write_text(json.dumps(model.tolist(), indent=2))
    else:
        model = np.array(json.loads(frozen.read_text()))
        notes = json.loads((folder / "test.json").read_text())
        if list(map(tuple, notes[: len(GRID)])) != GRID:
            raise ValueError("Unexpected evaluation grid")
        pair = read_pair(folder, "Pitea", notes)
        split = len(GRID)
        evaluate("Piteå", tuple(x[:split] for x in pair), GRID, model)
        if len(notes) > split:
            widor = notes[split:]
            stems = tuple(x[split:] for x in pair)
            trial = evaluate("Piteå Widor", stems, widor, model)
            for label, audio in zip("ABC", (*stems, trial)):
                mix = np.zeros((12200, FRAMES_MS, 2), dtype=np.float32)
                for note, (at, _, _) in zip(audio, widor):
                    mix[at : at + STRIDE - START] += note[START:]
                wavfile.write(folder / f"{label}.wav", 48000, mix.reshape(-1, 2))


if __name__ == "__main__":
    main()
