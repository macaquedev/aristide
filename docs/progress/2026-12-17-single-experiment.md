# One comparison at a time · 17 December 2026

The [local listening room](http://127.0.0.1:8743/) opens paused on
Bureå release pitch when those files are available. Change opens a
collection picker with saved stops, the existing blind lab and external
references. No queue or automatic advance. Loop repeats four seconds
from the playhead. Seeking moves the loop. A/B preserves position and
playback state. Selecting another test pauses, preserving position for
the same work. The offline player and existing piece links still work.

## Release behaviour

Aristide's embedded release path in crates/aristide-engine/src/voice.rs
adds a pitch drop to simulate loss of wind pressure as the pallet closes.
The code limits the effect to 1–12 cents despite the larger figures in
the comment. It affects the recorded decay too. A separately supplied
release bypasses this bend. The latter's gain uses a 10 ms running
envelope and the first 512 frames of the release. This can miss later
swells, including on short notes. See the [isolated measurements](2026-12-17-widor-tails.md).

In GrandOrgue 3.17.2-1 the [release sampler](https://github.com/GrandOrgue/grandorgue/blob/3.17.2-1/src/grandorgue/sound/GOSoundOrganEngine.cpp#L522-L650)
selects a recording by hold time, crossfades and optionally aligns
the incoming waveform. The [aligned stream](https://github.com/GrandOrgue/grandorgue/blob/3.17.2-1/src/grandorgue/sound/playing/GOSoundStream.cpp#L326-L351)
inherits playback speed with sample-rate compensation. There is no
equivalent downward ramp. [ScaleRelease defaults on](https://github.com/GrandOrgue/grandorgue/blob/3.17.2-1/src/grandorgue/config/GOConfig.cpp#L316).
It estimates attack time from pipe pitch, lowers the release level for
short notes and can apply an extra fade. For example, pipe MIDI 62 held
49 ms yields an estimated 262.5 ms attack and a multiplier of 0.471
(−6.5 dB) before the fade. That is a prediction from the formula.

Checked the Bureå Widor final chord in the actual listening files.
Summed stereo Hann spectral power, 65536-point FFT, strongest component
within 1.2% of 2800 Hz at 44.19–44.37 and 44.54–44.72 seconds.

| Take | Held Hz | Tail Hz | Change in cents |
| --- | ---: | ---: | ---: |
| Aristide | 2789.1 | 2768.6 | −12.8 |
| Aristide without added bend | 2789.1 | 2788.3 | −0.5 |
| GrandOrgue | 2800.0 | 2800.0 | 0.0 |

These are peaks in a mixture, not individual pipe tracks. Compare changes
within each take. The two players differ in absolute pitch before key-up.
This does not establish a perceptual cause for every release.

Reviewed desktop and phone layouts. Ran the muted Chromium control check
against local files and the loopback server. No desktop or engine changes.
