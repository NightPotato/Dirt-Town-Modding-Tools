# Controls window

**Tools → Controls…** opens a table of the item's `[[control]]` rows, one row per control, with its bindings for three kinds of device: **Keyboard and mouse**, **Gamepad**, and **Joystick and wheel**. The table follows the window's size. With **Tools → Dock tools in the view** on, it opens in the view's place instead of floating.

![The Controls window](../images/08-controls-window.png)

## Kinds of control

| Kind | Value | Bound as |
|---|---|---|
| **Axis** | −1 to 1: a lever, a stick | Two inputs, `positive / negative` (`PageUp / PageDown`, `W / S`), or one axis input (`LS y`, `-RS x`) |
| **Hold** | 0 or 1 while held | One input |
| **Press** | 1 for one tick | One input |
| **Toggle** | latches on and off | One input |

**+ New control** adds a row of the kind you pick. Rows can be renamed and reordered. The order is the control channel order, and an item has at most 32 channels.

Each device holds at most two bindings per control, stored as one text or a list of two. Each binding is at most 64 bytes. A text the game cannot read leaves that device unbound, and the checker says so.

## Binding an input

Click a binding cell, then give the input:

- **Axis**: you are asked for the input for the positive end, then the negative end. On a gamepad, push a stick or trigger toward the positive end: it writes `RS y`, or `-RS y` when you pushed the other way (the `-` turns the direction round).
- **Hold**, **press**, **toggle**: one input.
- **Keyboard**: press the key. A lone Shift, Ctrl or Alt cannot be caught as a key press: use the **Left Shift** (and similar) buttons in the prompt, or type it (`Left Shift + W`).
- **Mouse**: click the box in the prompt with the button (`LMB`, `MMB`, `RMB`, `Mouse 4`, `Mouse 5`).
- **Gamepad, joystick, wheel**: the devices are read directly. Move the axis or press the button. For a joystick or wheel, first pick which device it is: **left**, **right**, **wheel**, **pedals**, **shifter** or **handbrake**.
- Or pick the input from the prompt's list (**pick an input**), or type it and press `Enter`.

`Esc` or **Cancel** stops the prompt. With **keep prompting for the next input** on, the prompt moves to the next empty binding by itself.

### How devices are read

A capture waits for one input: a button going down, or an axis moving more than 0.6 from where it rested when the capture began.

- A gamepad the system knows (an SDL mapping, or its driver's own) names its inputs the way the game does: `A`, `B`, `X`, `Y`, `LB`, `RB`, `LT`, `RT`, `Back`, `Start`, `LS click`, `RS click`, `d-pad up` ..., and the axes `LS x`, `LS y`, `RS x`, `RS y`. A trigger is reported as an axis end.
- Any other device gives `<device> x`, `<device> axis 3`, `<device> button 4`.

The binding grammar follows the Controls section of the developers' README.

## Trying the bindings

The Pose tab's **Simulate** switch drives the machine's rams from the keyboard and gamepad bindings you set here. See [Simulate](joints-rams-pose.md#simulate-experimental).
