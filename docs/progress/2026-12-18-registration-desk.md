# Registration desk

Alex requested a fresh design after reviewing the column layout. This
iteration revisits the shell and performance surface, including the
previous top-tab, rectangular stop and vertical division conventions.
It retains the five destinations, direct return to Play, registered
commands, touch gestures, automatic saves and shared engine.

## Decisions

- Give every division a horizontal row. Read from its digital input to
  its stops to its couplers. Keep sample-set order, including mixtures
  and instruments without specified footage. Long banks wrap in place.
- The round face shows pitch and the name underneath shares its hit area.
  The flat paper and ink palette and Source Serif 4 lettering borrow from
  printed organ specifications. The OP–XY and monome grid informed the
  separation of controls by shape and the use of light for state.
- Fixed navigation sits on the left on wide screens and across the top
  on small screens. Direct keyboard routing is available in Play. The
  sheet edits the same connections as Organ. Stepper controls appear
  only for a loaded sequence.
- The Library is a searchable catalogue with recent and alphabetical
  ordering. Opening a file and creating an instrument have their own
  space. Sound goes directly to speaker assignments. Settings groups
  console, speakers and appearance beside the relevant controls.
- The stop editor and tuning desk keep their selected interaction
  models. An automatic editable copy can change the title without
  invalidating the stop editor's undo history.

## Review

Reviewed the running shell and a 31-stop, four-division example at
1280 × 800, in light compact mode and at phone width. A ninth stop
initially wrapped by itself and pushed the final division below the
pistons. Adjusted the grid minimum and checked the full registration.
The example is a browser fixture. The live engine tests use a temporary
organ copy, silent ALSA output and zero gain.

The registration desk does not add touch keyboards, control circuits
or a sequence editor. Multi-screen layout, deep cross-panel undo and
a first-run review on physical hardware remain open.

The desktop build and 35 focused browser checks passed. All 10 live
checks passed on the isolated debug server, including sustained notes
through editing, MIDI learning, Panic, stop reordering and cross-division
dragging. The live review prompted two changes. Undo stays available when
the engine names an editable copy. The Organ list starts with divisions,
with Connections in the header and sample endings below the list.
