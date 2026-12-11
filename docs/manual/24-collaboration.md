# Live collaboration

Two or more people can draw on the same document at once, each in their own Pixel Forge, over the local network: a home or office network, the same Wi-Fi, or a VPN that joins two places into one network. You see what the others draw as they draw it, stroke by stroke, and everyone's pointer shows on everyone else's canvas with their name beside it.

![Alex hosts a 40×28 village scene, and Sam, Jo and Priya join from their own Pixel Forges. Their pointers glide over Alex's canvas with name tags in their colours while Sam adds the roof and the moon, Jo a tree and Priya a door and a window, each shape appearing as it's finished. The Collaborate window shows the address 192.168.1.20:47120, code K7PX4M and all four people; the status bar says "Shared with 3 others".](images/collaborate.gif)

The recording above is a real session: three more copies of Pixel Forge connected over the network, seen from the host's screen.

## Host a document

1. Open the document to share, then choose **File → Collaborate…**.
2. Type **Your name**, the name others will see (it's remembered).
3. Choose **Start sharing**. The window shows this computer's **address** and a six-character **code**.
4. Tell the others the address and code.

Everyone who joins appears under **People**. **Remove** hangs up on someone, and **Stop sharing** ends the session for everyone. The status bar says how many others are in.

## Join a session

1. Choose **File → Collaborate…**.
2. Type **Your name**, the host's **Address** (such as `192.168.1.20:47120`; leave off the port and 47120 is assumed) and the **Code**. The code ignores case, spaces and dashes.
3. Choose **Join**.

The host's document opens in a new tab named **Shared by** the host, so whatever you had open is left alone. Draw as usual. To leave, choose **Leave** in the Collaborate window, or close or switch away from the shared tab.

## See where everyone is

- **Pointers** with names, on the canvas.
- **Selections**: what someone has selected shows as a dashed box in their colour, when you're on the same frame.
- **Layers**: coloured dots on a layer's row in the layers panel show who's working on it (rest the pointer on the name to see who).
- **Follow**: click **Follow** beside someone in the Collaborate window and your view goes where theirs is: the same frame, the same part of the canvas, the same zoom, and it keeps up as they move. Scroll or zoom yourself to stop, or click it again. It's handy for "look at this" and for watching someone work.

## Chat

Type in the box under **Chat** in the Collaborate window and press <kbd>Enter</kbd>. Everyone sees it, with your name in your colour, and a new message also shows in the status bar. Messages are up to 500 characters and last for the session.

## What's shared

Everything in the document: pixels on every layer and frame, layers, frames, tags, the palette, slices, the grid and guides, and colour variants. The view isn't (unless you follow someone): each person zooms, scrolls, picks tools and colours, and plays the animation on their own.

Each person's tab is their own copy. To keep the result, someone saves it (any of you can, under any name).

## How it works

The host's copy is the one that counts. Everyone else sends their changes to the host. The host applies each change in the order it arrives and passes it on to everyone, the person who made it included.

```mermaid
sequenceDiagram
    participant A as Alex (host)
    participant S as Sam
    participant J as Jo
    S->>A: pixels Sam changed
    Note over A: apply, in arrival order
    A->>S: Sam's pixels (back to Sam too)
    A->>J: Sam's pixels
    A->>A: Alex draws
    A->>S: Alex's pixels
    A->>J: Alex's pixels
```

Because everyone applies the host's stream, everyone ends up with the same picture, even when two people paint the same pixel at the same moment. Whoever's change reached the host last wins that pixel, everywhere.

While someone is drawing, everyone else sees the stroke grow, about 20 times a second, as a **preview** drawn over their canvas (without grid lines, so it's easy to tell from finished work). A preview never goes into anyone's document. When the person lets go, the finished change is sent for real and the preview is cleared, so a stroke can't half-arrive or tangle with someone else's.

Changes from others wait while you're partway through a stroke or have a floating selection (their previews still show), then land as soon as you finish. What's sent is the difference from what everyone last agreed on:

```text
after each finished edit:
    if only pixels changed since everyone last agreed:
        send the runs of changed pixels       (image, start, colours)
    else:                                     (a layer, frame, tag, palette … changed)
        send the whole document               (a .pxf, compressed)
    remember the document as agreed

while drawing, every 50 ms if the stroke has changed:
    send the stroke so far as a draft         (shown, not applied)

on a change from someone else:
    apply it to the document and to what's agreed
    if hosting: pass it on to everyone
```

Pixel art is small, so even a whole document is usually a few kilobytes.

Undo works on your own steps. Undoing a step that changed pixels restores the rectangle around your stroke to how it was before you drew, including anything someone else painted inside it since. Undoing a layer, frame or other whole-document change puts the whole document back as it was before it, which also undoes anything the others did since; the result is shared like any other change, so everyone stays the same. When someone else's change reshapes the document (a new canvas size, or frames or layers added or removed), your undo history is cleared, because its steps no longer fit.

## Safety

- **Only your network.** The host listens on port 47120 (you can choose another), so people on the same network can reach it. It isn't on the internet unless your router forwards that port.
- **Only with the code.** A guest must give the code to get anything. Each wrong code makes the guest wait a second, and after 20 wrong codes the host lets no one else in for the rest of the session.
- **Only while you share.** Nothing listens until you choose Start sharing, and it stops with Stop sharing, or when you quit or leave the shared tab.
- What travels is the document and pointers, unencrypted. Don't share secrets on a network you don't trust.

If others can't connect, the host's firewall may be blocking the port: allow Pixel Forge, or the port, on private networks.

The browser version can't host or join: browsers don't let pages open network connections of their own.

## Tips

- **Split the work by layer.** Two people painting different layers never get in each other's way, and their changes merge exactly.
- **Talk over the edits.** A voice call alongside works well; the pointers show what someone means by "here".
- **Across the internet**, join the two networks with a VPN such as WireGuard or Tailscale and use the host's VPN address.
