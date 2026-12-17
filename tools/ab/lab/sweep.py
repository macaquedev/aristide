"""Offline, mono component comparison. Run at the workspace root after building both probes."""
import csv
import math
from pathlib import Path
import struct
import subprocess
import warnings

import numpy as np
from scipy.io import wavfile
from scipy.signal import firwin, resample_poly

OUT = Path("reference/Lab")
NAMES = ["Aristide", "GO polyphase", "GO linear"]


def readers():
    return [subprocess.Popen([str(p)], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
            for p in (Path("target/release/examples/probe_reader"), Path("target/go-reader"))]


def render(processes, x, frames, speed):
    packet = struct.pack("<IIf", len(x), frames, speed) + x.astype("<f4").tobytes()
    signals = []
    for proc, count in zip(processes, (1, 2)):
        proc.stdin.write(packet)
        proc.stdin.flush()
        data = proc.stdout.read(frames * count * 4)
        signals.extend(np.frombuffer(data, "<f4").reshape(count, frames))
    return np.array(signals, dtype=float)


def db(power):
    return 10 * np.log10(np.maximum(1e-16, power))


def tones(procs):
    with (OUT / "tones.csv").open("w") as f:
        rows = csv.writer(f)
        rows.writerow(["rate", "source_hz", "target_hz", "folded_hz", *NAMES])
        for r in [0.5, 44100/48000, 0.9999, 1, 1.0001, 1.01, 1.05, 1.125, 1.19, 1.25,
                  1.5, 1.75, 2, 2.5, 3, 4, 6, 8, 10]:
            # Include common output frequencies and scan the input band at 250 Hz.
            targets = {i * r for i in range(250, 24000, 250)}
            targets.update([1000, 8000, 14000, 16000, 18000, 20000, 23000, 25000, 32000])
            for freq in sorted(targets):
                source = freq / r
                folded = abs((freq + 24000) % 48000 - 24000)
                if source >= 24000 or folded < 80 or folded > 23920:
                    continue
                t = np.arange(math.ceil(4800 * r) + 512)
                # Quadrature probes remove dependence on the sine's starting phase.
                phase = 2 * np.pi * source * t / 48000
                power = sum(np.mean(render(procs, func(phase), 4800, r)**2, axis=1)
                            for func in [np.sin, np.cos])
                rows.writerow([r, source, freq, folded, *np.round(db(power), 5)])


def corpus():
    hw = Path("testsets/avo-solignac/OrganInstallationPackages/002531")
    for p in sorted(hw.glob("0*/**/*.wav")):
        with warnings.catch_warnings():
            warnings.simplefilter("ignore", wavfile.WavFileWarning)
            sr, y = wavfile.read(p)
        assert sr == 44100 and y.dtype == np.int32
        rank, *folders, name = p.relative_to(hw).parts
        yield "Solignac", rank, folders[0] if folders else "attack", name, y[:, 0] / 2**31
    for p in sorted(Path("testsets/grandorgue-demo").glob("*/*.wav")):
        if p.parent.name == "Sounds":
            continue
        data = subprocess.check_output(["ffmpeg", "-v", "error", "-i", str(p), "-af",
                                        "pan=mono|c0=c0", "-f", "f32le", "-"])
        yield "Demo", p.parent.name, "attack", p.name, np.frombuffer(data, "<f4")


def pipes(procs):
    # Binary-exact rational rates avoid conflating pitch drift with interpolation error.
    ratios = [(1, 1), (8, 9), (2, 3), (1, 2), (1, 4), (1, 8)]
    filters = {down: firwin(128*down+1, 1/down, window=("kaiser", 12))
               for _, down in ratios if down > 1}
    with (OUT / "pipes.csv").open("w") as f:
        rows = csv.writer(f)
        rows.writerow(["set", "rank", "section", "file", "rate", "reference_dBFS", *NAMES])
        for organ, rank, section, name, data in corpus():
            # Same 0.74 s of recorded material across all speeds, both ends guarded.
            x = data[:32768 + 512].astype(np.float64)
            if len(x) < 4096:
                continue
            for up, down in ratios:
                speed = down/up
                n = int((len(x) - 512)/speed)
                ref = x[128:] if speed == 1 else resample_poly(x[128:], up, down, window=filters[down])
                guard = slice(128, n-128)
                reference = ref[guard]
                energy = np.mean(reference**2)
                if energy < 1e-12:
                    continue
                y = render(procs, x, n, speed)[:, guard]
                error = db(np.mean((y-reference)**2, axis=1)/energy)
                rows.writerow([organ, rank, section, name, speed, round(db(energy), 3), *np.round(error, 4)])


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    processes = readers()
    try:
        tones(processes)
        pipes(processes)
    finally:
        for proc in processes:
            proc.stdin.close()
            assert proc.wait() == 0
