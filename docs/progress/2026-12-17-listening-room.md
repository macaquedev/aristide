# Standalone listening room · 17 December 2026

Alex wanted to audition recordings in a browser outside the desktop app.
The standalone page follows the visual and control rules for flat dark
controls, clear state and functioning actions. No desktop UI or engine
changes. No playback on load. The player follows a selected list and
advances only when Play next is checked. Switching between paired recordings
keeps the position. Loading the new file can introduce a brief gap.

The build tool reads an audition folder's Listen.m3u8 and local PCM WAVs,
computes waveform peaks, and writes index.html. No frontend dependencies
or server are required to use the generated file. Ordinary exports get
stop browsing, filtering and browser-local favourites. The curated layout
under ignored reference/ also requires the original tour WAV and cue sheet,
OrganLibrary and PleinJeu playlists, OrganLibrary/Compare.m3u8 and
Studies.m3u8 with their referenced files in the original order. That layout
uses the pair labels and chapters from the [listening project](2026-12-17-listening.md).
It links to real performances on the publishers' sites.

Validated the 32-file plain export and 51 clips in the curated page.
Reviewed screenshots at 1280 × 800 and 390 × 844. Ran
`node tools/listen/check.cjs` with the desktop workspace's Playwright
installation, then repeated with the loopback URL as argument. The muted
browser exercised playback, volume, seeking, both sides of comparisons,
study selection, next and previous, automatic advance, filtering, saved
tracks after reload and touch controls. This fixture-dependent check
stays outside the normal build.
