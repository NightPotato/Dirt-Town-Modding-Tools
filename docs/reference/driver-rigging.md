# Driver rigging

**Panels → Editors → Driver rigging** sets up the figure the game draws in the seat: the `driver` table. The figure sits in the seat, and its hands and feet go to **marks** on the model. A mark is an empty node of the model named `<part>_<mark>`, for example the steering wheel's `cab_wheel_grip_l` or a pedal's `cab_pedal_brake_pad`.

The window needs a model (an item with no `[model]` has nothing to rig) and a seat (add one in the Drive tab first).

![The Driver rigging window on the flatbed truck: all five marks found, and the driver row below](../images/focus/driver-rigging.png)

## Creating the driver

An item with no driver offers two buttons:

| Button | Does |
|---|---|
| **Create the driver from the model** | Fills the figure from the marks the model has, found by their names |
| **Start empty** | Adds an empty `driver` row to fill in by hand |

Once there is a driver, the button reads **Detect again**, and **Remove the driver** takes the row out.

Detection looks for:

- the steering wheel's `grip_l` and `grip_r` marks (or a `knob`). Both hands go on the rim when it has both grips,
- levers and sticks with a `grip` or `knob` mark, for the hands,
- pedals with a `pad` mark, for the feet,
- a shifter, which the right hand throws,
- (staging) a thumb that presses the button on a stick: a `grip` hand with neither `roller` nor `thumb` may say `press = { reach_deg, bend_deg }` (each 0 to 120; the game's roller uses 60 and 70). The model needs the `<stick>_grip_thumb` mark, and the render script brings the thumb down with `Part:press`. Set it in the driver row's hands (JSON, **Edit…**),
- the clip (`Drive_Dozer`, `Drive_Hauler`, `Drive_Truck`), picked from the drive the machine has.

It then reports what it did (*Hands: …*, *Feet: …*, *Clip …, from the drive this machine has*), and what is missing:

- *No hand marks found: add empty nodes named `<part>_grip` or `<part>_knob` to the model.*
- *No pedal pads found: add empty nodes named `<pedal>_pad`.*
- *A rim needs a road drive: none here, so the hands just hold the marks.*

Run on the developers' dozer, hauler and truck, detection rebuilds their hand-written drivers, apart from the rim's figures, which are tuned by hand.

## What the model has

The lower part of the window lists every hand and foot target with a tick, or a cross when the model lacks that node. Below it is the `driver` row's form: seat, clip, the part it sits on, hands, feet and the rim.

**Rim on** (*the wheel turns with the road drive's steer*) only works with a [road drive](drive-and-towing.md#road-drive-trucks).

## In the view and the checker

**View → Seat eye and marks** draws the model's marks as purple dots. Click one to see where it is. The marks have no position of their own to drag (each is a part's origin), so you edit them in Blender.

The checker runs the same test as the window: a hand or foot whose part or mark the model lacks is an error that names the node to add. A grip hand's `roller` and `thumb` keys (an excavator's stick) are checked too.

## Common issues

| Symptom | Likely cause | Fix |
|---|---|---|
| The window says the item has no model | The driver is drawn from the model's marks. | Open the item from a `.blend` or a built mod with a mesh. |
| *The driver sits in the seat: add a seat first* | No `[[seat]]`. | Add one in the Drive tab. |
| *No hand marks found* | The model has no empty nodes named `<part>_grip` or `<part>_knob`. | Add them in Blender (empties parented to the lever or wheel), save, then **Mod Info → Re-read .blend** and **Detect again**. |
| *No pedal pads found* | No `<pedal>_pad` nodes. | Add them the same way. |
| A cross beside a hand or foot target | The model lacks that node; the checker reports the same as an error naming it. | Add the node, or remove that hand or foot. |
| *A rim needs a road drive* | Hands on a steering wheel's rim follow a road drive's steer. | Add a road drive, or leave the hands on the marks. |
| *the driver's on must be the seat's part, and the seat needs a spring for it* | The figure sits on the seat's part. | Set `on` to the seat's part, and give the seat a spring (`travel = 0` on a plain bench). |
| A mark is in the wrong place | Marks are a part's origin, not a position in the item. | Move the empty in Blender and re-read the file. |
