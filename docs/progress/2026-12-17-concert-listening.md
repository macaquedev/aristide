# Listening to music · 17 December 2026

Four diagnostic guesses gave two correct answers and no consistent
preference. That small sample is compatible with chance. It cannot
establish equivalence. Keep diagnostic scores separate from music.

The [listening lab](../../tools/ab/lab/README.md) now opens on music when
a local performance programme is present. It uses the existing player,
flat controls, persistent results key and touch interactions. The piece
picker offers excerpts of BWV 542, 645 and 565, Franck's Choral III and
Cantabile, and Widor's Toccata from Symphony V. Open Registration and
performance for stops, MIDI attribution and external listening references.
Those recordings differ in instrument, building and interpretation.

Five sources are live MIDI performances from the SCPOP archive. Widor
uses a sequenced performance. Each is re-registered on the small demo
instrument. The opening of BWV 565 uses manual I and pedal. The other
five excerpts use both manuals and pedal. Some source channels include
octave doublings and coupled notes. This tests the demo as registered,
without claiming to replicate the instruments or MIDI hardware for which
the files were prepared.

Six GrandOrgue captures and 24 offline Aristide renders yield four
comparisons per piece. The engine pair uses steady Aristide and
GrandOrgue. The others compare ordinary Aristide against a virtual nave,
steady wind or softer voicing. Each pair uses one gain per side based
on integrated loudness. A single offset aligns each GrandOrgue take.
The player preserves musical position across switches, with possible
short gaps. The graph uses the second before the last MIDI key-up as
its reference. The music CSV reports note counts, registration, duration,
loudness, peak and capture alignment.

Identification, preference and optional realism votes are separate.
The ABX score measures discernibility. Source fidelity remains a
component measurement. The realism vote records a listener's impression
and a favourite need not be the recording that seems most lifelike.

The multi-manual renderer runs through an ignored fixture test using the
offline audition event loop. No desktop playback defaults changed. The
performance files, captured audio and listener history stay local.

## Verification

Ran the ignored release renderer and the focused audition tests. Compared
all six stop selection screenshots with the programme. Discarded the
initial silent probe and re-recorded BWV 542 after releasing a stuck
virtual key. Checked pre-roll, finite audio, peak headroom and digital
zero runs. The virtual sink occasionally idled at one bit on Widor.
The first 250 ms of each accepted capture are zeroed before the first
event at 350 ms. The fitted offsets ranged from 652 to 666 ms.

Checked all 326 served assets, both listening pages in muted Chromium,
the standalone file, legacy history in a fresh test browser, desktop and
touch screenshots, piece and cue changes, each vote, reveal, navigation
and audio duration. Results remain personal to the browser and origin.
No human listening conclusions follow from these checks.
