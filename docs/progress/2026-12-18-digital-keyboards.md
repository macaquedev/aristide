# Digital keyboards

## Storage and compatibility

Use stable numbered keyboards (1 upwards, 0 for pedal) in the machine's
midi.toml under [keyboards]. Each entry uses the existing Input fields.
Keep the number of hand keyboards in keyboard_count. No automatic migration.
Older files start with three hand keyboards and an optional pedal.

In an instrument, [midi.connections] maps exact division names to arrays
of keyboard numbers. An empty array explicitly disconnects the division.
Absent entries follow existing direct inputs when present, otherwise the
pedal or the corresponding hand keyboard in declaration order. Editing
a row supersedes its direct inputs but retains them for reset. Older builds
with strict parsers require removal of the new table before opening edited
instruments. Imported organ definitions and recordings stay untouched.

Connection changes affect the next press. Each release goes to the original
destinations, with shared keys held until the last player releases them.

## First console increment

Settings → Console learns one device and channel per keyboard, even
before opening an organ. Detect all visits hand keyboards bottom to top,
then pedal. An overlapping assignment moves the physical input. Organ →
Connections switches unison routes independently, with row reset and the
existing single Undo action. Direct inputs remain editable via the original
API. Mapping and ownership run on the control side.

Reviewed both screens at 1280 × 800. Added channels to distinguish three
manuals on a single device. The touch and mouse test covers setup, retry,
skip, cancellation, routing, reset and undo. Two live browser tests passed
using the debug server, a temporary copy of the demo fixture and silent
ALSA null output at zero gain. They cover detection, changing a connection
under a held key, an unrelated sustained note, panic and resuming play.
36 focused server tests passed including simulated MIDI ownership, switching
organ configuration, file round trips, rename and removal. Desktop build passed.

Still open are testing on physical hardware, independent project instruments,
multiple inputs per digital keyboard, on-screen digital keys, connection
transforms, circuits, deep global undo and snapshots. The current endpoint
for direct on-screen division notes bypasses the new keyboard ownership.
