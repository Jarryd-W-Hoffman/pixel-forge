@tool
extends EditorPlugin
## Turning the plugin on adds the PixelForgeLive autoload; off removes it.

const AUTOLOAD := "PixelForgeLive"


func _enable_plugin() -> void:
	add_autoload_singleton(AUTOLOAD, "res://addons/pixel_forge_live/pixel_forge_live.gd")


func _disable_plugin() -> void:
	remove_autoload_singleton(AUTOLOAD)
