# Rigging and posing

Some animation is a part turning: an arm waving, a head nodding, a door swinging. Redrawing the part every frame is slow and makes it wobble. With the **Pose** tool (<kbd>J</kbd>) you draw each part once, give it a joint, and turn it. Pixel Forge redraws the part in every pose for you, and can fill in the frames between two poses.

![A figure waving: the arm swings up from its side with the elbow bending, then back down. The arm is drawn once; every frame is a pose.](images/rig.gif)

## How it works

- Each part that moves on its own goes on its own layer: the body, the upper arm, the hand.
- A layer (or a group) with a **pivot** is a **bone**: it turns around its pivot.
- Bones follow the layer groups. Put the forearm in a group inside the arm group, and turning the arm swings the forearm with it. Turning the forearm group bends only the forearm.
- Each frame keeps its own pose for each bone: an angle and a move. The cel's pixels are the part's **rest art** (its drawing before posing) turned and moved. Exports, onion skin, the live link and scripts all see ordinary pixels.

```mermaid
flowchart TD
    body["Body (no pivot: stays still)"]
    arm["Arm group · pivot at the shoulder"]
    upper["Upper arm layer"]
    fore["Forearm group · pivot at the elbow"]
    hand["Hand layer"]
    arm --> upper
    arm --> fore
    fore --> hand
```

## Set up a rig

1. Draw the character at rest with each moving part on its own layer, in groups that match how it hangs together (arm → forearm → hand).
2. Choose the **Pose** tool (<kbd>J</kbd>, the stick figure).
3. Click a part. If it has no joint yet, the click sets its **pivot** there: click the shoulder for an upper arm. To give a group a pivot, select the group in the timeline and click. <kbd>Ctrl</kbd>+click moves an existing pivot.

With the Pose tool out, each joint shows as a circle on the canvas, with a line to the joint it hangs from. The current part's joint is yellow.

![The Pose tool on the raised frame: blue circles mark the shoulder and elbow joints with a line between them, the elbow highlighted. The tool options show "Forearm: turned −45°", buttons for Reset pose, Remove pivot and Use this frame's art, Smoothing set to RotSprite, and Tween poses.](images/pose-tool.png)

## Pose

- **Drag** a part to turn it around its pivot. Clicking picks the top part under the pointer, so you can go straight from the hand to the body.
- **Shift+drag** moves it instead (a hop, a head bob).
- **Reset pose** puts the current part back at rest in this frame. **Remove pivot** puts it back at rest in every frame and forgets the joint.
- **Smoothing**: **RotSprite** keeps turned lines clean and one pixel wide. **Nearest neighbour** is crisper and blockier.

Each drag is one undo step.

## Tween poses

1. Make the frames (for example, **Duplicate** the rest frame seven times).
2. Pose the first and last frame of a move.
3. Shift-click the frame numbers to select from the first to the last.
4. Choose an easing (**Ease in-out** starts and stops gently) and press **Tween poses**.

Every bone's angle and move are blended between the two poses in the frames between. A blank in-between frame gets the part too: it's drawn from the same rest art.

```text
for each frame f between a and b:
    t = easing((f − a) / (b − a))
    for each bone: angle = lerp(angle at a, angle at b, t), move likewise
    redraw every rigged part in f

redraw part L in frame f:
    M = I
    for each bone B from the outermost group around L down to L itself:
        M = M · move(B) · turn(B's angle around B's pivot)
    pixel (x, y) = rest art at M⁻¹ (x + ½, y + ½)        # RotSprite samples an 8× Scale2x copy
```

## Changing a part's drawing

A posed cel is redrawn from the rest art whenever its pose changes, so painting on a posed frame lasts only until you turn that part again. To change a part everywhere:

1. Go to a frame where the part is at rest (not turned or moved), usually the first.
2. Draw the change there.
3. Press **Use this frame's art**. Every pose of that part is redrawn from the new drawing.

## Tips

- Leave a pixel or two of overlap at each joint (draw the upper arm a little into the shoulder) so no gap opens when it turns.
- Small turns of thin parts look jagged with any rotation. Long, thick parts and turns of 15° or more read best.
- Rigs are saved in `.pxf` files. Aseprite, PNG and GIF exports get the posed pixels.
