"""Compare two offline joins with the level change across a recorded release cue."""

import csv
import struct
import subprocess
import tempfile
import warnings
from pathlib import Path

import numpy as np
from scipy.io import wavfile

RANKS = {
    "BureaChurch": "HVPrincipal8 HVOktava4 HVOktava2 HVMixtur HVTrumpet8 HVGedakt8 SVPrincipal4",
    "PiteaMHS20250727": "HVPrincipal8 HVOktava4 HVOktava2 HVMixtur HVTrumpet8 HVDubbelflojt8 POSPrincipal4",
    "NorrfjardenChurch": "HvP8 HvO4 HvO2 HvMix HvTr8 RpFl8 RpP4",
}


def read(path, tmp):
    subprocess.run(["wvunpack", "-q", "-y", path, "-o", tmp], check=True)
    with tmp.open("rb") as f:
        f.seek(12)
        while header := f.read(8):
            tag, length = struct.unpack("<4sI", header)
            if tag == b"cue " and length >= 28:
                count, cue = struct.unpack("<I20xI", f.read(28))
                if count == 1:
                    break
                return None
            f.seek(length + length % 2, 1)
        else:
            return None
    with warnings.catch_warnings():
        warnings.simplefilter("ignore", wavfile.WavFileWarning)
        rate, data = wavfile.read(tmp)
    assert rate == 44100 and data.ndim == 2 and data.dtype.kind == "i"
    if N <= cue <= len(data) - 2 * N:
        return data.astype(float) / 2 ** (data.itemsize * 8 - 1), cue


N = 441  # 10 ms at these sets' native rate


def align(held, tail, period):
    size = round(period * np.clip(round(N / period), 2, 6))
    basis = np.hanning(size) * np.exp(-2j * np.pi * np.arange(size) / period)
    candidates = np.lib.stride_tricks.sliding_window_view(
        tail[: size + round(period) - 1], size, axis=0
    )
    phases = np.einsum("ijk,k->ij", candidates, basis)
    lag = np.argmin(abs(np.angle(phases.conj() @ (basis @ held[:size]))))
    return tail[lag:]


def joins(x, y):
    t = np.arange(len(x))[:, None] / len(x)
    w = t * t * (3 - 2 * t)
    a = (1 - w) * x + w * y
    xx, yy, xy = np.mean(x * x), np.mean(y * y), np.mean(x * y)
    power = (1 - w) ** 2 * xx + w**2 * yy + 2 * w * (1 - w) * xy
    gain = np.sqrt(((1 - w) * xx + w * yy) / np.maximum(power, 1e-10))
    return a, a * np.clip(gain, 1, 10**0.15)


def db(x):
    return 10 * np.log10(np.mean(x * x) + 1e-20)


def measure(main, end, release, cue, times):
    # Estimate the strongest partial for alignment only, without a tuning grid.
    segment = main[end - 10 * N : end]
    spectrum = np.fft.rfft(segment * np.hanning(len(segment))[:, None], 44100, axis=0)
    peak = np.argmax(np.sum(abs(spectrum[40:10000]) ** 2, axis=1)) + 40
    reference = db(release[cue : cue + N]) - db(release[cue - N : cue])
    errors = []
    for offset in times:
        tail = align(main[offset:], release[cue:], 44100 / peak)
        a, b = joins(main[offset : offset + N], tail[:N])
        before = db(main[offset - N : offset])
        errors.append([abs(db(z) - before - reference) for z in (a, b)])
    return np.mean(errors, axis=0)


def run(tmp):
    for organ, ranks in RANKS.items():
        for rank in ranks.split():
            paths = sorted(
                (Path("testsets") / organ / rank).glob("[0-9][0-9][0-9]-*.wav")
            )
            if not paths:
                raise FileNotFoundError((organ, rank))
            for path in paths:
                if not 36 <= int(path.name[:3]) <= 84:
                    continue
                sample = read(path, tmp)
                if sample is None or sample[1] < 100 * N:
                    continue
                main, end = sample
                times = [end - i * N for i in (25, 50, 75)]
                yield (
                    organ,
                    rank,
                    path.name,
                    "held",
                    *measure(main, end, main, end, times),
                )
                if organ != "NorrfjardenChurch":
                    continue
                for layer, times in [
                    ("rel00150", [10 * N, 12 * N, 14 * N]),
                    ("rel00500", [17 * N, 20 * N, 23 * N]),
                ]:
                    other = path.parent / layer / path.name
                    if other.exists() and (sample := read(other, tmp)):
                        yield (
                            organ,
                            rank,
                            path.name,
                            layer,
                            *measure(main, end, *sample, times),
                        )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        rows = list(run(Path(directory) / "pipe.wav"))
    out = Path("target/release-joins.csv")
    out.parent.mkdir(exist_ok=True)
    with out.open("w", newline="") as f:
        writer = csv.writer(f)
        writer.writerow(["organ", "rank", "file", "layer", "a_error_db", "b_error_db"])
        writer.writerows(rows)
    print("organ layer pipes mean_absolute_error_dB_A B improved_by_0.5 worse_by_0.5")
    for organ, layer in sorted({(r[0], r[3]) for r in rows}):
        errors = np.array([r[-2:] for r in rows if (r[0], r[3]) == (organ, layer)])
        change = errors[:, 1] - errors[:, 0]
        print(
            organ,
            layer,
            len(errors),
            *errors.mean(axis=0).round(3),
            sum(change < -0.5),
            sum(change > 0.5),
        )
