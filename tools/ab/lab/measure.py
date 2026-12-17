"""Measure audition WAVs, export per-clip evidence and prepare GrandOrgue captures."""

import csv
import hashlib
import json
import re
import subprocess
import sys
import wave
from pathlib import Path

import numpy as np
from scipy.io import wavfile

ROOT = Path("reference/Lab")
RATE = 48000
STUDIES = [
    "original",
    "repeat",
    "still",
    "wind",
    "action",
    "voicing",
    "expression",
    "room",
    "pitch",
]
FILENAMES = (ROOT / "original/Listen.m3u8").read_text().splitlines()


def read(path):
    rate, y = wavfile.read(path)
    assert rate == RATE and y.shape == (19 * RATE, 2) and y.dtype == np.int32, path
    return y.astype(float) / 2**31


def db(power):
    return 10 * np.log10(np.maximum(power, 1e-15))


def blocks(samples, size):
    return np.mean(
        samples[: len(samples) // size * size].reshape(-1, size, 2) ** 2, axis=(1, 2)
    )


def align(x, y):
    # Fit one constant offset to the whole passage at 1 ms resolution.
    # Use changes in smoothed log energy over 40 ms. Ignore pre-roll, final decay
    # and the very first attack. Never shift individual notes or stretch.
    def envelope(z):
        e = blocks(z, 48)
        level = db(np.convolve(e, np.ones(20) / 20, mode="same") + e.max() * 1e-5)
        return level[40:] - level[:-40]

    a, b = envelope(x)[1500:12800], envelope(y)
    scores = []
    for i in range(400, 900):
        part = b[1500 + i : 12800 + i]
        scores.append(
            np.mean(a * part) / np.sqrt(np.mean(a * a) * np.mean(part * part))
        )
    delay = 400 + int(np.argmax(scores))
    assert 400 < delay < 899 and max(scores) > 0.3, (delay, max(scores))
    return delay, round(max(scores), 4)


def prepare(folder, destination):
    out = ROOT / destination
    out.mkdir(exist_ok=True)
    timing = []
    for path in sorted((ROOT / folder).glob("*.raw")):
        i = int(path.stem)
        name = FILENAMES[i - 1]
        y = np.fromfile(path, "<f4").reshape(-1, 2).astype(float)
        if len(y) < 20 * RATE:
            continue
        assert np.isfinite(y).all() and abs(y).max() < 1
        x = read(ROOT / "still" / name)
        delay, score = align(x, y)
        z = y[delay * 48 : delay * 48 + len(x)].copy()
        # Same 250 ms closing fade as the offline output.
        z[-12000:] *= np.arange(11999, -1, -1)[:, None] / 12000
        gain = min(0.8 / abs(z).max(), 10 ** (-24 / 20) / np.sqrt(np.mean(z * z)))
        timing.append(
            {
                "track": i,
                "offset_ms": delay,
                "envelope_similarity": score,
                "gain_db": round(20 * np.log10(gain), 2),
                "preroll_db": round(db(np.mean(z[:2400] ** 2) / np.mean(z * z)), 2),
            }
        )
        data = np.rint(z * gain * 8388607).astype("<i4")
        with wave.open(str(out / name), "wb") as f:
            f.setparams((2, 3, RATE, 0, "NONE", ""))
            f.writeframes(data.view(np.uint8).reshape(-1, 4)[:, :3].tobytes())
    table(destination + "-timing.csv", timing)


def table(name, rows):
    with (ROOT / name).open("w", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)


def loudness(path):
    # Ask FFmpeg for integrated loudness with gating and true peak.
    log = subprocess.run(
        [
            "ffmpeg",
            "-nostdin",
            "-hide_banner",
            "-nostats",
            "-i",
            str(path),
            "-af",
            "ebur128=peak=true",
            "-f",
            "null",
            "-",
        ],
        capture_output=True,
        check=True,
        text=True,
    ).stderr.split("Summary:")[-1]
    lufs = float(re.search(r"I:\s+([-\d.]+) LUFS", log)[1])
    peak = float(re.search(r"Peak:\s+([-\d.]+) dBFS", log)[1])
    return lufs, peak


def measure(path, y):
    lufs, peak = loudness(path)
    # Fixed sustained window and final chord use the same written keys.
    held = y[28800:76800]
    spectrum = (
        abs(np.fft.rfft(held * np.hanning(len(held))[:, None], axis=0)) ** 2
    ).sum(axis=1)
    z = y[round(6.7 * RATE) : round(12.4 * RATE)]
    frames = z.reshape(-1, 4800, 2)
    bins = (
        abs(np.fft.rfft(frames * np.hanning(4800)[None, :, None], axis=1)) ** 2
    ).sum(axis=2)
    colour = np.median(db(bins[:, 200:800].sum(axis=1) / bins[:, 10:200].sum(axis=1)))
    side = db(np.sum((z[:, 0] - z[:, 1]) ** 2) / np.sum((z[:, 0] + z[:, 1]) ** 2))
    tail = y[round(12.4 * RATE) :]
    end = np.mean(z[-RATE:] ** 2)
    assert end > 1e-10 and np.isfinite(colour)
    # End of the last 50 ms block at least -20 dB relative to held chord.
    above = np.flatnonzero(blocks(tail, 2400) >= end * 0.01)
    return {
        "lufs": lufs,
        "true_peak": peak,
        "rms": round(db(np.mean(y * y)), 3),
        "strongest_hz": int(np.argmax(spectrum)),
        "treble_db": round(colour, 3),
        "side_mid_db": round(side, 3),
        "tail_ms": 50 * (int(above[-1]) + 1) if len(above) else 0,
        "release_db": round(db(np.mean(tail[:RATE] ** 2) / end), 3),
    }


def analyse(studies):
    cache_dir = ROOT / "metrics"
    cache_dir.mkdir(exist_ok=True)
    for study in studies:
        results = []
        for i, name in enumerate(FILENAMES, 1):
            path = ROOT / study / name
            if not path.exists():
                if study in STUDIES:
                    raise FileNotFoundError(path)
                continue
            digest = hashlib.sha256(path.read_bytes()).hexdigest()
            cache = cache_dir / (digest + ".json")
            y = read(path)
            if not cache.exists():
                cache.write_text(json.dumps(measure(path, y), allow_nan=False))
            reference = "still" if study in ("go", "pilot") else "original"
            x = read(ROOT / reference / name)
            row = dict(
                track=i,
                study=study,
                file=name,
                **json.loads(cache.read_text()),
                reference=reference,
                identical=bool(np.array_equal(x, y)),
                residual_db=round(db(np.mean((x - y) ** 2) / np.mean(x * x)), 3),
                sha256=digest,
            )
            results.append(row)
        print(study, len(results), flush=True)
        table(study + ".csv", results)


if __name__ == "__main__":
    if len(sys.argv) > 1:
        prepare(sys.argv[1], sys.argv[2])
        analyse([sys.argv[2]])
    else:
        analyse(STUDIES)
