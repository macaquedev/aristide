# Optional sample ending fade

Organ → Fade sample endings controls subsequent voices. It defaults to
on. With it off, a recorded release can end at a nonzero level and click.
A key that is already down retains its setting. Short unusable splices,
missing stream slots, underruns and Panic keep their emergency fades.

The desktop saves `sample_end_fade = false` at the top level of the
Aristide instrument TOML. Switching back on removes the key. Existing
files require no migration. Older strict readers need the key removed
before they can open an opted-out instrument. Imported samples and
organ definitions stay untouched. A fileless CLI combination has
session-only changes.

The API accepts POST `/api/sample_end_fade?on=0` or `on=1` and returns
the current state. The organ snapshot exposes `sample_end_fade`.
The desktop uses the panel's existing Undo mechanism. Undo history
does not yet span all panels.

The engine test toggles the fade during held notes and checks the last
frames of separate recorded releases. The server test reloads an edited
instrument and checks that existing settings survive. The browser test
uses a simulated API to exercise the switch by touch and Undo by mouse.
