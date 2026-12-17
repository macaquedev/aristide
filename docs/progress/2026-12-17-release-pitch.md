# Pitch in fast passages and releases · 17 December 2026

The listener clarified that the issue is pitch while playing fast runs.
The blind player offers the tuning experiment at performance tempo on
six excerpts and half tempo on the Bach fugue and Widor Toccata.
Only the key times stretch. The pipes still speak at their assigned
rates. Listen for whether tightening the ranks improves clarity or
takes away the life of the sound. All tests use the same demo samples.

## Inspecting the sounding notes

Probed each drawn stop separately with the actual event lists, logging
the voice sample, playback rate, declared offset and measured source
period. These are isolated rank observations. They include duplicated
pipes that can be shared in the full registration. The period estimates
are diagnostic only and never drive tuning.

At 1.304 seconds in the BWV 542 excerpt both manuals play key 74 for
191 ms. The Prestant and a Plein jeu rank have the same nominal pitch
there. A Hann-windowed stereo spectrum of their source samples scaled
to the actual playback rates gives peaks around 1177.3 and 1182.3 Hz
during 20–125 ms. They remain around 1177.3 and 1182.2 Hz over
150–550 ms of the isolated samples. That spread can produce beating
at about 5 Hz. The fast note lasts barely one beat cycle. The full
registration contains many other ranks.

The dominant peak near 1180 Hz measured over 20–185 ms of that note
in the full mix was 1176.6 Hz in both Aristide and GrandOrgue and
1177.1 Hz in the slower Aristide playback. Short-window peak locations
are approximate. This shows a candidate source of roughness shared by
the players. It does not establish that Aristide mistunes notes at
speed. The [experimental tuning](../../tools/ab/lab/README.md)
reduces the estimated spread of that unison group from 7.4 to 2.1
cents without altering the production instrument.

In the fugue, 194 of the 195 manual II attacks coincide exactly with
the same key on manual I. The remaining attack is 4 ms apart. This
registration stacks ranks across both manuals. Key 74 starts 12 times
on I. Each time the Prestant and the corresponding Plein jeu rank have
the same estimated 7.4-cent difference. Key 78 uses the same two source
samples transposed, so it inherits that difference. By contrast, keys
75, 77, 79 and 81 share a different pair of samples in the Plein jeu
and Octavin with an estimated 8.3-cent spread. The dense passage around
13–17 seconds crosses between these groups several times. These are
source-level estimates with no perceptual weighting. The demo reuses
recordings extensively, so this pattern need not generalise to other
instruments.

Use the High D cue in either tuning study to jump just before the note.
Widor also has three short high Ds (key 86), starting at 2.093 s,
2.356 s and 2.868 s. They last just 46, 50 and 60 ms respectively.
The corresponding times double in the slow test. Listen for how clearly
each speaks. These notes are too short to use as pitch standards.

## Separate control for overlapping releases

The first music comparison uses Aristide with pressure sag and flow noise
disabled. The listener reported a lifelike sound with an artificial
out-of-tune quality. The engine has a separate pitch effect that remains
active even in that comparison. In `voice.rs`, `splice_to_embedded_tail`
calls `arm_release_bend` for releases embedded in the playing sample.
The bend ramps toward a downward shift of 1–12 cents, calculated from
the sample period. It continues through the recorded room tail. External
release samples do not take this path. The source comment describing
larger amounts disagrees with the actual clamp.

One clue came from the solo Plein jeu III on manual I. A Hann-windowed
stereo power spectrum on a 0.1 Hz grid measured the strong component near
2106 Hz over 0.6–1.6 s and again at 1.69–2.11 s. The nearby peak moved
about −11.6 cents in Aristide and +0.3 cents in GrandOrgue. This is one
partial in a decaying mixture. It cannot identify a temperament or
establish a listener's preference.

The [controlled comparison](../../tools/ab/lab/README.md) keeps the
entire performance, steady supply and registration intact and disables
only that added pitch shift in a disposable offline build. Use the
Release cue for a sustained chord, or listen through a busy passage
to hear the older tails against new attacks. No production DSP or
instrument settings changed.

## Validation

The isolated release builds completed all excerpts. Checked the six
release-only pairs for sample agreement before first key-up after
undoing export gain. Verified all 342 web assets, including the original
diagnostics, and ran the muted Playwright interaction check. Reviewed
desktop and phone-width screenshots and switched between sides around
the High D cue at both tempos. These comparisons remain optional and
outside normal builds.
