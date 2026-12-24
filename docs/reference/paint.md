# Paint

Dirt Town models have no textures. Every material sits in a **slot** (`paint`, `trim`, `rubber`, `steel`, `dark`, `glass`, `lamp`, `beacon`, `mirror` ...). A material in the `paint` slot is coloured by a **paint area**: a colour the player can repaint. All materials in one area change together. Every other material keeps a fixed colour.

Areas live in the item's `[model.paint]` (name → colour). A material outside every area keeps its own colour, stored in the project.

The **Paint** tab is in the bottom panel.

![The Paint tab: the flatbed truck's ten paint areas](../images/focus/paint-tab.png)

## Paint areas

The top list shows the areas, *Paint areas (N of 32)*: a model has at most 32.

- Click a colour to change it. The model recolours at once (with **View → Colours → Painted**).
- **+ Add** makes a new area (a `.blend` project).
- **✕** (*Remove*) deletes an area. Its materials leave the area and keep their own colour.

## Materials

Each material of the model is listed with its **slot** and its **area**, both drop-downs. For a built mod the list is *Materials in the mesh*.

- When parts are selected, *Picked parts: N materials* lists their materials, with **Assign to area…** to put them all in one area at once, and **Not paintable** to take them out of every area (they keep their own colour).

## Vertex colours (a `.blend` project)

The **Vertex colours** setting decides which materials carry their Blender colour into the mesh as vertex colour:

| Setting | Effect |
|---|---|
| **fixed** (default) | Every material except those in a paint area keeps its colour |
| **all** | Materials in paint areas keep their colour under the paint too |
| **none** | No vertex colour: everything is white under its slot |

How vertex colour and paint combine in the game has not been tried in the game.

## How a `.blend` gets its areas

Auto-setup guesses each material's slot from its name, and groups materials into areas by colour. When there would be more than 32 areas, the least-used are folded into the nearest colour. Check the guesses here. See [Auto-setup](auto-setup.md).

## Common issues

| Symptom | Likely cause | Fix |
|---|---|---|
| A part that should be repaintable keeps a fixed colour | Its material is in no paint area, or its slot is not `paint`. | Put the material in an area (its drop-down, or select the parts → **Assign to area…**), and set its slot to `paint`. |
| Two parts change colour together when they should not | Their materials share an area. | Give one material its own area (**+ Add**, then move it). |
| A colour looks right here but different in the game | The view shows Painted colours; vertex colour and paint combine in the game in ways not tried here. | Check the **Vertex colours** setting (fixed / all / none) and try it in the game. |
| Glass, lamps or tyres look wrong | Their slot was guessed from the material's name. | Set the slot (`glass`, `lamp`, `rubber` ...) in the material's drop-down. |
| **+ Add** is missing | Only a `.blend` project can make new areas (a built mod's areas are in its mesh). | Edit the colours of the existing areas. |
| More than 32 areas | A model has at most 32. | Merge areas; auto-setup folds the least-used into the nearest colour. |
| The view shows Blender's colours, not the paint | **View → Colours** is on *Original*. | Switch to *Painted*. |
