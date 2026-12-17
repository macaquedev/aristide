"""Build variable-length blind pairs for the local performance programme."""

import json
import wave

import numpy as np
from measure import FILENAMES, RATE, ROOT, blocks, db, loudness, table
from scipy.io import wavfile

DIR = ROOT / "music"
SOURCES = {
    "still": "Still",
    "original": "Original",
    "concert": "GrandOrgue",
    "space": "Room",
    "colour": "Voicing",
}
# Cue seconds in the prepared excerpts. End cues follow the last MIDI key.
CUES = {
    0: [("Pedal", 8), ("Voices", 16), ("Cadence", 25)],
    1: [("Echo", 5), ("Bass", 16), ("Chord", 20)],
    2: [("Melody", 6), ("Answer", 15), ("Cadence", 26)],
    3: [("Reeds", 6), ("Chords", 14), ("Cadence", 25)],
    5: [("Solo", 8), ("Bass", 24), ("Cadence", 29)],
    6: [("Pedal", 5), ("Chords", 19), ("Cadence", 31)],
}


def read(path, frames):
    rate, y = wavfile.read(path)
    assert rate == RATE and y.shape == (frames, 2) and y.dtype == np.int32, path
    return y.astype(float) / 2**31


def capture(piece, base, path):
    raw = np.fromfile(DIR / f"{piece['id']}.raw", "<f4").reshape(-1, 2).astype(float)
    assert len(raw) >= len(base) + RATE and np.isfinite(raw).all()
    # The virtual sink can idle with isolated one-bit samples. Reject any
    # larger pre-roll, and trim those bits before the first MIDI event.
    assert abs(raw).max() < 1 and abs(raw[: RATE * 3 // 4]).max() <= 1 / 32768, path

    # Estimate one lag over the whole performance from changes in energy.
    def envelope(y):
        power = blocks(y, 48)
        smooth = db(
            np.convolve(power, np.ones(20) / 20, mode="same") + power.max() * 1e-5
        )
        return smooth[40:] - smooth[:-40]

    a = envelope(base)[: piece["release"] + 400]
    b = envelope(raw)
    scores = np.array(
        [
            np.mean(a * b[k : k + len(a)])
            / np.sqrt(np.mean(a * a) * np.mean(b[k : k + len(a)] ** 2))
            for k in range(500, 800)
        ]
    )
    lag = 500 + int(scores.argmax())
    assert 500 < lag < 799 and scores.max() > 0.3, (path, lag, scores.max())
    y = raw[lag * 48 : lag * 48 + len(base)].copy()
    assert abs(y[: RATE // 4]).max() <= 1 / 32768, path
    y[: RATE // 4] = 0
    # Check for digital zero runs bracketed by substantial audio, allowing rests.
    mask = (y == 0).all(axis=1)
    edges = np.flatnonzero(np.diff(np.r_[0, mask, 0])).reshape(-1, 2)
    for start, end in edges:
        if start and end < len(y) and end - start >= 48:
            before = abs(y[max(0, start - 480) : start]).max()
            after = abs(y[end : end + 480]).max()
            assert min(before, after) < 0.001, (path, start, end)
    y[-12000:] *= np.linspace(1, 0, 12000)[:, None]
    y *= min(0.8 / abs(y).max(), 10 ** (-24 / 20) / np.sqrt(np.mean(y * y)))
    pcm = np.rint(y * 8388607).astype("<i4")
    with wave.open(str(path), "wb") as out:
        out.setparams((2, 3, RATE, 0, "NONE", ""))
        out.writeframes(pcm.view(np.uint8).reshape(-1, 4)[:, :3].tobytes())
    print(path.name, lag, round(float(scores.max()), 3), flush=True)
    return lag, round(float(scores.max()), 4)


def build_music(data, files):
    if not (DIR / "program.json").exists():
        return
    rows = []
    pieces = json.loads((DIR / "program.json").read_text())
    sources = SOURCES.copy()
    if any(DIR.glob("*-Unbent.wav")):
        # A separate offline build renders these with just the embedded
        # release bend disabled. Never offer a partial or silent experiment.
        sources["release"] = "Unbent"
    if any(DIR.glob("*-Tight.wav")):
        sources["blend"] = "Tight"
    for piece in pieces:
        i = piece["id"]
        frames = piece["duration"] * 48
        base = read(DIR / f"{i}-Still.wav", frames)
        timing = capture(piece, base, DIR / f"{i}-GrandOrgue.wav")
        stops = [FILENAMES[n - 1][:-4].split(" - ")[-2:] for n in piece["stops"]]
        registration = " · ".join(
            label
            + " "
            + ", ".join(name.replace("- ", "") for m, name in stops if m == manual)
            for label, manual in [
                ("I", "First Manual"),
                ("II", "Second Manual"),
                ("Pedal", "Pedal"),
            ]
            if any(m == manual for m, _ in stops)
        )
        track = {
            "label": piece["title"],
            "organ": piece["player"],
            "duration": piece["duration"] / 1000,
            "cues": [
                ["Opening", 0],
                *CUES[i],
                ["Release", piece["release"] / 1000 - 1],
            ],
            "registration": registration,
            "notes": len(piece["events"]) // 2,
        }
        versions = sources.copy()
        if "blend" in sources and i in (0, 6):
            versions.update(slowBase="Slow", slow="SlowTight")
            track["slowDuration"] = (piece["release"] * 2 + 6000) / 1000
        for key, source in versions.items():
            path = DIR / f"{i}-{source}.wav"
            length = (
                (piece["release"] * 2 + 6000) * 48
                if key in ("slow", "slowBase")
                else frames
            )
            y = read(path, length)
            if key == "blend":
                assert not np.array_equal(y, base)
            if key == "slow":
                assert not np.array_equal(y, read(DIR / f"{i}-Slow.wav", length))
            assert np.max(abs(y)) < 1 and np.mean(y * y) > 1e-5
            if key == "release":
                # Independent WAV gain normalisation can scale the entire take.
                # Recover that scale before testing the common attack.
                first_up = next(t for t, _, _, down in piece["events"] if not down)
                n = first_up * 48
                gain = np.sum(y[:n] * base[:n]) / np.sum(base[:n] ** 2)
                assert np.max(abs(y[:n] - base[:n] * gain)) < 5e-7, path
                assert np.max(abs(y[n:] - base[n:] * gain)) > 1e-4, path
            lufs, peak = loudness(path)
            assert np.isfinite(lufs) and peak < 0
            url = path.relative_to(ROOT).as_posix()
            files.append(url)
            power = blocks(y[-7 * RATE :], 2400)
            assert power[:20].mean() > 1e-10
            track[key] = {
                "url": url,
                "lufs": lufs,
                "decay": db(power / power[:20].mean()).round(1).tolist(),
            }
            rows.append(
                {
                    "piece": piece["title"],
                    "source": source,
                    "notes": track["notes"],
                    "seconds": length / RATE,
                    "lufs": lufs,
                    "true_peak": peak,
                    "offset_ms": timing[0] if key == "concert" else 0,
                    "envelope_similarity": timing[1] if key == "concert" else "",
                    "registration": registration,
                }
            )
        data[f"music{i}"] = track
    table("music.csv", rows)
    files.append("music.csv")
