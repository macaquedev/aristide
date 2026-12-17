// Build against the external GrandOrgue tree. Protocol as in probe_reader.rs
// on little-endian hosts. Output both interpolation modes per request.
#include "sound/playing/GOSoundResample.h"
#include <cstdio>
#include <vector>

using GO = GOSoundResample;
using Input = GO::BoundedPtrSampleVector<float, float, 1>;

int main() {
    GO tables;
    GO::PolyphaseResampler poly(tables);
    GO::LinearResampler linear(tables);
    unsigned n, frames;
    float speed;
    while (fread(&n, 4, 1, stdin)) {
        if (!fread(&frames, 4, 1, stdin) || !fread(&speed, 4, 1, stdin)
            || n >= 10000000 || frames >= 10000000) return 1;
        std::vector<float> src(n), out(frames);
        if (fread(src.data(), 4, n, stdin) != n) return 1;
        Input input(src.data(), n);
        GO::ResamplingPosition pos;
        // At integer phase the polyphase impulse is at tap 3.
        pos.Init(speed, 125);
        if (pos.AvailableTargetSamples(n) < frames) return 1;
        poly.ResampleBlock<Input, 1>(pos, input, out.data(), frames);
        fwrite(out.data(), 4, frames, stdout);
        pos.Init(speed, 128);
        if (pos.AvailableTargetSamples(n) < frames) return 1;
        linear.ResampleBlock<Input, 1>(pos, input, out.data(), frames);
        fwrite(out.data(), 4, frames, stdout);
        fflush(stdout);
    }
}
