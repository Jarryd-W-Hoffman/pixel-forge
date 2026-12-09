# Pixel Forge Live for Godot 4

Art you change in [Pixel Forge](../../README.md) appears in your running game a moment later, without saving or restarting.

**Install:** in Pixel Forge, open **File → Sync to game…** and press **Install the add-on in the Godot project**. Or copy `addons/pixel_forge_live` into your project and turn on **Pixel Forge Live** in **Project Settings → Plugins**. Then tick **Live link** in Pixel Forge and run the game.

It updates `AnimatedSprite2D`/`3D` nodes that use a synced `SpriteFrames`, and `Sprite2D`/`3D` and `TextureRect` nodes that use a synced PNG or sheet. Any of them can also be tagged with the metadata `pixel_forge` = the sprite's name. It's off in release exports.

The manual has the details and the message format: [Live preview in a running game](../../docs/manual/17-git-and-game-engines.md#live-preview-in-a-running-game).
