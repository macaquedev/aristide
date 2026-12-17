"""Audit the two GrandOrgue passes. Compare the pilot only after the stop noise."""

import csv

import numpy as np
from measure import RATE, ROOT, read, table


def metrics(study):
    with (ROOT / (study + ".csv")).open() as f:
        return {r["track"]: r for r in csv.DictReader(f)}


def tone(data):
    # Strongest partial, not necessarily the fundamental. Zero padding samples
    # the windowed spectrum more densely without improving physical resolution.
    region = data[28800:76800]
    return (
        abs(np.fft.rfft(region * np.hanning(RATE)[:, None], axis=0, n=10 * RATE)) ** 2
    ).sum(axis=1)


def audit():
    still, go, pilot, timing = map(metrics, ["still", "go", "pilot", "go-timing"])
    assert set(go) == set(pilot) == set(timing) == {str(i) for i in range(1, 24)}
    comparisons = []
    for key, second in go.items():
        base = still[key]
        first = pilot[key]
        assert first["file"] == second["file"] == base["file"]
        assert float(timing[key]["preroll_db"]) < -60, key
        y = read(ROOT / "go" / second["file"])
        x = read(ROOT / "still" / base["file"])
        # Flag a sustained digital zero during the active passage for inspection.
        silent = (y[14400:595200] == 0).all(axis=1)
        edges = np.flatnonzero(np.diff(np.r_[0, silent, 0])).reshape(-1, 2)
        zeros = max((b - a for a, b in edges), default=0)
        assert zeros < 48, (key, zeros)
        a, b = tone(x), tone(y)
        k = int(a.argmax())
        delta = round(k * 0.01)
        j = k - delta + int(b[k - delta : k + delta + 1].argmax())
        comparison = {
            "track": key,
            "name": second["file"],
            "max_zero_frames": zeros,
            "aristide_peak_hz": k / 10,
            "go_nearby_hz": j / 10,
            "go_minus_aristide_cents": round(1200 * np.log2(j / k), 3),
        }
        for label, other in [("aristide", base), ("pilot", first)]:
            for metric in ["treble_db", "side_mid_db", "release_db", "tail_ms"]:
                comparison[f"go_minus_{label}_{metric}"] = round(
                    float(second[metric]) - float(other[metric]), 3
                )
        comparisons.append(comparison)
    table("controls.csv", comparisons)
    for k in list(comparisons[0])[2:]:
        values = [r[k] for r in comparisons]
        print(
            k,
            min(values),
            np.median(values),
            max(values),
            "median absolute",
            np.median(np.abs(values)),
        )


if __name__ == "__main__":
    audit()
