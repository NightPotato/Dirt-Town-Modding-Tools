# Auto-setup

When you open a `.blend`, auto-setup looks at the parts' names and shapes and builds a starter machine from one **template**: bodies, a hull box, a seat, an engine, tracks or axles, controls and a drive, paint areas and material slots, and for a loader or excavator the arm and its joints and rams.

Everything it makes is a **guess to tune**: masses, power, pivots and sizes. What it did and what it guessed is listed under **Mod Info → Model source**. Read those notes.

## Picking a template

**Mod Info → Model source → Auto-setup…** opens *Auto-setup: what kind of machine is this?*. It lists the templates, marks the one *suggested for this model*, and **Build it** rebuilds the item. It **replaces** the current parts and item, so do it before you start editing.

## The templates

| Template | Builds |
|---|---|
| **Static object** | One body and the model: no seat, tracks or drive. A deck, a pallet, scenery you can tow. |
| **Tracked machine** | A hull on a pair of tracks, with an engine, seat, controls and a hydrostatic drive. Tracks are sized from objects named *track*, *tread* or *crawler*; without them, from the hull (set x, width, radius and spacing under Drive). |
| **Tracked loader** | A tracked machine plus lift arms and a bucket on hinges, with rams, a pump and their controls. Arms are told by *arm*, *boom* or *lift*; the bucket by *bucket* or *bkt*. Without them it builds a plain tracked machine and says so. |
| **Tracked excavator** | A tracked undercarriage, a house that turns without stops on a slew hinge, and a boom, stick and bucket on hinges held in the house's plane, with a ram each, a braked swing ram, a pump and controls. Parts: *boom*; *stick*, *dipper* or *arm*; *bucket* or *bkt*; tracks, shoes, rollers, carriage, base or chassis stay the undercarriage; everything else is the house. No coupler, thumb, hoses or dig screen. |
| **Wheeled machine (rigid)** | One body on two axle lines (single axles, or a bogie of two), a wheel drive with gears and brakes, an engine, a seat and controls. Format 2 wheels on axles do not steer, so it drives straight. |
| **Wheeled machine, articulated** | A tractor and a trailer frame on a hitch articulation that steers (a steer row) and rolls (a roll spring), wheels on two axle lines, a wheel drive. The hauler's layout; the model is split at the hitch. |

## How the suggestion is made

1. **Wheels on the ground**: objects named *tire* or *tyre* (or *wheel* where nothing is named tyre) seed one wheel each; rims and hubs inside a tyre join it. Only wheels standing on the ground count (a spare on a rack does not), and small round things such as flywheels are dropped. Wheels are grouped into axle lines by where they stand along the machine. With two or more axle lines and tyres (or no tracks), it is a **wheeled** machine: **articulated** when an object's name has *articulated*, *hitch* or *trailer*, otherwise **rigid**.
2. Otherwise, with tracks and a boom, stick and bucket: **tracked excavator**.
3. With tracks, arms and a bucket: **tracked loader**.
4. With tracks: **tracked machine**.
5. Anything else: **static object**.

Hidden objects are not counted.

### How parts are told apart

A name is split into lower-case words: on anything that is not a letter or digit, on camelCase, and between letters and digits (`LiftArm_L2` is *lift*, *arm*, *l*, *2*). An object belongs to the first match among its own name, its bone, and the objects it hangs from, nearest first.

### Which way is front

The front axis is guessed from the tracks (or, failing that, the loader's arms), which are long along it. Check it under **Mod Info → Model source → Front faces** ([Mod Info and items](mod-info-and-items.md#model-source)).

### Paint and slots

Each material's slot is guessed from its name, and materials are grouped into paint areas by colour. At most 32 areas: the least-used fold into the nearest colour. See [Paint](paint.md).

## After auto-setup

- Check the front faces the right way.
- Put any mis-sorted parts on the right body ([Outliner](outliner.md)).
- Fit the boxes ([Bodies, parts and collision shapes](bodies-and-shapes.md)).
- Move the pivots onto the pins and set the stops ([Joints, rams and the pose preview](joints-rams-pose.md)).
- Tune masses, power and rates, then export and try it in the game.

## Common issues

| Symptom | Likely cause | Fix |
|---|---|---|
| It built tracks for a wheeled truck (or the opposite) | The names did not give it away. | **Auto-setup…** and pick the right template. Name tyres *tire* / *tyre* and tracks *track* / *tread* / *crawler*. |
| *no objects named track, tread or crawler: the tracks are sized from the hull* | No track objects. | Set the track pair's `x`, width, radius and spacing under Drive. |
| *no arm and bucket objects were recognised: built a plain tracked machine* | Arms and bucket were not found by name. | Name them *arm* / *boom* / *lift* and *bucket* / *bkt*, re-read, run auto-setup again; or add the joints by hand. |
| A spare wheel became a wheel | Only wheels on the ground count, but a low spare may stand near it. | Leave the spare out of the model, or move it in Blender. |
| Pivots are off by some centimetres | Pivots are guessed from the parts' boxes. | Use the joint's target button and click the real pin ([Joints](joints-rams-pose.md#placing-a-joint)). |
| The wheeled machine drives straight only | Format 2 axles do not steer; the rigid template makes no steering. | Use the articulated template, or add a road drive ([Drive](drive-and-towing.md)). |
| Wrong paint areas or slots | Guessed from material names and colours. | Fix them in the [Paint](paint.md) tab. |
