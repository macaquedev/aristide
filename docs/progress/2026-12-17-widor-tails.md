# Widor release comparisons · 17 December 2026

Investigated the reported twang in the [Swedish recital](2026-12-17-recital.md).
The listening room now offers three optional pairs. A is the existing
Aristide file. B changes one release parameter in a disposable offline
build. All use the same MIDI and registration. No production DSP changed.

The sequence has 186 of 220 manual notes shorter than 100 ms. Re-rendered
the opening chord in isolation and separated its individual keys and
several subsequent notes with 2.1 seconds between attacks. Also re-rendered
the complete performance. Both unmodified full-length exports matched
the listening room byte for byte. After accounting for export gain the
three variants match before the first key-up to within 1.3e-7 full scale.

- [Bureå pitch](http://127.0.0.1:8743/?piece=bend) uses Burea-6-NoBend.wav.
  Omit the call to arm_release_bend in splice_to_embedded_tail. Compare
  the isolated opening chord 35–210 ms after the last key-up with a
  Hann-windowed stereo power spectrum. Strong components around 587 and
  1758 Hz without the bend fall to 583.5 and 1745.5 Hz with it, roughly
  10 and 12 cents. The Piteå opening uses separate release samples and
  showed no such change in those isolated short notes.
- [Piteå level](http://127.0.0.1:8743/?piece=pitea) and
  [Bureå level](http://127.0.0.1:8743/?piece=burea) use Pitea-6-Soft.wav
  and Burea-6-Soft.wav. In both splice paths multiply tail_gain by
  sqrt(age_ms / 160) for holds under 160 ms before starting the crossfade.
  This is an exploratory control. On Piteå, isolated second-manual keys
  65 and 62 held 49 ms had 4.4 and 7.5 dB more stereo RMS at 70–110 ms
  from attack than at 39–49 ms. Softer tails reduced these differences
  to −0.7 and +2.3 dB. Bureå had −7.0 and −5.1 dB without intervention.

These measurements identify possibilities for the reported sound. They
cannot tell which one the listener meant. Neither change affects the
GrandOrgue capture. Verified the ten pairs, mobile and desktop layout,
paused links and time-preserving Widor switches in muted Chromium.
