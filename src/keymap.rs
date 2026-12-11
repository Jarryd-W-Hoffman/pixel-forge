//! Keyboard shortcuts: every action that has one, its default keys, and
//! the user's own choices (saved in settings as text like `"Ctrl+Shift+Z"`).

use std::collections::BTreeMap;

use eframe::egui::{self, Key};

use crate::tools::Tool;

/// Something a shortcut can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    New,
    Open,
    Save,
    SaveAs,
    CloseTab,
    NextTab,
    PrevTab,
    ExportPng,
    ExportAnimation,
    Preferences,
    Undo,
    Redo,
    SelectAll,
    Deselect,
    DeleteSelection,
    Commit,
    Cancel,
    NewBrush,
    Tool(Tool),
    SwapColours,
    BrushSmaller,
    BrushBigger,
    PrevFrame,
    NextFrame,
    PlayPause,
    FitWindow,
    ToggleGrid,
    ToggleHistory,
    TogglePanels,
    RepeatScript,
    ScriptEditor,
    TileFlipH,
    TileFlipV,
    TileTurn,
    MoveCelsLeft,
    MoveCelsRight,
    Tween,
    CommandPalette,
    FocusMode,
}

impl Action {
    /// Every action, grouped as the Preferences dialog lists them.
    pub fn all() -> Vec<Action> {
        use Action::*;
        let mut v = vec![
            New,
            Open,
            Save,
            SaveAs,
            CloseTab,
            NextTab,
            PrevTab,
            ExportPng,
            ExportAnimation,
            Preferences,
            Undo,
            Redo,
            SelectAll,
            Deselect,
            DeleteSelection,
            Commit,
            Cancel,
            NewBrush,
        ];
        v.extend(crate::tools::Tool::ALL.map(Action::Tool));
        v.extend([
            SwapColours,
            BrushSmaller,
            BrushBigger,
            PrevFrame,
            NextFrame,
            PlayPause,
            FitWindow,
            ToggleGrid,
            ToggleHistory,
            TogglePanels,
            CommandPalette,
            FocusMode,
            RepeatScript,
            ScriptEditor,
            TileFlipH,
            TileFlipV,
            TileTurn,
            MoveCelsLeft,
            MoveCelsRight,
            Tween,
        ]);
        v
    }

    /// Which heading it's listed under.
    pub fn group(self) -> &'static str {
        use Action::*;
        match self {
            New | Open | Save | SaveAs | CloseTab | NextTab | PrevTab | ExportPng
            | ExportAnimation | Preferences => "Files and tabs",
            Undo | Redo | SelectAll | Deselect | DeleteSelection | Commit | Cancel | NewBrush => {
                "Editing"
            }
            Tool(_) => "Tools",
            SwapColours | BrushSmaller | BrushBigger => "Colour and brush",
            PrevFrame | NextFrame | PlayPause | MoveCelsLeft | MoveCelsRight | Tween => "Animation",
            FitWindow | ToggleGrid | ToggleHistory | TogglePanels | CommandPalette | FocusMode => {
                "View"
            }
            RepeatScript | ScriptEditor => "Scripts",
            TileFlipH | TileFlipV | TileTurn => "Tilemaps",
        }
    }

    /// The name settings files use: stable, unlike labels.
    pub fn id(self) -> String {
        use Action::*;
        match self {
            New => "new",
            Open => "open",
            Save => "save",
            SaveAs => "save-as",
            CloseTab => "close-tab",
            NextTab => "next-tab",
            PrevTab => "previous-tab",
            ExportPng => "export-png",
            ExportAnimation => "export-animation",
            Preferences => "preferences",
            Undo => "undo",
            Redo => "redo",
            SelectAll => "select-all",
            NewBrush => "new-brush",
            Deselect => "deselect",
            DeleteSelection => "delete-selection",
            Commit => "commit",
            Cancel => "cancel",
            Tool(t) => return format!("tool.{}", t.label().to_lowercase().replace(' ', "-")),
            SwapColours => "swap-colours",
            BrushSmaller => "brush-smaller",
            BrushBigger => "brush-bigger",
            PrevFrame => "previous-frame",
            NextFrame => "next-frame",
            PlayPause => "play-pause",
            FitWindow => "fit-window",
            ToggleGrid => "toggle-grid",
            ToggleHistory => "toggle-history",
            TogglePanels => "toggle-panels",
            RepeatScript => "repeat-script",
            ScriptEditor => "script-editor",
            TileFlipH => "tile-flip-h",
            TileFlipV => "tile-flip-v",
            TileTurn => "tile-turn",
            MoveCelsLeft => "move-cels-left",
            MoveCelsRight => "move-cels-right",
            Tween => "tween",
            CommandPalette => "command-palette",
            FocusMode => "focus-mode",
        }
        .into()
    }

    pub fn label(self) -> String {
        use Action::*;
        crate::i18n::tr(match self {
            New => "New canvas",
            Open => "Open",
            Save => "Save",
            SaveAs => "Save as",
            CloseTab => "Close tab",
            NextTab => "Next tab",
            PrevTab => "Previous tab",
            ExportPng => "Export PNG",
            ExportAnimation => "Export animation",
            Preferences => "Preferences",
            Undo => "Undo",
            Redo => "Redo",
            SelectAll => "Select all",
            NewBrush => "New brush from selection",
            Deselect => "Deselect",
            DeleteSelection => "Clear the selection",
            Commit => "Put down a floating selection",
            Cancel => "Cancel the stroke / deselect",
            Tool(t) => return t.label().to_string(),
            SwapColours => "Swap colours",
            BrushSmaller => "Smaller brush",
            BrushBigger => "Bigger brush",
            PrevFrame => "Previous frame",
            NextFrame => "Next frame",
            PlayPause => "Play / pause",
            FitWindow => "Fit to window",
            ToggleGrid => "Pixel grid on / off",
            ToggleHistory => "Undo history window",
            TogglePanels => "Hide or show the panels",
            RepeatScript => "Repeat the last script",
            ScriptEditor => "Open the script editor",
            TileFlipH => "Flip the tile to place left-right",
            TileFlipV => "Flip the tile to place top-bottom",
            TileTurn => "Turn the tile to place a quarter",
            MoveCelsLeft => "Move the selected cels a frame left",
            MoveCelsRight => "Move the selected cels a frame right",
            Tween => "Tween cels…",
            CommandPalette => "Command palette…",
            FocusMode => "Focus mode",
        })
        .into()
    }

    pub fn defaults(self) -> Vec<Binding> {
        use Action::*;
        let ctrl = |k| Binding::key(k, true, false, false);
        let ctrl_shift = |k| Binding::key(k, true, true, false);
        let plain = |k| Binding::key(k, false, false, false);
        match self {
            New => vec![ctrl(Key::N)],
            Open => vec![ctrl(Key::O)],
            Save => vec![ctrl(Key::S)],
            SaveAs => vec![ctrl_shift(Key::S)],
            CloseTab => vec![ctrl(Key::W)],
            NextTab => vec![ctrl(Key::Tab)],
            PrevTab => vec![ctrl_shift(Key::Tab)],
            ExportPng => vec![ctrl(Key::E)],
            ExportAnimation => vec![ctrl_shift(Key::E)],
            Preferences => vec![ctrl(Key::Comma)],
            Undo => vec![ctrl(Key::Z)],
            Redo => vec![ctrl_shift(Key::Z), ctrl(Key::Y)],
            SelectAll => vec![ctrl(Key::A)],
            Deselect => vec![ctrl(Key::D)],
            DeleteSelection => vec![plain(Key::Delete), plain(Key::Backspace)],
            NewBrush => vec![ctrl(Key::B)],
            Commit => vec![plain(Key::Enter)],
            Cancel => vec![plain(Key::Escape)],
            Tool(t) => vec![Binding::key(t.key().0, false, t.key().1, false)],
            SwapColours => vec![plain(Key::X)],
            BrushSmaller => vec![plain(Key::OpenBracket)],
            BrushBigger => vec![plain(Key::CloseBracket)],
            PrevFrame => vec![plain(Key::Comma)],
            NextFrame => vec![plain(Key::Period)],
            PlayPause => vec![plain(Key::P)],
            FitWindow => vec![plain(Key::Num0)],
            ToggleGrid => vec![Binding::Text('#')],
            ToggleHistory => vec![ctrl_shift(Key::H)],
            TogglePanels => vec![plain(Key::Tab)],
            RepeatScript => vec![ctrl_shift(Key::R)],
            ScriptEditor => vec![ctrl_shift(Key::J)],
            TileFlipH => vec![Binding::key(Key::H, false, true, false)],
            TileFlipV => vec![Binding::key(Key::V, false, true, false)],
            TileTurn => vec![Binding::key(Key::T, false, true, false)],
            MoveCelsLeft => vec![Binding::key(Key::Comma, false, false, true)],
            MoveCelsRight => vec![Binding::key(Key::Period, false, false, true)],
            Tween => vec![],
            CommandPalette => vec![ctrl(Key::K), ctrl_shift(Key::P)],
            FocusMode => vec![plain(Key::F11)],
        }
    }
}

/// One key combination, or a typed character (for symbols like `#` that
/// sit on different keys in different keyboard layouts).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    Key {
        key: Key,
        /// Ctrl, or Cmd on a Mac.
        ctrl: bool,
        shift: bool,
        alt: bool,
    },
    Text(char),
}

impl Binding {
    pub fn key(key: Key, ctrl: bool, shift: bool, alt: bool) -> Self {
        Binding::Key {
            key,
            ctrl,
            shift,
            alt,
        }
    }

    /// The key just pressed in `event`, as a binding.
    pub fn from_event(event: &egui::Event) -> Option<Self> {
        match event {
            egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => Some(Binding::key(
                *key,
                modifiers.command,
                modifiers.shift,
                modifiers.alt,
            )),
            _ => None,
        }
    }

    /// `"Ctrl+Shift+Z"`, `"B"`, `"#"`: how menus show it and settings save it.
    pub fn text(&self) -> String {
        match *self {
            Binding::Key {
                key,
                ctrl,
                shift,
                alt,
            } => {
                let mut s = String::new();
                if ctrl {
                    s += if cfg!(target_os = "macos") {
                        "Cmd+"
                    } else {
                        "Ctrl+"
                    };
                }
                if shift {
                    s += "Shift+";
                }
                if alt {
                    s += "Alt+";
                }
                s + key_name(key)
            }
            Binding::Text(c) => c.to_string(),
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        let parts: Vec<&str> = s.split('+').collect();
        let (last, mods) = parts.split_last()?;
        let (mut ctrl, mut shift, mut alt) = (false, false, false);
        for m in mods {
            match m.to_ascii_lowercase().as_str() {
                "ctrl" | "cmd" | "command" => ctrl = true,
                "shift" => shift = true,
                "alt" | "option" => alt = true,
                _ => return None,
            }
        }
        if let Some(key) = key_from_name(last) {
            return Some(Binding::key(key, ctrl, shift, alt));
        }
        let mut chars = last.chars();
        match (chars.next(), chars.next(), mods.is_empty()) {
            (Some(c), None, true) if !c.is_alphanumeric() => Some(Binding::Text(c)),
            _ => None,
        }
    }

    /// Was this pressed this frame?
    pub fn pressed(&self, input: &egui::InputState) -> bool {
        match *self {
            Binding::Key {
                key,
                ctrl,
                shift,
                alt,
            } => {
                let m = input.modifiers;
                input.key_pressed(key) && m.command == ctrl && m.shift == shift && m.alt == alt
            }
            Binding::Text(c) => {
                !input.modifiers.command
                    && input.events.iter().any(|e| match e {
                        egui::Event::Text(t) => t.chars().eq([c]),
                        _ => false,
                    })
            }
        }
    }
}

/// Short names for keys: "0" rather than "Num0", "[" rather than
/// "OpenBracket".
fn key_name(key: Key) -> &'static str {
    match key {
        Key::OpenBracket => "[",
        Key::CloseBracket => "]",
        Key::Comma => ",",
        Key::Period => ".",
        _ => key.symbol_or_name(),
    }
}

fn key_from_name(s: &str) -> Option<Key> {
    match s {
        "[" => Some(Key::OpenBracket),
        "]" => Some(Key::CloseBracket),
        "," => Some(Key::Comma),
        "." => Some(Key::Period),
        _ => Key::from_name(s),
    }
}

/// The shortcuts in use: the defaults, with the user's changes on top.
#[derive(Clone, Debug, PartialEq)]
pub struct Keymap {
    bindings: Vec<(Action, Vec<Binding>)>,
}

impl Default for Keymap {
    fn default() -> Self {
        Self {
            bindings: Action::all()
                .into_iter()
                .map(|a| (a, a.defaults()))
                .collect(),
        }
    }
}

impl Keymap {
    /// Defaults plus the overrides saved in settings (action id → keys).
    /// Unknown actions and unreadable keys are skipped.
    pub fn with_overrides(saved: &BTreeMap<String, Vec<String>>) -> Self {
        let mut map = Self::default();
        for (action, keys) in &mut map.bindings {
            if let Some(texts) = saved.get(&action.id()) {
                *keys = texts.iter().filter_map(|t| Binding::parse(t)).collect();
            }
        }
        map
    }

    /// Just what differs from the defaults, for saving.
    pub fn overrides(&self) -> BTreeMap<String, Vec<String>> {
        self.bindings
            .iter()
            .filter(|(a, keys)| *keys != a.defaults())
            .map(|(a, keys)| (a.id(), keys.iter().map(Binding::text).collect()))
            .collect()
    }

    pub fn get(&self, action: Action) -> &[Binding] {
        self.bindings
            .iter()
            .find(|(a, _)| *a == action)
            .map(|(_, k)| k.as_slice())
            .unwrap_or(&[])
    }

    pub fn set(&mut self, action: Action, keys: Vec<Binding>) {
        if let Some((_, k)) = self.bindings.iter_mut().find(|(a, _)| *a == action) {
            *k = keys;
        }
    }

    /// Give `binding` to `action` alone: any other action using it loses it.
    pub fn assign(&mut self, action: Action, binding: Binding) {
        for (a, keys) in &mut self.bindings {
            if *a != action {
                keys.retain(|k| *k != binding);
            }
        }
        self.set(action, vec![binding]);
    }

    /// The first key for `action`, for menus ("" if none).
    pub fn label(&self, action: Action) -> String {
        self.get(action)
            .first()
            .map(Binding::text)
            .unwrap_or_default()
    }

    /// The actions whose shortcut was pressed this frame.
    pub fn triggered(&self, input: &egui::InputState) -> Vec<Action> {
        self.bindings
            .iter()
            .filter(|(_, keys)| keys.iter().any(|k| k.pressed(input)))
            .map(|(a, _)| *a)
            .collect()
    }

    /// Which action (other than `action`) already uses `binding`.
    pub fn used_by(&self, binding: Binding, action: Action) -> Option<Action> {
        self.bindings
            .iter()
            .find(|(a, keys)| *a != action && keys.contains(&binding))
            .map(|(a, _)| *a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_round_trips() {
        for b in [
            Binding::key(Key::Z, true, true, false),
            Binding::key(Key::B, false, false, false),
            Binding::key(Key::OpenBracket, false, false, false),
            Binding::key(Key::Num0, false, false, true),
            Binding::key(Key::F5, true, false, true),
            Binding::key(Key::Tab, true, true, false),
            Binding::Text('#'),
        ] {
            assert_eq!(Binding::parse(&b.text()), Some(b), "{}", b.text());
        }
        assert_eq!(
            Binding::parse("cmd+shift+z"),
            Some(Binding::key(Key::Z, true, true, false))
        );
        assert_eq!(Binding::parse("Hyper+Z"), None);
        assert_eq!(Binding::parse("Ctrl+#"), None);
        assert_eq!(Binding::key(Key::Num0, false, false, false).text(), "0");
    }

    #[test]
    fn defaults_are_unique_and_ids_distinct() {
        let map = Keymap::default();
        let all = Action::all();
        for a in &all {
            for b in map.get(*a) {
                assert_eq!(map.used_by(*b, *a), None, "{} shared by {a:?}", b.text());
            }
        }
        let mut ids: Vec<String> = all.iter().map(|a| a.id()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), all.len());
        assert_eq!(Action::Tool(Tool::Wand).id(), "tool.magic-wand");
    }

    #[test]
    fn overrides_save_only_changes() {
        let mut map = Keymap::default();
        assert!(map.overrides().is_empty());
        // give B (the pencil's key) to the eraser: the pencil loses it
        let b = Binding::key(Key::B, false, false, false);
        map.assign(Action::Tool(Tool::Eraser), b);
        assert_eq!(map.get(Action::Tool(Tool::Pencil)), &[]);
        assert_eq!(map.label(Action::Tool(Tool::Eraser)), "B");
        let saved = map.overrides();
        assert_eq!(saved.len(), 2);
        assert_eq!(saved["tool.eraser"], vec!["B".to_string()]);
        assert_eq!(saved["tool.pencil"], Vec::<String>::new());
        assert_eq!(Keymap::with_overrides(&saved), map);
    }

    #[test]
    fn exact_modifiers_match() {
        let ev = |key, modifiers| egui::RawInput {
            events: vec![
                egui::Event::ModifiersChanged(modifiers),
                egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                },
            ],
            ..Default::default()
        };
        let ctx = egui::Context::default();
        let run = |raw: egui::RawInput| {
            let mut got = Vec::new();
            let mut out = ctx.run_ui(raw, |ui| {
                got = Keymap::default().triggered(&ui.input(|i| i.clone()))
            });
            out.textures_delta.clear();
            got
        };
        assert_eq!(
            run(ev(Key::Z, egui::Modifiers::COMMAND)),
            vec![Action::Undo]
        );
        let cs = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
        assert_eq!(run(ev(Key::Z, cs)), vec![Action::Redo]);
        assert_eq!(
            run(ev(Key::M, egui::Modifiers::NONE)),
            vec![Action::Tool(Tool::Select)]
        );
        assert_eq!(run(ev(Key::M, egui::Modifiers::COMMAND)), vec![]);
        assert_eq!(
            run(ev(Key::S, egui::Modifiers::COMMAND)),
            vec![Action::Save]
        );
    }
}
