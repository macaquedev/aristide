# Workspace reference

Alex chose the current Niri and iNiR desktop as inspiration for the
workspace. Use the distinction between the desktop's persistent orientation
cues and the tools summoned on demand when exploring discovery in Aristide.
Alex chose the [overview](../design/ui-flow-spec.md#overview-and-discovery)
as the main way to find, open and move windows. The exact layout remains open.

## Proposed interaction to test

Start with a playable console. Keep the current instrument, workspace
position and Panic within reach. Provide a visible way to open an overview.
Before typing, the player can see their open windows and browse available
tools. Typing narrows the choices. Show which results focus an existing
window and which create one. Give touch users the same choices.

For example, with Grand-Orgue and Récit visible, open the overview and
choose the sequencer. Leave the two divisions at their existing sizes.
Open the overview again and find the sequencer where it was left. Check
that changing workspaces leaves the registration and held notes intact.

Try tight gaps, preset column widths and vertical stacks. Use rounding
to distinguish the edges of windows. Inside a division, leave stop names
and their current state easy to scan. Avoid assigning a permanent tab to
each kind of window.

This is a design reference. No workspace behaviour has been implemented
in this increment. The shell's placement, shortcuts and visual treatment
still need a prototype review on desktop and touch.
