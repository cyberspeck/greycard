# One white balance menu

WHITE BALANCE had an **As shot** switch and, off Auto's chevron, a menu
of presets (§636). Nothing named the white in force: after Daylight the
button still read Auto, and a tester took it for a drop-down that
"restores to Auto". Now one menu names it and sets it (issue 1078).

## Decided

**One menu, in the row's first place.** It holds As shot and, on a raw,
the six presets, the one in force checked. Auto and Neutral stay
buttons beside it: they are done to the picture, not states it is in.

**This takes back §636's "No shown state".** Its reason stands, that a
preset only sets the two sliders, and is kept: nothing is stored. The
name is worked out from the panel's As shot, temperature, and tint
(`panel::color::white_name`), so no sidecar, preset, sync, or history
changes, an edit from before reads by name too, and there is no second
record to disagree with the sliders. The values are compared as the
sliders print them, whole kelvin and thousandths of Duv, so a white
computed by an import or a sync is named for what the panel says. The
other side of it: Daylight's values set by hand read Daylight, and an
Auto that lands on them would too.

**A Canon's own presets are named too.** Where the file carries them, a
pick sets the camera's light (§1132), which is not in the fixed table.
The name is looked for among the camera's lights first, then in the
table, so an edit picked before §1132 keeps its name. The camera's
lights are its gains read through the edit's profile, as the pick reads
them, and are worked out again at each draw
(`panel::color::show_camera_whites`). After a change of profile the two
numbers stand, as §1132 has it, but are no longer that preset's light,
so the menu reads Custom until it is picked again. A pick refused
because the decode is still on its way leaves the history as it was.

**Custom is reached, not chosen.** Any other white reads Custom. A row
for it would have nothing to do, so there is none, and at a custom
white no row is checked.

**The way back is undo, which reverses §634.** There, As shot switched
off gave back the white it had replaced, because comparing the two
"cost an undo". A menu has no off, so it costs one again, and the
switch's memory is gone. What is lost: with another change made after
As shot, undo takes that one back first. A pick from the menu is a step
of its own even within the save's rest after another white
(`edit::next_change_steps`), so its undo finds the one before. Only
while a film's match is still out are the two one step, as any two
changes are then.

**The camera's white as numbers** was the other use of off: on a fresh
frame it left them on the sliders as a custom white, to sync to others.
Now a slider has to move first; a double-click then puts it back to the
camera's value, and the white stays custom.

**A picture that is not a raw** has As shot alone in the menu: its
sliders are an offset from its own white, against which no preset's
light can be read (§636), and the name is As shot or Custom. A mask's
white balance is a light or an offset of its own, with neither, and has
no menu.

**The button** is Auto's old split button with the whole of it opening
the menu, and the keys handed over and back as §636 has them. It takes
the room the two others leave, so they stand still whichever name it
shows. The dropper gives up its word when the widest name would not
fit, not the name in force, so it does not come and go. A screen reader
hears a button named White balance and the white as its value.

## For what comes next

A white that is a mode of its own, such as a film's reference light,
is a case in `white_name` before the presets' and a row in the menu.

## Limits

- Until a Canon raw is decoded, or its profile read, the camera's lights
  are not known, and a white set from them reads Custom for that moment.
- A camera's preset copied to another body, or to a file without the
  table, reads Custom there: it is copied as its two numbers.
- Two presets that read the same on the sliders are named as the first of
  them: nothing says which was picked.
- `Toggle`'s `end-room`, made for the As shot row, has no user left in
  the window. It stays with its tests, to go in a change of its own.
- The history still says "White balance 5500 K" for a preset, since it
  too has only the values.
