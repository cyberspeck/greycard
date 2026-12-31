# Light's Auto on several frames

Auto in the Light section worked on the open frame only. With several
frames selected it now sets each raw's own Exposure, Highlights,
Shadows, Whites, and Blacks (issue 896). The white balance's Auto is
not part of this.

**The same light as the button's.** A user who opens a frame, waits
for it to finish, and presses Auto must get what the selection gave.
So nothing is estimated from a thumbnail. The worker develops each
frame as an export does, under the frame's own edit: turned, with its
fills made, its lens blur, and its film. It reads the pixels the
button reads, brings them to half floats as the button's texture
holds them, and hands them to the same function
(`greycard_engine::auto_light`). A test compares the two, on the CPU
and on the GPU, to 0.01 on every slider.

**Where they can still differ.** The button also accepts a picture
whose sharpening or fills are still on the way, so a very early press
can read another picture than the finished one. A picture too large
for the card is reduced on the screen, and the button then reads
other points of it than the worker does.

## One frame at a time

The window keeps the queue, not the worker. It sends the next frame
when the one before has landed. The other jobs give the worker the
whole list at once, but here the user goes on editing the frames that
wait. With one frame out, a Stop, a deletion, or another folder needs
nothing taken back.

Each frame waits with its edit and its turn as they were at the
press. Both are compared again before it is sent and again when its
light lands, on the panel too if the frame is open by then. A
difference leaves the frame alone and counts it. All steps carry the
time of the press, so Ctrl+Z over the session takes them in the order
the user worked in.

An open or an edit goes ahead of the next frame. It does not cut
short the develop in hand, as it does not cut short an export's, so
an open can wait for one frame.

## What is left alone

JPEGs and other pictures, read-only sidecars, frames changed or
turned meanwhile, frames no longer listed, and frames that cannot be
read are left as they are, and the status line counts each kind. A
frame whose light is Auto's already counts as set and gets no step.
Quitting drops the frames still waiting; nothing resumes them.
