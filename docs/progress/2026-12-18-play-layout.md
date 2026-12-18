# Play and shared shell

The first visual pass covers the shared navigation, typography and theme,
plus the Play surface. Ableton Live’s Session View informed column alignment.
Logic Pro’s performance controls informed the separation of active controls
from quieter navigation. Both products were visual references only.

- Each division scrolls independently. Its heading stays in view and counts
  drawn stops, including those outside the viewport. Matching pitch suffixes
  move into the footage column. Stored names and musical state are unchanged.
- Couplers group below stops. Short divisions align their couplers near
  the piston rail. Long divisions scroll to reach theirs.
- Generals stay in a separate rail. On portrait phones they use two rows.
  Larger banks scroll horizontally. Stepper controls and position appear
  when a sequence exists. The empty CPU label is omitted until the server
  reports a measurement.
- IBM Plex Sans ships locally with the desktop build. Dark and light themes
  share a single active colour role. Other panels retain their existing
  layouts and stock components.

## Review

Compared the same four-division test registration at 1280 × 800 before
and after. Nine stops and two couplers fit in the longest column at 60 px
per target. Reviewed light compact mode and a 390 × 844 portrait screen.
The phone check caught a partially clipped last general and now requires
full visibility. Tested stop drawing, touch hold, opening the editor,
pitch labels, couplers, divisionals, setter, cancel, navigation, sequence
stepping, Library, Sound and console assignment in Chromium. Verified
held notes, routing edits and Panic against an isolated debug server with
ALSA null output and zero gain. No physical touchscreen or MIDI rig tested.

Remaining work includes the inner layouts of Library and the editors,
digital keyboards, expression, custom stop placement and sequence editing.
