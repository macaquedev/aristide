"""Compare native-rate Aristide playback with uninterrupted stereo recordings."""

import argparse
import csv
import json
import subprocess
from pathlib import Path

import numpy as np

RANKS = {
    "Jukkasjärvi": "JukkasjarviChurchNC20250613/Pipes/Near/Principal8",
    "Bygdsiljum": "BygdsiljumChurch/HvP4",
    "Norrfjärden": "NorrfjardenChurch/HvP8",
    "Piteå": "PiteaMHS20250727/HVPrincipal8",
    "Bureå": "BureaChurch/HVPrincipal8",
}
KEYS = (48, 55, 60, 65, 67, 72, 76, 79)


def render(exe, path):
    raw = subprocess.check_output([exe, path])
    header, audio = raw.split(b"\n", 1)
    info = json.loads(header)
    tracks = np.frombuffer(audio, "<f4").reshape(5, info["frames"], 2)
    if not np.isfinite(tracks).all():
        raise ValueError(f"non-finite samples in {path}")
    return info, tracks


def level(signal, axis=None):
    return 10 * np.log10(np.maximum(np.mean(signal**2, axis=axis, dtype=float), 1e-24))


def measure(info, tracks):
    source, straight, joined, looped, padded = tracks
    cue, rate = info["cue"], info["rate"]
    if level(source) < -100:
        raise ValueError("silent reference")
    # Before their first change of path the renders must agree. Allow
    # resampler lookahead immediately adjacent to the first loop seam.
    if not np.array_equal(straight[:cue], joined[:cue]):
        raise ValueError("unexpected difference before the release")
    end = min(info["loop_end"], cue) - 64
    if end <= 0 or not np.array_equal(straight[:end], looped[:end]):
        raise ValueError("unexpected difference before the first loop")
    if not np.array_equal(looped[:cue], padded[:cue]):
        raise ValueError("padding changed the sustain")
    stats = {"straight_residual_db": level(straight - source) - level(source)}
    # Waveform subtraction across a loop confuses phase with loudness.
    # Compare stereo energy in 20 ms windows at fixed times from key-up.
    window = rate // 50

    def envelope(x):
        return level(x[cue : cue + 20 * window].reshape(20, window, 2), (1, 2))

    reference = envelope(source)
    for name, signal in [("join", joined), ("loop", looped), ("padded", padded)]:
        difference = envelope(signal) - reference
        stats[name + "_first_db"] = difference[0]
        stats[name + "_mae_db"] = np.mean(np.abs(difference))
        stats[name + "_late_db"] = np.mean(difference[5:])
    return stats


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    parser.add_argument(
        "--exe", type=Path, default=Path("target/release/examples/recording_reference")
    )
    parser.add_argument("--sets", type=Path, default=Path("testsets"))
    args = parser.parse_args()
    rows = []
    for organ, rank in RANKS.items():
        for key in KEYS:
            folder = args.sets / rank
            matches = list(folder.glob(f"{key:03}-[A-G].wav"))
            if len(matches) != 1:
                raise ValueError(f"expected one base take for key {key} in {folder}")
            path = matches[0]
            info, tracks = render(args.exe, path)
            values = measure(info, tracks)
            rows.append(dict(organ=organ, path=str(path), **info, **values))
        print(
            organ,
            {
                k: round(float(np.median([r[k] for r in rows[-len(KEYS) :]])), 3)
                for k in values
            },
        )
    with args.report.open("w", newline="", encoding="utf-8") as out:
        writer = csv.DictWriter(out, fieldnames=rows[0])
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
