//! Play mode: drive the real app with scripted input, for dogfooding and
//! end-to-end checks. `PF_PLAY=folder` makes the app read commands from
//! `folder/commands.txt` while it runs (lines appended later are picked up
//! too) and turn them into genuine input events, the same ones a mouse and
//! keyboard send, so menus, panels, dialogs and the canvas all respond as
//! they would to a person. `shot NAME` saves `folder/NAME.png`; every
//! command run is noted in `folder/log.txt`.
//!
//! ```text
//! move X Y             point at X, Y (window pixels)
//! click X Y [right] [shift|ctrl|alt]   press and release there (dclick: twice)
//! drag X1 Y1 X2 Y2 [STEPS] [right] [shift|ctrl|alt]   press, move in STEPS, release
//! down X Y / to X Y / up             hold, move while held, let go
//! key [Ctrl+][Shift+][Alt+]NAME      a key: A, Z, Enter, Escape, F11, OpenBracket…
//! type TEXT            text, as from the keyboard
//! scroll X Y DY        the wheel at X, Y (DY > 0 scrolls up)
//! answer PATH|cancel   what the next file dialog returns (instead of opening)
//! wait N               let N frames pass
//! shot NAME            save a screenshot as NAME.png
//! quit                 close the app
//! ```

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Mutex;

/// Scripted answers for file dialogs, taken in order (`None`: cancelled).
static ANSWERS: Mutex<VecDeque<Option<PathBuf>>> = Mutex::new(VecDeque::new());

/// The next scripted file-dialog answer, if a session queued one:
/// `Some(None)` is a cancelled dialog.
pub fn take_answer() -> Option<Option<PathBuf>> {
    ANSWERS.lock().ok()?.pop_front()
}

use eframe::egui;

/// One frame's worth of input: the events, and the modifiers held.
#[derive(Clone, Debug, Default, PartialEq)]
struct Step {
    events: Vec<egui::Event>,
    modifiers: egui::Modifiers,
    shot: Option<String>,
    quit: bool,
}

/// The running session: where commands come from and what's left to send.
pub struct Play {
    folder: PathBuf,
    read: usize,
    steps: VecDeque<Step>,
    pointer: egui::Pos2,
    /// Frames to let pass before the next step (after a screenshot, so it
    /// arrives before more input).
    idle: u32,
    /// Modifier keys held down.
    held: egui::Modifiers,
}

impl Play {
    /// From `PF_PLAY`, if it's set.
    pub fn from_env() -> Option<Play> {
        let folder = PathBuf::from(std::env::var_os("PF_PLAY")?);
        std::fs::create_dir_all(&folder).ok()?;
        let _ = std::fs::write(folder.join("log.txt"), "");
        Some(Play {
            folder,
            read: 0,
            steps: VecDeque::new(),
            pointer: egui::pos2(-10.0, -10.0),
            idle: 0,
            held: egui::Modifiers::NONE,
        })
    }

    /// Where the pointer is, to draw it (screenshots have no real cursor).
    pub fn pointer(&self) -> egui::Pos2 {
        self.pointer
    }

    fn log(&self, line: &str) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .append(true)
            .open(self.folder.join("log.txt"))
        {
            let _ = writeln!(f, "{line}");
        }
    }

    /// Pick up commands added since last time.
    fn poll(&mut self) {
        let Ok(text) = std::fs::read_to_string(self.folder.join("commands.txt")) else {
            return;
        };
        // only whole lines: one still being written waits for its newline
        let lines: Vec<&str> = text.split_inclusive('\n').collect();
        while self.read < lines.len() && lines[self.read].ends_with('\n') {
            let line = lines[self.read].trim();
            self.read += 1;
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            match parse(line, self.pointer) {
                Ok((steps, end)) => {
                    self.log(&format!("ok   {line}"));
                    self.pointer = end;
                    self.steps.extend(steps);
                }
                Err(e) => self.log(&format!("ERR  {line}: {e}")),
            }
        }
    }

    /// Called by eframe before each frame: add this frame's events.
    pub fn feed(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.poll();
        raw.focused = true;
        if self.idle > 0 {
            self.idle -= 1;
            return;
        }
        let Some(step) = self.steps.pop_front() else {
            return;
        };
        if step.modifiers != self.held {
            raw.events
                .push(egui::Event::ModifiersChanged(step.modifiers));
            self.held = step.modifiers;
        }
        raw.events.extend(step.events);
        if let Some(name) = step.shot {
            let path = self.folder.join(format!("{name}.png"));
            let done = self.folder.join("log.txt");
            ctx.request_screenshot(move |img| {
                let [w, h] = img.resolution();
                let bytes: Vec<u8> = img
                    .pixels()
                    .iter()
                    .flat_map(|c| c.to_srgba_unmultiplied())
                    .collect();
                let r = image::save_buffer(
                    &path,
                    &bytes,
                    w as u32,
                    h as u32,
                    image::ExtendedColorType::Rgba8,
                );
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(&done) {
                    let _ = match r {
                        Ok(()) => writeln!(f, "shot {}", path.display()),
                        Err(e) => writeln!(f, "ERR  shot {}: {e}", path.display()),
                    };
                }
            });
            self.idle = 3;
        }
        if step.quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

fn pos(words: &[&str], at: usize) -> Result<egui::Pos2, String> {
    let n = |i: usize| -> Result<f32, String> {
        words
            .get(i)
            .ok_or("missing a number")?
            .parse::<f32>()
            .map_err(|_| format!("'{}' isn't a number", words[i]))
    };
    Ok(egui::pos2(n(at)?, n(at + 1)?))
}

fn moved(p: egui::Pos2) -> Step {
    Step {
        events: vec![egui::Event::PointerMoved(p)],
        ..Default::default()
    }
}

fn button(p: egui::Pos2, button: egui::PointerButton, pressed: bool) -> Step {
    held(p, button, pressed, egui::Modifiers::NONE)
}

fn held(p: egui::Pos2, button: egui::PointerButton, pressed: bool, m: egui::Modifiers) -> Step {
    Step {
        events: vec![egui::Event::PointerButton {
            pos: p,
            button,
            pressed,
            modifiers: m,
        }],
        modifiers: m,
        ..Default::default()
    }
}

/// Modifiers named among a command's words: shift, ctrl, alt.
fn held_keys(words: &[&str]) -> egui::Modifiers {
    let mut m = egui::Modifiers::NONE;
    for w in words {
        match *w {
            "shift" => m.shift = true,
            "ctrl" => {
                m.ctrl = true;
                m.command = true;
            }
            "alt" => m.alt = true,
            _ => {}
        }
    }
    m
}

fn which(words: &[&str]) -> egui::PointerButton {
    if words.contains(&"right") {
        egui::PointerButton::Secondary
    } else if words.contains(&"middle") {
        egui::PointerButton::Middle
    } else {
        egui::PointerButton::Primary
    }
}

/// A key and its modifiers: "Ctrl+Shift+Z".
fn key(spec: &str) -> Result<(egui::Key, egui::Modifiers), String> {
    let mut m = egui::Modifiers::NONE;
    let mut parts: Vec<&str> = spec.split('+').collect();
    let name = parts.pop().ok_or("no key")?;
    for p in parts {
        match p.to_ascii_lowercase().as_str() {
            "ctrl" | "cmd" => {
                m.ctrl = true;
                m.command = true;
            }
            "shift" => m.shift = true,
            "alt" => m.alt = true,
            other => return Err(format!("unknown modifier '{other}'")),
        }
    }
    let k = egui::Key::from_name(name).ok_or(format!("unknown key '{name}'"))?;
    Ok((k, m))
}

/// A command as the frames it takes, and where it leaves the pointer.
fn parse(line: &str, pointer: egui::Pos2) -> Result<(Vec<Step>, egui::Pos2), String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let b = which(&words);
    let mut out = Vec::new();
    let mut end = pointer;
    match words[0] {
        "move" => {
            end = pos(&words, 1)?;
            out.push(moved(end));
        }
        "click" | "dclick" => {
            end = pos(&words, 1)?;
            out.push(moved(end));
            let times = if words[0] == "dclick" { 2 } else { 1 };
            let m = held_keys(&words);
            for _ in 0..times {
                out.push(held(end, b, true, m));
                out.push(held(end, b, false, m));
            }
        }
        "drag" => {
            let from = pos(&words, 1)?;
            end = pos(&words, 3)?;
            let n = words
                .get(5)
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(12)
                .max(1);
            let m = held_keys(&words);
            out.push(moved(from));
            out.push(held(from, b, true, m));
            for i in 1..=n {
                let mut s = moved(from.lerp(end, i as f32 / n as f32));
                s.modifiers = m;
                out.push(s);
            }
            out.push(held(end, b, false, m));
        }
        "down" => {
            end = pos(&words, 1)?;
            out.push(moved(end));
            out.push(button(end, b, true));
        }
        "to" => {
            end = pos(&words, 1)?;
            out.push(moved(end));
        }
        "up" => out.push(button(pointer, b, false)),
        "key" => {
            let (k, m) = key(words.get(1).ok_or("which key?")?)?;
            let ev = |pressed| egui::Event::Key {
                key: k,
                physical_key: Some(k),
                pressed,
                repeat: false,
                modifiers: m,
            };
            out.push(Step {
                events: vec![ev(true)],
                modifiers: m,
                ..Default::default()
            });
            out.push(Step {
                events: vec![ev(false)],
                modifiers: m,
                ..Default::default()
            });
        }
        "type" => {
            let text = line.trim_start()["type".len()..].trim_start().to_string();
            out.push(Step {
                events: vec![egui::Event::Text(text)],
                ..Default::default()
            });
        }
        "scroll" => {
            end = pos(&words, 1)?;
            let dy: f32 = words
                .get(3)
                .ok_or("how far?")?
                .parse()
                .map_err(|_| "bad distance")?;
            out.push(moved(end));
            out.push(Step {
                events: vec![egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: egui::vec2(0.0, dy),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            });
        }
        "wait" => {
            let n: usize = words
                .get(1)
                .ok_or("how many frames?")?
                .parse()
                .map_err(|_| "bad count")?;
            out.extend(std::iter::repeat_n(Step::default(), n));
        }
        "answer" => {
            let rest = line.trim_start()["answer".len()..].trim();
            if rest.is_empty() {
                return Err("answer needs a path, or cancel".into());
            }
            let answer = (rest != "cancel").then(|| PathBuf::from(rest));
            if let Ok(mut a) = ANSWERS.lock() {
                a.push_back(answer);
            }
        }
        "shot" => out.push(Step {
            shot: Some(words.get(1).ok_or("shot needs a name")?.to_string()),
            ..Default::default()
        }),
        "quit" => out.push(Step {
            quit: true,
            ..Default::default()
        }),
        other => return Err(format!("unknown command '{other}'")),
    }
    Ok((out, end))
}

/// Draw the pointer, as screenshots have none.
pub fn draw_pointer(ctx: &egui::Context, at: egui::Pos2) {
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Debug,
        egui::Id::unique("play-pointer"),
    ));
    let arrow = vec![
        at,
        at + egui::vec2(0.0, 14.0),
        at + egui::vec2(4.0, 10.0),
        at + egui::vec2(9.0, 10.0),
    ];
    painter.add(egui::Shape::convex_polygon(
        arrow,
        egui::Color32::WHITE,
        egui::Stroke::new(1.0, egui::Color32::BLACK),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_is_move_press_release() {
        let (steps, end) = parse("click 10 20", egui::Pos2::ZERO).unwrap();
        assert_eq!(steps.len(), 3);
        assert_eq!(end, egui::pos2(10.0, 20.0));
        assert!(matches!(
            steps[1].events[0],
            egui::Event::PointerButton { pressed: true, .. }
        ));
    }

    #[test]
    fn a_drag_moves_in_steps_and_ends_where_it_says() {
        let (steps, end) = parse("drag 0 0 100 0 4", egui::Pos2::ZERO).unwrap();
        assert_eq!(steps.len(), 1 + 1 + 4 + 1);
        assert_eq!(end, egui::pos2(100.0, 0.0));
        assert_eq!(
            steps[3].events[0],
            egui::Event::PointerMoved(egui::pos2(50.0, 0.0))
        );
    }

    #[test]
    fn keys_carry_their_modifiers() {
        let (k, m) = key("Ctrl+Shift+Z").unwrap();
        assert_eq!(k, egui::Key::Z);
        assert!(m.ctrl && m.command && m.shift && !m.alt);
        assert!(key("Hyper+Z").is_err());
        assert!(key("NotAKey").is_err());
    }

    #[test]
    fn bad_commands_say_why() {
        assert!(parse("click 10", egui::Pos2::ZERO).is_err());
        assert!(parse("fly 1 2", egui::Pos2::ZERO).is_err());
        assert!(parse("wait x", egui::Pos2::ZERO).is_err());
    }

    #[test]
    fn up_lets_go_where_the_pointer_is() {
        let (steps, end) = parse("up", egui::pos2(5.0, 6.0)).unwrap();
        assert_eq!(end, egui::pos2(5.0, 6.0));
        assert_eq!(
            steps[0].events[0],
            egui::Event::PointerButton {
                pos: egui::pos2(5.0, 6.0),
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE
            }
        );
    }
}
