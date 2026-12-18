# Aristide UI and flow spec

21 Sept 2026 · @Alex · Project model agreed 17 Dec 2026

## Purpose and users

**An Orgelpark in every room.** Someone with a laptop should be able to
practise Bach, build an instrument from several organs or compose for pipes
distributed through a virtual cathedral. The Orgelpark in Amsterdam is the
reference for musical freedom.

These are design goals. The current engine can combine several sample sets
into one instrument. Independent instruments in a project, general musical
circuits and virtual acoustic spaces are design targets.

1. **Accessibility.** Reach a first sound within two minutes, with or without
   MIDI hardware. Help migrating players find existing GrandOrgue and
   unencrypted Hauptwerk organs and connect their keyboards.
2. **Freedom.** Start with familiar organ conventions. Let musicians change
   the relationships between keyboards, divisions, pipes and controls.
3. **Musicality.** Offer everyday actions directly. Reveal musical operations
   and then their underlying logic as the player asks for more detail.
4. **Modularity.** Let people combine and reuse instruments, consoles, circuits
   and acoustic environments independently of their equipment.
5. **Openness.** Let musicians inspect, modify, automate and exchange their
   work. Respect sample licences and preserve imported files.

**Where it's used.** Mostly at the console, hands near the keys, often on a touchscreen. Also at a desk with mouse and keyboard. Users may have any number and size of screens. Design for both a desktop and a medium touchscreen. Core operations, including arranging windows, must work with touch alone and with a mouse.

## Core model

### A project is what you open

A project brings together instruments, sample sources, digital keyboards,
connections, circuits, console layouts and virtual acoustic spaces. Each can
occur more than once. A player can perform on several instruments at once.

**Opening one organ stays simple.** Tap a GrandOrgue or unencrypted Hauptwerk
organ in Library. Aristide creates a playable project automatically, with one
instrument, its usual keyboard connections and a ready console. Go straight
to Play without naming a project, choosing a template or learning about layers.

**Adding an organ is a different action.** A player can keep a French organ
and a baroque organ as independent instruments with their own registrations
and tunings. They can also borrow a single rank for a stop in the French
organ. Borrowing a rank does not require adding a second playable instrument.

### What the project remembers

Keep five parts independently reusable. The project remembers which
ones are in use and how they work together.

| Part | What it remembers |
| --- | --- |
| Instrument | Divisions, stops, pipes, voicing, tuning and musical connections |
| Console | Digital controls and what they do |
| Workspace | Windows, their arrangement and visual preferences |
| Performance | Registrations, sequences, scores and automation |
| Hardware profile | MIDI devices, physical assignments, audio outputs and monitor configuration |

Players can open an organ with its own console, their personal console
or another console they created or downloaded. Keep the one-tap Library
flow. Changing the instrument should not require rebuilding the console
or teaching Aristide the same physical controls again.

Adapt the chosen console to the instrument automatically. For example,
keep a familiar flute control in place and match it to a suitable stop
on the new organ. Show uncertain matches and missing stops, and let
the player correct the mapping without changing the imported organ.
Switching back should restore the previous organ's assignments.

**Local overrides are the default for shared consoles.** Editing a
console in a project changes only that project. It continues to inherit
updates to settings the player has left alone. Where both change the
same setting, the local value wins. Clearing an override restores the
current shared value.

For example, add a row of pistons for one recital. Other projects keep
their existing consoles. If the shared console later gains a new pedal
assignment, the recital inherits it and keeps its extra pistons. Making
the row available to other projects requires an explicit change to the
shared console.

**Still open.** Decide how to handle a shared control being removed
while a project overrides it. Specify storage and migration before
changing the file format.

### What a key plays

| Object | Musical role |
|---|---|
| Digital keyboard | Produces key presses and releases. A pedalboard is a keyboard. Touch, hardware, circuits or a sequencer can play it. |
| Connection | Carries notes from a keyboard to a division. It can switch on and off, select notes, remap pitch or delay events. Familiar couplers are presets. |
| Division | Groups stops that receive notes together. Its pipes retain their tuning whichever keyboard plays them. |
| Instrument | Organises divisions, stops and their shared musical settings. It may draw on several sample sets. |
| Digital console | Presents playable controls. Hiding or moving a control leaves its state, assignments and musical function intact. |

Any keyboard can play several divisions, including across instruments.
Several keyboards can play the same division. A division can also sit unused
until a connection is enabled. The player can change connections while playing.

**No registration layers.** Parallel connections can address the same
stop independently. For example, one connection plays a Principal at
written pitch and another plays it an octave higher. A player can
switch either connection without copying the stop or selecting a layer.
The term “layer” in storage refers to edits above imported files.

For example, Keyboard I plays the Grand-Orgue directly and sends only its
lowest held note to the Pédale. Keyboard II also plays the Grand-Orgue an
octave higher. The player can switch off the automatic bass without changing
either keyboard or the stops drawn on the Pédale.

### Controls and circuits

Every musical control works digitally even when no hardware is assigned.
Physical controls, on-screen controls, shortcuts and circuits address the
same actions and parameters, including workspace actions. The source
of an input gives it no special authority. Hardware capabilities determine
which gestures and feedback a device can support.

For example, a piston and an on-screen button can both toggle the Montre.
If a registration draws it, both controls reflect that change wherever
feedback is available. The next toggle from either control retires it.

A physical control can drive several digital controls and vice versa.
Support ranges, curves, inversion and feedback to capable devices. A player
who replaces a physical keyboard can reassign it without rebuilding the
musical connections.

Give musical objects, events, actions and parameters stable addresses that
survive renaming and rearrangement. The UI, circuits and external software
operate on the same state and can observe changes. MIDI is one adapter.
OSC and other integrations should also reach musical features directly.

A musician can use an automatic bass preset, inspect its chain of operations
or open the full circuit. All three views edit the same behaviour. Circuits
can branch, merge, remember state and schedule events. Make them reusable
and shareable with a few exposed controls. Aim to support musical experiments
inside Aristide without requiring Max or any other external program.

**Modulation.** Connect a source to one or more parameters directly.
Set the amount and direction separately for each destination. Keep the
base setting editable and show the resulting value while playing.
A movement through an assigned modulation is distinct from a new
instruction that takes over the base value. A musician can use a
ready-made behaviour, inspect the controls and connections that make
it work, and adapt them without rebuilding it.

Keep musical logic, spatial relationships and acoustic modelling distinct.
For example, a circuit can move a virtual rank, its position determines its
distance from a listener, and the acoustic model determines what arrives
there. Physical speaker assignments belong to the local setup.

**Still open.** Decide how projects store or link reusable instruments, how
to release held notes when connections change, and how to handle circuit
feedback safely. Preserve existing TOML instruments and unrelated metadata.
Specify migration before changing the file format. The project model leaves
the editor layout, execution engine and third-party patch support open.

### Stop rules

**A stop is a programmable rule.** In a normal organ the rule is fixed: key N sounds pipe N of one rank. In Aristide a key press on a stop produces a set of voice events, each with a source pipe, pitch offset, time offset, level and output. A conventional stop is the one-voice case.

A stop rule can express the following behaviours.

| Feature | How the rule expresses it |
|---|---|
| Composite stop (Guillou's théorbe) | Several voices at chosen intervals |
| Delay stop | Several voices at chosen time offsets |
| Melody or sampler stop | Voices with both pitch and time offsets |
| Borrowing across sample sets | A voice's source can be a rank from any loaded organ |
| Speaker routing | Each voice, rank or division has an output |
| Retuning, modulation | Any number on a stop can be overridden or driven by a control |

**Layers.** Aristide never modifies an imported organ. All customisation is saved as a layer on top. An instrument is one or more organs plus a layer. Imports stay exact, everything is revertible, and an instrument file can be shared without containing anyone's samples.

**Stops are cheap.** Duplicating a stop shares its samples. Make a separate stop when two variations should be playable together. Use combinations to recall different settings of the same stop.

## Control flow rules

These seven rules apply on every screen and outrank any individual screen's design.

1. **Play is home.** Opening a project lands on Play. Keep a direct way back to the playing layout without closing editors.
2. **Everything is editable, always.** There is no lock and no perform or edit mode (Alex, 23 Sept 2026, replacing the padlock). Tapping a stop draws it; long-press or right-click opens it. Setting pistons works as always.
3. **You enter a stop's editor through the stop.** Long-press or right-click a stop to open it in Organ. At the console you open the thing you're pointing at and never navigate to it.
4. **Sound never stops.** No screen change, sheet or edit interrupts audio. Only replacing the active project may do so.
5. **Editors are ordinary windows.** Pickers can use temporary sheets. Keep the keys working throughout. Modals are reserved for errors, destructive actions and decisions that block progress.
6. **No save button.** The project and its layers autosave, undo is global and deep, and snapshots mark a version on purpose.
7. **Every number behaves the same.** Drag to change, tap for a stepper, type if there's a keyboard, long-press to assign a control.

```mermaid
flowchart LR
  L[Library] -->|load| P[Play]
  P <-->|long-press stop| O[Organ]
  P <--> R[Sound]
  P <-->|long-press division| T[Tuning]
  P <--> L
  P -.-> S[Settings]
```

The arrows describe how to reach a tool. Opening it can leave Play visible.

## Workspace and windows

Alex chose a hybrid tiling workspace on 18 December 2026. This is the
design target. The five-panel shell below describes the current implementation.

- Start with a playable arrangement generated from the organ. A player
  can build a registration by division without arranging anything first.
- A workspace scrolls horizontally through columns. Split a column
  into tiles and subdivide those tiles as needed. Opening a window
  must not unexpectedly resize or rearrange the existing console.
- Support pinning, floating, additional workspaces and moving windows
  between displays. Give touch users an alternative to precise dragging
  or keyboard shortcuts.
- Playing and editing windows follow the same rules. For example, open
  the Montre from its stop, tile its editor next to the Grand-Orgue,
  leave it open while playing, or show it on another screen.
- Two views of the Montre edit the same stop. Duplicating the stop
  creates a distinct musical object. Closing a view leaves the stop,
  its current state and its hardware assignments intact.
- A sequencer can occupy its own window. Closing it leaves the sequence
  available to assigned controls. Its position on the console is optional.

### Overview and discovery

A single overview shows all workspaces and the windows in each. Players can
focus a window, move it to another workspace or open a new one from
there. Keep a visible way to reach the overview without a shortcut.

Show open windows and available tools before the player types anything.
Typing narrows the results. Distinguish going to an existing window
from opening another view. Someone using touch alone can browse,
choose a window and select its destination without typing or dragging.

For example, a player looking for the sequencer can see where it is
already open and go straight to it. Moving its window leaves its
position in the music and all held notes intact. Dismissing the
overview without choosing anything returns to the same view.

**Still open.** Where does a newly opened window appear, and when
should an existing view be reused? Decide those behaviours before
designing the window controls. Sequence semantics and layout storage
are separate decisions.

## Screens and shell

The current shell has five panels and a separate Settings screen. Its tab and top bar layout is not a requirement for the workspace. The flows below describe the single-instrument case. In a larger project, Organ and Tuning act on the selected instrument. Changing selection leaves the other instruments playing.

| Screen | Purpose | How often seen |
|---|---|---|
| Play | The console. Home. | Always |
| Organ | Edit this organ: its divisions, stops and couplers, and everything about each stop | Often |
| Sound | Which speakers each division and stop plays through | Occasionally |
| Tuning | The tuning stops share: whole organ and each division | Occasionally |
| Library | Open a project, instrument or imported organ | Start of session |
| Settings | Aristide itself: MIDI console, audio device, speaker groups, screens, appearance | Once, then rarely |
| First run | Find organs, learn console, test sound | Once |

**Organ settings and Aristide settings are separate (23 Sept 2026 · Alex).** Everything saved with one organ is reached from its own tab: Organ, Sound and Tuning. Everything about Aristide and the room, whatever organ is loaded, lives in Settings. Each setting has exactly one home: everything about one stop, including its pitch intervals and its own tuning, lives with the stop in Organ; Tuning holds only what stops share. Tabs stay flat in the top bar while there are few enough to fit.

Sheets that slide over any panel: source picker (choose a rank from any loaded organ), assign control (MIDI-learn or LFO for any number), snapshots (saved versions of the project).

Temporary choices can stay in sheets even when the editor is tiled.

**Top bar, identical everywhere, left to right:** project name (defaults to the organ name), panel tabs (Play, Organ, Sound, Tuning, Library), undo, CPU and memory readout, Panic, Settings.

**Panels and screens.** Each panel can be sent to any screen. One small screen shows panels as tabs. Two jamb screens take a panel each. A large monitor shows several side by side, for example Play with Organ open beside it. On a small screen a sheet goes full-screen with a back arrow.

## First run and everyday flow

Target: sound within two minutes of first launch, with no settings dialog seen.

### First run

1. **Find my organs.** Aristide scans the usual GrandOrgue and Hauptwerk folders, or the user points at one. A small bundled organ guarantees sound with nothing installed.
2. **Learn the console.** "Press a key on each manual, bottom to top, then a pedal." No channel numbers typed. Skippable.
3. **Test sound.** The audio device is chosen automatically and a test note plays. Change it only if it's wrong.
4. **Pick an organ.** The Library shows what was found. Tap one, it loads, and the user lands in Play.

Every day after: open the app and the Library appears. Nothing loads until a project, instrument or organ is chosen (Alex, 22 Sept 2026; this replaces restoring the last instrument).

## Play

Play provides digital keyboards, expression and registration controls even without hardware. Players can hide controls they operate physically. The default registration layout uses stops as large toggles grouped in one column per division, couplers beside them, pistons along the bottom.

- A stop is a rectangle with its name large and its pitch small. On is filled, off is outlined. Minimum target about 60 px, with a comfortable/compact density switch.
- Layout comes from the organ definition, so an imported organ looks right with no effort. Stops can be dragged, and the arrangement is stored in the layer.
- Custom stops look like any other stop with a small mark. Whether a stop is a plain Bourdon or a twelve-voice delay machine is invisible until it's opened.
- Division headings show a small tag when that division's tuning differs from the instrument, for example "meantone, 415".

**Actions on a stop** (long-press or right-click): Edit (opens it in Organ), Duplicate (copies the stop and opens the copy in Organ), Rename, Hide from console, Delete.

**Variants.** Duplicates accumulate, so a stop can be hidden from the console while still usable in pistons. In Organ, variants of the same stop are shown grouped together.

**Also on Play:** MIDI record and playback, as a small transport. It lets players hear themselves from the nave and is the seed of the later DAW ambition.

## Combinations

A combination can store any selection of Aristide parameters (Alex,
18 December 2026). Each entry identifies a parameter and its stored
value. Recall sets only those parameters. An explicit off or zero is
a stored value. An omitted parameter keeps its current value.

General and divisional pistons offer familiar starting selections for
the whole registration or one division. Players can use them immediately
or customise what they capture. A combination can include keyboard
connections, tuning, expression or acoustic settings, even without stops.

For example, a solo combination can draw the Trompette and retire the
Clairon while leaving all other stops and the current swell position
alone. A second combination can change the temperament alone. Recalling
either leaves the other's settings in place.

- A row of numbered generals, Set, Cancel, and large Prev / Next for the stepper.
- To store: press Set, then a piston. To recall: press the piston.
- Divisionals sit under each division's column and can be absent.
- Combinations live in named sets ("Franck Choral 3", "Sunday"), chosen from a dropdown beside the pistons and saved separately from the instrument. One instrument serves many pieces.
- A Sequence window shows the stepper as an ordered list that can be reordered, inserted into and labelled.
- Pistons, Prev and Next can be MIDI-learnt to physical pistons and toe studs.

### Capture and reversal

Let the player define a piston's scope separately from its values.
Show what it will affect. Support a whole registration, a division,
a family of stops or a hand-picked selection. Also explore capturing
recent changes and the differences between two registrations.

A reversible piston remembers what it contributed. If the Bourdon
is on and a piston adds the Bourdon and Trompette, reversing it retires
only the Trompette. Keep intervening changes, including a later explicit
instruction to keep the Trompette on. Apply this principle to other
parameters too. How overlapping temporary controls interact remains open.

### Registration history

Keep the last N registrations automatically in a bounded local file so
the player can recover a sound after restarting Aristide. Allow browsing,
auditioning, returning to the live registration, bookmarking and using
past registrations in combinations or sequences. Keep saved favourites
independent of eviction. Store control values without copying samples
or recording audio. Keep file access off the audio thread.

**Open decisions.** Choose N, the scope of each history file and when
a change earns an entry. A candidate is to remember each registration
actually played, group stop edits between phrases, and keep changes made
under held notes. Continuous pedal and modulation updates should not
consume the history. Auditioning old entries should not displace them.

### Portable registrations and performances

A reusable console profile maps physical or on-screen controls onto an
organ. A portable registration can be translated to another instrument
with either of two goals. Consider moving a French Romantic fonds
registration from Caen to a German Baroque organ.

- **Acoustic matching** seeks the closest available sound to the Caen
  registration. Consider the combined timbre, balance and attack across
  the compass, even if the closest blend uses unexpected stop families.
- **Musical matching** preserves the role of the registration in the
  piece. Choose an idiomatic foundation ensemble on the German organ,
  even when it sounds quite different from Caen.

Use division, family and footage across languages as clues. A similar
name alone cannot establish a good match. Show substitutions, uncertain
matches and missing voices for either goal. Allow corrections and retain
the source registration. The default choice remains open.

A recital can collect pieces with their instruments, console arrangements,
scores, registrations and independent sequences. A player should be able
to reuse the same wiring across pieces with different saved values.

### Independent sequences

A project can run several sequences at once. Start a conventional organ
with one registration sequence. Each sequence has its own position and
controls. Advancing, stopping or restarting one leaves the others running
at their own positions.

For example, a thumb piston advances the registration while a second
sequence moves a sound through the room and a third changes tuning.
The player can step back one registration without rewinding either
of the other sequences.

**Takeover.** By default the most recent deliberate instruction wins for
each parameter. Moving the swell pedal during an automated opening
interrupts that movement. Further updates from the interrupted movement
cannot take control back. A later cue can explicitly change the swell
again. Other parameters and sequences keep running. A musician can
configure different behaviour through a circuit.

**Still open.** Decide how players choose what to capture,
how sequences refer to combinations and how transitions work. Preserve
existing registrations when introducing selective recall. Specify the
storage migration before changing files.

## Organ

Organ edits this organ (23 Sept 2026 · Alex). The left side lists its divisions, each with its stops and couplers, with Add, Remove, Rename, Move and Reorder. Divisions can be added, renamed, reordered and removed. New stops come from any loaded or importable organ's ranks, or as a duplicate of an existing stop. Selecting a stop opens its editor on the right; selecting a coupler or division opens its fields there.

### The stop editor (formerly Build)

The stop editor edits one stop's rule. Keep ordinary changes to sound, pitch, key range and level accessible without requiring the player to understand timelines.

**Header:** stop name, the division it belongs to, a per-stop load figure (a twelve-voice stop uses twelve times the polyphony), and the stop's tuning: follow its division (shown, e.g. "Follows Great: ¼-comma meantone, A = 415"), or its own. The stop's own tuning, and each rank's for a mixture, is edited here and nowhere else.

Each voice row has:

| Field | Meaning |
|---|---|
| Source | A rank from any loaded organ, chosen in the source picker |
| Pitch | Offset in semitones or cents |
| Delay | Time offset in ms |
| Level | Gain for this voice |
| Output | Follow the stop's output, or a specific speaker group |
| Key range | Which keys this voice responds to |
| Tuning | Follow this stop's tuning (default) or keep the source's own |

### Selected direction: piano roll (22 Sept 2026 · Alex)

Alex selected the piano-roll study. The stop editor now proceeds through four clickable
mutations of that direction before connecting the editor. Alex subsequently
selected **Split desk**. The row/table language
above describes the available event fields; it does not prescribe the chosen layout.

- Pitch runs vertically in cents, with **0 cents initially centred**. Time runs
  horizontally. Both axes zoom and pan, with touch and mouse controls, following
  professional DAW piano-roll behaviour.
- There are two relative timelines: **Key down + ms** and **Key up + ms**. Each
  begins with a fixed 0 ms timestamp. Additional shared timestamps are added with
  a button and editable time. Every onset and finite ending references a timestamp;
  moving it moves all attached events. Endings on the same timeline follow starts.
- A new key-down event defaults to **until release**. Its bar points right at the
  edge of the visible roll. A finite event spans its start and ending timestamps.
  An early key-up stops ordinary key-down events and cancels their pending starts.
- **Hold after release** has a right arrow on the key-down roll and a matching left
  arrow on the key-up roll, extending to its finite ending timestamp. A continued
  event must have started before key-up; it is not retriggered by release.
- New events can start after key-up and retain the released key's pitch. All
  release-triggered events and held continuations require a finite ending. These
  programmed events are separate from the sample's ordinary recorded release tail.
- Lines represent the global tuning system, without constraining pitch unless
  **Snap pitch** is enabled. Continuous cents are the default. A regular time grid
  is optional and off by default; timestamp constraints always apply.
- An event can target a rank or a **live reference to another stop in the same
  organ**, executing its complete rule regardless of its console on/off state.
  References compose pitch and timing, reflect later source edits, and must reject
  self-reference and indirect cycles. Rank borrowing across organs remains available.
- The comparison fixture is **Titanique**: Théorbe at 0 ms / 0 cents, Flute 4′ at
  0 ms / +1,250 cents ending at 50 ms, and Ophicleide 32′ at 50 ms / −2 cents.

### Behaviour

- A normal stop is one row. Every new stop starts as a duplicate of an existing one, so there's always sound to modify.
- Add voice appends a row. Théorbe: rows at intervals. Delay stop: rows with delays. Melody stop: rows with both.
- Play a key at any time to hear the current state. There is no apply button.
- Per-key editing: hold a key and edits apply to that key only, including per-pipe level and detuning. Release to return to the whole stop. Keys with overrides are marked on a small keyboard strip.
- Assign control: long-press any number to MIDI-learn a pedal, knob or button, or to attach an LFO. One mechanism for swell-on-LFO, live retuning and everything similar.

**Console and desk.** At the console, rows are large and edited by touch. At a desk, the same data appears as a dense table with typing and multi-select, with the organ's stops listed down the left. Same model, two densities.

## Sound

Sound (formerly Route) is a matrix: sound sources down the side, speaker outputs across the top, tap a cell to connect.

- Outputs are named speaker groups defined in Settings ("Front L+R", "Rear", "Sub"). The groups describe the room, so they belong to Aristide; which groups each part of the organ uses belongs to the organ.
- Sources start at division level. Expand a division to its ranks, and a rank to its pipes, only when needed.
- Inheritance applies: a rank follows its division and a pipe follows its rank unless overridden. Overrides are marked.
- Pipe-level patterns are offered as presets, for example C and C♯ sides to alternating speakers, so nobody taps 61 cells by hand.
- A cell can hold a level, not only on or off, using the standard number behaviour.
- A stop's or voice's Output field in the stop editor is the same data seen from the other side.

A normal user never opens Sound. Everything goes to the main output by default.

## Tuning

Tuning is set by inheritance across four levels: instrument, division, stop, pipe. Each level follows the one above unless overridden. The Tuning tab edits the shared levels, the whole instrument and each division; a stop's, rank's or pipe's own tuning is edited in the stop editor (23 Sept 2026 · Alex).

**The one rule:** tuning belongs to the pipes, not the keys. If the Récit in meantone is coupled to the Grand-orgue in equal temperament, the Récit pipes still sound in meantone, as they would on a physical organ.

### What each level can set

| Setting | Options |
|---|---|
| Reference pitch | A chosen key anchored to any frequency in Hz; A = 440, 415, 392 or 466 are conventional examples |
| Temperament | Equal, as recorded (the sample set's own tuning), historical presets (quarter-comma meantone, Werckmeister, Vallotti, Kirnberger and others), custom |
| Root note | The key the temperament is centred on |
| Tuning system | Any number of equal or unequal pitch steps, conventional twelve-note temperaments, just intonation, imported Scala file |
| Repetition | Optional: 2:1, another ratio or interval, or no repetition at all |
| Key mapping | How a non-twelve scale lands on the keyboard |
| Fine offset | Cents |

### Panel layout

- Left: scope list. "Whole instrument" at the top, then each division. Any scope with an override shows a mark.
- Right: one card for the selected scope. At the top, a toggle: Follow [level above]. When on, inherited values are shown greyed, so what's in effect and where it comes from is always visible. When off, the fields are editable.
- Below the fields: the twelve notes as bars showing each note's deviation in cents. Choosing Custom makes the bars draggable. Playing a key lights its bar. For non-twelve systems the picture shows the scale's steps with the key mapping beneath.

What a normal user sees: "Whole instrument" is already selected, and the card shows pitch and temperament. Two controls.

### Selected direction: scope and card (22 Sept 2026 · Alex)

Alex selected the scope list and tuning card, and requested another iteration
focused on arranging the controls more like a DAW. Keep the scope browser and
one selected-scope card. Compare four clickable arrangements: a channel strip,
a device rack, an editor with a docked inspector, and a tabbed device. Keep
reference pitch, scale settings, fine offset and selected-note editing grouped
consistently within each arrangement. These remain silent design studies until
connected; they must not imply working MIDI, persistence or sound.

Alex broadly preferred **Channel strip**, the first arrangement. He clarified
that neither twelve tones nor octave equivalence may be assumed. A scale's step
count, its optional repeat interval, and its key mapping are separate facts.
2:1 repetition is one choice, not a universal container. Non-repeating pitch
collections must not wrap or extrapolate at their boundaries. Use neutral step
and key identifiers outside conventional note systems, and show intervals from
the reference instead of deviations from twelve-tone equal temperament. Cents
remain a logarithmic interval unit; using them does not imply octave equivalence.
The selected arrangement must handle these cases without moving the main controls.

### Connections

- In Play, long-press a division heading and choose Tuning to open that scope directly.
- A division that differs from the instrument shows a tag under its heading in Play.
- In the stop editor, the stop header holds the stop-level override, each voice row chooses follow-stop or keep-source, and per-pipe detuning is the hold-a-key mode.
- Every tuning value is an ordinary number, so it can be assigned to a control. Retuning a manual to 31 equal from a toe stud needs no extra design.

## Library and loading

The Library lists projects, organs (imported, untouched) and instruments (organs plus a layer) as large cards with name, builder or location, size in memory, and last played.

- Tap a card to open it. Distinguish opening a project from adding an instrument to the current one and from scanning a folder for organs.
- New instrument from this organ creates an empty layer on top. Editing an organ for the first time does this automatically, so the user never has to understand layers to start.
- Snapshots of a project are listed on its card.

**While loading:** a progress bar with the organ's name, a rank count and a cancel button. Nothing else.

When it doesn't fit in memory, Aristide knows before starting and never fails halfway. One modal: "This organ needs 38 GB. You have 24 GB available." Three choices:

1. **Load a lighter version (recommended).** Trims in the least audible order: fewer release samples, then lower bit depth, then shorter loops, stopping as soon as it fits. Reports what it did in one line.
2. **Choose what to load.** A list of ranks with sizes and toggles, and a bar showing the running total against available memory.
3. **Cancel.**

The choice is remembered per organ.

**Borrowed ranks.** In the source picker each rank of another organ shows its size ("+1.2 GB") and loads on its own with a small progress bar in its row. Borrowing one stop never requires loading a whole second organ.

## Settings and errors

Settings (formerly Setup) holds what is configured once for Aristide itself, whatever organ is loaded: the MIDI console, audio, speakers and screens. It is reached from the gear in the top bar and is never required after first run.

- Console: re-run "press a key on each manual", and MIDI-learn pistons, swell pedals and toe studs.
- Audio: device, buffer size, sample rate, with a plain-language latency readout.
- Speakers: name the output groups that appear as columns in Sound.
- Screens: a picture of the connected screens. Move windows between them by dragging or choosing a destination.
- Appearance: choose or customise an Aristide theme and set the control density.

**Errors are modals.** Anything that needs a decision or stops the sound gets a popup: a device unplugged, missing sample files, a borrowed organ that has moved, an organ that can't be opened. One sentence on what happened, one on what to do, one or two buttons. Never a raw error string.

**The playing exception.** A problem that fixes itself, such as a momentary audio glitch, does not raise a modal, because a popup over the pistons mid-piece is worse than the glitch. These are logged and shown in Settings. Anything that actually stops the sound still raises a modal immediately.

## Visual rules

These rules are applied without exceptions, so that the look needs no taste to maintain.

- Aristide has its own visual identity and customisable themes. Start
  with a dark theme and offer a light option. Store the player's choice
  in Aristide. Never import or follow desktop settings, wallpaper colours,
  system themes or window manager configuration.
- Flat and abstract. No wood, ivory or drawknob photographs. Users build custom organs, so the console must not imitate any one instrument.
- Three colours with jobs. One accent for on or active, one for custom or modified, red only for Panic and destructive actions. Everything else is grey. Divisions are told apart by position and heading, not colour.
- One typeface, two weights, three sizes. Stop name large, pitch small, everything else medium.
- Targets of about 60 px on Play in comfortable density.
- Marks, not decoration. The custom-stop mark, the override mark and the tuning tag are the only ornaments, and each means exactly one thing everywhere.
- Use a stock component library with its defaults for everything that isn't the console itself.

Interaction references (borrow behaviour, not looks): Ableton Live for a flat, dense, two-view music tool. RME TotalMix and Dante Controller for routing matrices. Elektron-style step sequencers for editing rows of pitch and time by touch.

## Later, and how to use this spec

Not in version one, though the model leaves room for each:

- A node-graph view of stop rules for desk use
- A DAW-style timeline, growing out of MIDI record and playback
- OSC and scripting control, using the stable parameter names
- Sharing and browsing other people's instruments

### Using this with an AI

1. Give it this whole doc as context every session, so conventions don't drift.
2. Play, Sound, Library, Settings and the organ editor's lists follow strong conventions. Ask for one implementation of each.
3. The stop editor and Tuning are new. For each, ask for four structurally different clickable mocks (for Build: row list, step-sequencer grid, piano-roll, per-key keyboard view), pick by feel, then ask for four mutations of the winner. Repeat until it stops improving.
4. Have a fresh session role-play a first-time organist walking through first run and narrating every hesitation. Treat each hesitation as a bug.
5. Have it screenshot the running UI and check it against Control flow rules and Visual rules.
