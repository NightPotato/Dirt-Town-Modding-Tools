# Controls window

**Panels → Editors → Key bindings** opens a table of the item's `[[control]]` rows, one row per control, with its bindings for three kinds of device: **Keyboard and mouse**, **Gamepad**, and **Joystick and wheel**. The table follows the window's size. It opens as a pane called **Key bindings**: floating the first time, and dockable like any panel ([Docking](window.md#docking-arrange-the-panels-your-way)).

![The Controls window: one row per control, with its keyboard, gamepad and joystick bindings](../images/focus/controls-window.png)

## Kinds of control

| Kind | Value | Bound as |
|---|---|---|
| **Axis** | −1 to 1: a lever, a stick | Two inputs, `positive / negative` (`PageUp / PageDown`, `W / S`), or one axis input (`LS y`, `-RS x`) |
| **Hold** | 0 or 1 while held | One input |
| **Press** | 1 for one tick | One input |
| **Toggle** | latches on and off | One input |

**+ New control** adds a row of the kind you pick. A press or toggle that a seat works can also say **`shows`** (staging): a condition, such as the `[[value]]` its step script flips. The control then gets a line on the seat card (its label in capitals), lit while the condition stands; clicking the line presses the control. Rows can be renamed and reordered. The order is the control channel order, and an item has at most 32 channels.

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

**The right stick and the camera** (staging build `b9b1e6c63227` and later): a control whose own `pad` is `RS x` or `RS y` with nothing held before it takes the stick from the camera in the seat, while `"LB + RS y"` leaves the camera the stick until LB is held. A control that follows (`like`) the game loader's or dozer's arm, bucket or blade rows (`loader.lift`, `loader.curl`, `dozer.lift`, `dozer.curl`) shares the stick the way that seat does, by the player's Camera stick setting.

## Trying the bindings

The Pose tab's **Simulate** switch drives the machine's rams from the keyboard and gamepad bindings you set here. See [Simulate](joints-rams-pose.md#simulate-experimental).

## Common issues

| Symptom | Likely cause | Fix |
|---|---|---|
| Shift, Ctrl or Alt alone cannot be bound | A lone modifier cannot be caught as a key press. | Use the **Left Shift** (and similar) buttons in the prompt, or type `Left Shift + W`. |
| A gamepad shows `axis 4` instead of `RS x` | The system has no mapping for the pad, so it is read as a raw joystick. | Install an SDL mapping for it, or type the name the game uses (`RS x`). |
| A stick binds the wrong direction | You pushed toward the negative end. | Bind again pushing toward the positive end, or add or remove the leading `-`. |
| A binding is refused or leaves the device unbound | The text does not follow the game's grammar, or is over 64 bytes. | Pick the input from the prompt's list instead of typing. |
| *control '…' needs a label* | Every control (except a select) needs a label for the game's settings. | Give it a label. |
| *N controls: at most 32 and one select* | More than 32 channels. | Remove or merge controls. |
| *a select cannot have a label, ends or bindings* | A select stands for the game's built-in speed-range controls. | Remove those keys from the select. |
| *controls need a [[seat]]* / *is on no [[panel]]* | A control needs someone to work it: a seat, or a panel on a seatless machine. | Add the seat, or put the control on a panel. |
| A control does nothing in Simulate | Simulate reads keyboard, gamepad and joystick bindings; a control with none reads 0. | Bind it here first. |
