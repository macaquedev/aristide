# Programmable controls

Alex agreed that every control, including an ordinary stop, can have
programmable behaviour. Conventional organ behaviour is the default.
This is a design decision for Controls and circuits and Stop rules.
The runtime and interface are unchanged.

Distinguish the input, the behaviour that interprets it and the action
it invokes. For example, a press normally toggles the Trompette 8′.
A player can instead make it momentary, drawing it while held.
The stop rule still determines which pipes respond to the keys.
Changing the gesture leaves the pipe programming intact.

A physical piston and an on-screen button can invoke the same behaviour.
One gesture can invoke several actions. Press, hold, release and double
press are examples. Timing and conflict handling remain open.

Decide whether different controls for the same stop can use different
behaviours. Also decide how a temporary change interacts with a stop
already drawn or a registration recalled while the control is held.
