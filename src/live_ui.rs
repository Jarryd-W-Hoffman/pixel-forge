//! The live link in the app: sending the sprite to running games a moment
//! after each change, and its part of the Sync to game dialog.

use crate::i18n::{plural, tr, trf};
use eframe::egui::{self, Ui};

use crate::app::App;
use crate::live::{self, Link};
use crate::sync::{self, Exports, Kind};

/// The link's state in the app.
#[derive(Default)]
pub struct Live {
    pub link: Option<Link>,
    /// Why it couldn't listen (another Pixel Forge has the port, say).
    pub error: Option<String>,
    /// The tab and revision last sent.
    sent: Option<(u64, u64)>,
    /// Games connected at the last look: a new one gets the current art.
    games: usize,
    /// Not before this time (seconds), while it keeps changing.
    next: f64,
    /// Another port than [`live::PORT`] (tests use any free one: 0).
    pub port: Option<u16>,
}

impl App {
    /// Start or stop the link to follow Preferences, and send changes.
    pub fn tick_live(&mut self, ctx: &egui::Context) {
        if !self.settings.prefs.live_link || crate::platform::WEB {
            if self.live.link.is_some() || self.live.error.is_some() {
                self.live = Live::default();
            }
            return;
        }
        if self.live.link.is_none() && self.live.error.is_none() {
            match Link::start(self.live.port.unwrap_or(live::PORT)) {
                Ok(link) => self.live.link = Some(link),
                Err(e) => self.live.error = Some(e),
            }
        }
        let Some(link) = &self.live.link else {
            return;
        };
        // games come and go on their own: look again soon
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
        let games = link.games();
        let joined = games > self.live.games;
        self.live.games = games;
        if games == 0 {
            self.live.sent = None;
            return;
        }
        let state = (self.tab_id, self.revision);
        if self.live.sent == Some(state) && !joined {
            return;
        }
        let now = ctx.input(|i| i.time);
        if now < self.live.next {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(self.live.next - now));
            return;
        }
        self.live.next = now + live::INTERVAL;
        self.live.sent = Some(state);
        let (key, name) = match &self.path {
            Some(p) => (
                p.to_string_lossy().into_owned(),
                p.file_stem()
                    .map_or(self.name.clone(), |s| s.to_string_lossy().into_owned()),
            ),
            None => (format!("tab {}", self.tab_id), self.name.clone()),
        };
        for i in 0..self.doc.variants.len() {
            let slug = self.doc.variants[i].slug();
            link.send(
                format!("{key}#{slug}"),
                format!("{name}_{slug}"),
                self.path.clone(),
                crate::variants::variant_doc(&self.doc, i),
            );
        }
        link.send(key, name, self.path.clone(), self.doc.clone());
    }

    /// A word for the status bar while games are linked.
    pub fn live_status(&self) -> Option<String> {
        let link = self.live.link.as_ref()?;
        let n = link.games();
        (n > 0).then(|| plural(n, "Live: {n} game", "Live: {n} games", &[]))
    }
}

/// The live link's part of the Sync to game dialog.
pub fn live_ui(app: &mut App, ui: &mut Ui, exports: &Exports) {
    if crate::platform::WEB {
        return;
    }
    ui.separator();
    ui.strong(tr("Live preview in a running game"));
    let mut on = app.settings.prefs.live_link;
    if ui
        .checkbox(&mut on, tr("Live link: send each change to games running on this computer"))
        .on_hover_text(tr(
            "The game shows the new art a moment later, without saving or restarting. Debug builds only.",
        ))
        .changed()
    {
        app.settings.prefs.live_link = on;
        app.save_settings();
    }
    if on {
        match (&app.live.link, &app.live.error) {
            (Some(link), _) => {
                ui.weak(plural(
                    link.games(),
                    "Listening on port {port}: {n} game connected",
                    "Listening on port {port}: {n} games connected",
                    &[("port", &link.port)],
                ));
            }
            (None, Some(e)) => {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    trf(
                        "Couldn't listen on port {port} (is another Pixel Forge open?): {error}",
                        &[("port", &live::PORT), ("error", e)],
                    ),
                );
            }
            _ => {}
        }
    }
    let root = app.path.as_ref().and_then(|project| {
        exports
            .targets
            .iter()
            .filter(|t| t.kind == Kind::Godot)
            .find_map(|t| sync::godot_root(&sync::resolve(project, t)).map(|r| r.to_path_buf()))
    });
    match root {
        Some(root) if live::godot_installed(&root) => {
            ui.weak(tr(
                "The Godot project has the Pixel Forge Live add-on: run the game and draw.",
            ));
        }
        Some(root) => {
            ui.horizontal(|ui| {
                if ui.button(tr("Install the add-on in the Godot project")).clicked() {
                    match live::install_godot(&root) {
                        Ok(_) => app.notify(tr(
                            "Installed. If Godot is open, turn on Pixel Forge Live in Project Settings → Plugins",
                        )),
                        Err(e) => app.notify(trf("Couldn't install it: {error}", &[("error", &e)])),
                    }
                }
                ui.weak(tr("Adds addons/pixel_forge_live and turns it on"));
            });
        }
        None => {
            ui.weak(tr(
                "Add a Godot target to install the game's side, or copy integrations/godot into any Godot project.",
            ));
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::document::Document;
    use std::io::Read;
    use std::time::Duration;

    fn tick(a: &mut App, ctx: &egui::Context, t: f64) {
        ctx.begin_pass(egui::RawInput {
            time: Some(t),
            ..Default::default()
        });
        a.tick_live(ctx);
        ctx.end_pass().textures_delta.clear();
    }

    /// The name in the next message a game gets.
    fn next_name(game: &mut std::net::TcpStream) -> String {
        let mut head = [0u8; 8];
        game.read_exact(&mut head).unwrap();
        let n = u32::from_be_bytes(head[4..8].try_into().unwrap()) as usize;
        let mut info = vec![0u8; n + 4];
        game.read_exact(&mut info).unwrap();
        let p = u32::from_be_bytes(info[n..].try_into().unwrap()) as usize;
        let mut png = vec![0u8; p];
        game.read_exact(&mut png).unwrap();
        let v: serde_json::Value = serde_json::from_slice(&info[..n]).unwrap();
        v["name"].as_str().unwrap().to_string()
    }

    #[test]
    fn changes_reach_a_game_while_the_link_is_on() {
        let ctx = egui::Context::default();
        let mut a = App::with_document(Document::new(4, 4));
        a.name = "slime".into();
        a.live.port = Some(0);
        tick(&mut a, &ctx, 0.0);
        assert!(a.live.link.is_none(), "off until Preferences turn it on");

        a.settings.prefs.live_link = true;
        tick(&mut a, &ctx, 0.1);
        let port = a.live.link.as_ref().unwrap().port;
        let mut game = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        game.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut t = 0.2;
        while a.live.games == 0 {
            assert!(t < 50.0, "the game never showed up");
            std::thread::sleep(Duration::from_millis(20));
            tick(&mut a, &ctx, t);
            t += 0.1;
        }
        assert_eq!(
            next_name(&mut game),
            "slime",
            "a game that joins gets the art"
        );
        assert_eq!(a.live_status().as_deref(), Some("Live: 1 game"));

        // an edit goes out, but not more often than INTERVAL
        t += 1.0;
        a.mark_modified();
        tick(&mut a, &ctx, t);
        assert_eq!(next_name(&mut game), "slime");
        a.mark_modified();
        tick(&mut a, &ctx, t + 0.01);
        assert_eq!(a.live.sent.unwrap().1, a.revision - 1, "too soon: waits");
        tick(&mut a, &ctx, t + live::INTERVAL + 0.01);
        assert_eq!(a.live.sent.unwrap().1, a.revision, "then sends");
        assert_eq!(next_name(&mut game), "slime");

        a.settings.prefs.live_link = false;
        tick(&mut a, &ctx, t + 1.0);
        assert!(a.live.link.is_none(), "turning it off closes it");
    }
}
