//! Live collaboration in the app: hosting or joining a session, keeping
//! the document in step with everyone else's, and showing where the
//! others are pointing. See [`crate::collab`] for how it works.

use std::collections::VecDeque;

use eframe::egui::{self, Color32, Painter, Pos2, Rect, RichText, Stroke, Ui};
use serde_json::json;

use crate::app::App;
use crate::collab::{self, Event, Msg, Net, Runs};
use crate::document::Document;
use crate::i18n::{tr, trf};
use crate::raster::Point;

/// Someone else's pointer on the canvas.
#[derive(Clone, Debug, PartialEq)]
pub struct Cursor {
    pub who: usize,
    pub name: String,
    pub at: Option<Point>,
    /// The frame and layer they're on.
    pub frame: usize,
    pub layer: usize,
    /// Their selection's box (x, y, w, h), if any.
    pub sel: Option<[i32; 4]>,
    /// What they're looking at: the canvas point at the middle of their
    /// view, and their zoom.
    pub view: Option<[f32; 3]>,
}

impl Cursor {
    /// Read someone's presence from a cursor message.
    pub fn from_json(who: usize, v: &serde_json::Value) -> Cursor {
        let at = match (v["x"].as_i64(), v["y"].as_i64()) {
            (Some(x), Some(y)) => Some((x as i32, y as i32)),
            _ => None,
        };
        let nums = |key: &str| -> Option<Vec<f64>> {
            let a = v[key].as_array()?;
            a.iter().map(|n| n.as_f64()).collect()
        };
        Cursor {
            who,
            name: v["name"].as_str().unwrap_or("").chars().take(32).collect(),
            at,
            frame: v["frame"].as_u64().unwrap_or(0) as usize,
            layer: v["layer"].as_u64().unwrap_or(0) as usize,
            sel: nums("sel")
                .filter(|n| n.len() == 4)
                .map(|n| [n[0] as i32, n[1] as i32, n[2] as i32, n[3] as i32]),
            view: nums("view")
                .filter(|n| n.len() == 3 && n.iter().all(|x| x.is_finite()) && n[2] > 0.0)
                .map(|n| [n[0] as f32, n[1] as f32, n[2] as f32]),
        }
    }
}

/// The session, while there is one, and the Collaborate window's fields.
pub struct Collab {
    pub net: Option<Net>,
    /// Hosting (else joining or joined).
    pub host: bool,
    /// The session code (the host's, or the one typed to join).
    pub code: String,
    /// A guest is in once the host has sent the document.
    pub joined: bool,
    /// The tab being shared.
    tab: u64,
    /// The document as everyone's been told it is.
    base: Option<Document>,
    /// The revision last compared with `base`.
    sent: u64,
    /// Everyone in the session: the host first. (id, name)
    pub people: Vec<(usize, String)>,
    pub cursors: Vec<Cursor>,
    /// Strokes others are drawing right now, shown over the canvas until
    /// they let go: (who, pixels so far).
    pub drafts: Vec<(usize, Runs)>,
    /// Our own stroke: what was last sent as a draft, and when.
    draft: Option<(Runs, f64)>,
    /// Changes waiting for the current stroke to finish.
    waiting: VecDeque<Event>,
    /// The presence last sent, and when (seconds).
    pointer: (String, f64),
    /// Our id in the session (the host's is 0).
    pub me: usize,
    /// Whose view we're following, and the view we last set (so moving
    /// it ourselves stops following).
    pub follow: Option<usize>,
    followed: Option<(f32, egui::Vec2)>,
    /// Chat: (who, name, text), oldest first.
    pub chat: Vec<(usize, String, String)>,
    pub chat_input: String,
    // the Collaborate window
    pub open: bool,
    pub address: String,
    pub port: u16,
    pub status: Option<String>,
    /// This machine's network address, as the host shows it.
    pub lan: Option<String>,
}

impl Default for Collab {
    fn default() -> Self {
        Self {
            net: None,
            host: false,
            code: String::new(),
            joined: false,
            tab: 0,
            base: None,
            sent: 0,
            people: Vec::new(),
            cursors: Vec::new(),
            drafts: Vec::new(),
            draft: None,
            waiting: VecDeque::new(),
            pointer: (String::new(), 0.0),
            me: 0,
            follow: None,
            followed: None,
            chat: Vec::new(),
            chat_input: String::new(),
            open: false,
            address: String::new(),
            port: collab::PORT,
            status: None,
            lan: None,
        }
    }
}

/// Cursor colours, by who: the host's first.
const COLOURS: [Color32; 6] = [
    Color32::from_rgb(255, 170, 60),
    Color32::from_rgb(90, 200, 255),
    Color32::from_rgb(140, 230, 110),
    Color32::from_rgb(240, 110, 200),
    Color32::from_rgb(250, 230, 90),
    Color32::from_rgb(170, 140, 255),
];

pub fn colour(who: usize) -> Color32 {
    COLOURS[who % COLOURS.len()]
}

fn snapshot(doc: &Document) -> Option<Msg> {
    crate::io::to_pxf_as(doc, crate::io::PxfLayout::Packed)
        .ok()
        .map(|b| Msg::new(collab::SNAPSHOT, b))
}

impl App {
    /// The name others see.
    pub fn collab_name(&self) -> String {
        let n = self.settings.collab_name.trim();
        if n.is_empty() {
            std::env::var("USER")
                .or_else(|_| std::env::var("USERNAME"))
                .unwrap_or_else(|_| "Pixel Forge".into())
        } else {
            n.to_string()
        }
    }

    /// Start hosting the current document.
    pub fn host_session(&mut self) {
        self.host_session_with(collab::new_code());
    }

    pub fn host_session_with(&mut self, code: String) {
        self.commit_floating();
        match Net::host(self.collab.port, code.clone(), self.collab_name()) {
            Ok(net) => {
                let port = net.port;
                self.collab = Collab {
                    net: Some(net),
                    host: true,
                    code,
                    joined: true,
                    tab: self.tab_id,
                    base: Some(self.doc.clone()),
                    sent: self.revision,
                    people: vec![(0, self.collab_name())],
                    open: true,
                    port,
                    lan: collab::local_address().map(|ip| ip.to_string()),
                    address: std::mem::take(&mut self.collab.address),
                    ..Default::default()
                };
            }
            Err(e) => {
                self.collab.status = Some(trf(
                    "Couldn't listen on port {port}: {error}",
                    &[("port", &self.collab.port), ("error", &e)],
                ))
            }
        }
    }

    /// Join the session at `collab.address` with `collab.code`.
    pub fn join_session(&mut self) {
        let (addr, code) = (self.collab.address.clone(), self.collab.code.clone());
        self.collab.net = Some(Net::join(addr, code, self.collab_name()));
        self.collab.host = false;
        self.collab.joined = false;
        self.collab.people.clear();
        self.collab.cursors.clear();
        self.collab.waiting.clear();
        self.collab.status = Some(tr("Joining…").into());
    }

    /// Hang up (and say why, if `why`).
    pub fn stop_session(&mut self, why: Option<String>) {
        let keep = Collab {
            open: self.collab.open,
            address: std::mem::take(&mut self.collab.address),
            code: if self.collab.host {
                String::new()
            } else {
                std::mem::take(&mut self.collab.code)
            },
            port: self.collab.port,
            status: why.clone(),
            ..Default::default()
        };
        self.collab = keep;
        if let Some(w) = why {
            self.notify(w);
        }
    }

    /// Whether a stroke, floating selection or the like is under way:
    /// others' changes wait for it, and ours aren't sent yet.
    fn collab_busy(&self) -> bool {
        self.gesture.is_some() || self.floating.is_some()
    }

    /// Each frame: send our changes and pointer, apply everyone else's.
    pub fn tick_collab(&mut self, now: f64) {
        let Some(net) = &self.collab.net else {
            return;
        };
        let events = net.poll();
        if self.collab.joined && self.collab.tab != self.tab_id {
            // the shared document's tab was closed or left
            return self.stop_session(Some(
                tr("Sharing stopped: the shared document's tab was left").into(),
            ));
        }
        if !self.collab_busy() {
            self.collab_flush();
            if self.collab.draft.take().is_some() {
                // the stroke's done (and sent): clear its preview everywhere
                self.collab_send(&collab::draft_msg(0, &Runs::default()), None);
            }
        } else if self.gesture.is_some() && self.floating.is_none() {
            self.collab_draft(now);
        }
        for e in events {
            let waits = match &e {
                Event::Joined { .. } => self.collab.host,
                Event::Message { msg, .. } => {
                    matches!(msg.kind, collab::SNAPSHOT | collab::PIXELS)
                }
                _ => false,
            };
            if waits || !self.collab.waiting.is_empty() && matches!(e, Event::Message { .. }) {
                self.collab.waiting.push_back(e);
            } else {
                self.collab_event(e);
            }
        }
        while !self.collab_busy() {
            let Some(e) = self.collab.waiting.pop_front() else {
                break;
            };
            self.collab_event(e);
        }
        if self.collab.net.is_some() && self.collab.joined {
            self.collab_follow();
            self.collab_pointer(now);
        }
    }

    /// Mid-stroke: show the others what we're drawing, at most every
    /// 50 ms. It's only a preview: it goes into no one's document.
    fn collab_draft(&mut self, now: f64) {
        if !self.collab.joined {
            return;
        }
        // (the revision only moves when a stroke ends, so look at the pixels)
        if self
            .collab
            .draft
            .as_ref()
            .is_some_and(|(_, at)| now - at < 0.05)
        {
            return;
        }
        let Some(base) = &self.collab.base else {
            return;
        };
        let Some(runs) = Runs::diff(base, &self.doc) else {
            return; // more than pixels: wait for the real change
        };
        if self
            .collab
            .draft
            .as_ref()
            .is_some_and(|(last, _)| *last == runs)
        {
            return;
        }
        let msg = collab::draft_msg(0, &runs);
        self.collab.draft = Some((runs, now));
        self.collab_send(&msg, None);
    }

    /// Send whatever's changed since everyone was last told.
    fn collab_flush(&mut self) {
        if !self.collab.joined || self.revision == self.collab.sent {
            return;
        }
        self.collab.sent = self.revision;
        let Some(base) = &self.collab.base else {
            return;
        };
        if *base == self.doc {
            return;
        }
        let msg = match Runs::diff(base, &self.doc) {
            Some(r) if r.is_empty() => None,
            Some(r) => Some(Msg::new(collab::PIXELS, r.encode())),
            None => snapshot(&self.doc),
        };
        self.collab.base = Some(self.doc.clone());
        if let Some(m) = msg {
            self.collab_send(&m, None);
        }
    }

    /// To everyone (host), or to the host (guest).
    fn collab_send(&self, msg: &Msg, except: Option<usize>) {
        if let Some(net) = &self.collab.net {
            if self.collab.host {
                net.broadcast(msg, except);
            } else {
                net.send(0, msg);
            }
        }
    }

    /// Where we are, as others see it: pointer, frame, layer,
    /// selection and view. Sent when it changes, at most every 40 ms.
    fn collab_pointer(&mut self, now: f64) {
        let at = self.hover_px.filter(|&(x, y)| {
            x >= 0 && y >= 0 && x < self.doc.width as i32 && y < self.doc.height as i32
        });
        let cell = self.view.cell();
        let centre = [
            self.doc.width as f32 / 2.0 - self.view.pan.x / cell.x,
            self.doc.height as f32 / 2.0 - self.view.pan.y / cell.y,
            self.view.zoom,
        ];
        let sel = self.selection.as_ref().map(|s| [s.x, s.y, s.w, s.h]);
        let v = json!({
            "who": self.collab.me,
            "name": self.collab_name(),
            "x": at.map(|p| p.0),
            "y": at.map(|p| p.1),
            "frame": self.frame,
            "layer": self.layer,
            "sel": sel,
            "view": centre,
        });
        let text = v.to_string();
        if text == self.collab.pointer.0 || now - self.collab.pointer.1 < 0.04 {
            return;
        }
        self.collab.pointer = (text, now);
        self.collab_send(&Msg::json(collab::CURSOR, &v), None);
    }

    /// Keep our view on the person we're following: their frame, the
    /// middle of their view and their zoom. Moving the view ourselves
    /// stops it.
    fn collab_follow(&mut self) {
        let Some(who) = self.collab.follow else {
            return;
        };
        if let Some((zoom, pan)) = self.collab.followed {
            if (zoom, pan) != (self.view.zoom, self.view.pan) {
                self.collab.follow = None;
                self.collab.followed = None;
                return;
            }
        }
        let Some(c) = self.collab.cursors.iter().find(|c| c.who == who).cloned() else {
            return;
        };
        if c.frame < self.doc.frames.len() && c.frame != self.frame {
            self.set_frame(c.frame);
        }
        if let Some([cx, cy, zoom]) = c.view {
            self.view.zoom = zoom.clamp(0.05, 256.0);
            let cell = self.view.cell();
            self.view.pan = egui::vec2(
                (self.doc.width as f32 / 2.0 - cx) * cell.x,
                (self.doc.height as f32 / 2.0 - cy) * cell.y,
            );
            self.view.fit_pending = false;
        }
        self.collab.followed = Some((self.view.zoom, self.view.pan));
    }

    /// Say something to everyone.
    pub fn send_chat(&mut self, text: &str) {
        let text: String = text
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(500)
            .collect();
        if text.is_empty() {
            return;
        }
        let name = self.collab_name();
        let v = json!({"who": self.collab.me, "name": name, "text": text});
        self.collab_send(&Msg::json(collab::CHAT, &v), None);
        self.push_chat(self.collab.me, name, text);
    }

    fn push_chat(&mut self, who: usize, name: String, text: String) {
        self.collab.chat.push((who, name, text));
        let n = self.collab.chat.len();
        if n > 200 {
            self.collab.chat.drain(..n - 200);
        }
    }

    fn people_msg(&self) -> Msg {
        let people: Vec<_> = self
            .collab
            .people
            .iter()
            .map(|(who, name)| json!({"who": who, "name": name}))
            .collect();
        Msg::json(collab::PEOPLE, &json!(people))
    }

    fn collab_event(&mut self, e: Event) {
        let host = self.collab.host;
        match e {
            Event::Joined { peer, name, .. } if host => {
                self.collab_flush();
                if let (Some(net), Some(snap)) = (&self.collab.net, snapshot(&self.doc)) {
                    net.send(peer, &snap);
                }
                self.collab.people.push((peer, name.clone()));
                self.collab_send(&self.people_msg(), None);
                self.notify(trf("{name} joined", &[("name", &name)]));
            }
            Event::Joined { name, you, .. } => {
                self.collab.me = you;
                self.collab.people = vec![(0, name)];
                self.collab.status = None;
            }
            Event::Left { peer } if host => {
                if let Some(i) = self.collab.people.iter().position(|(p, _)| *p == peer) {
                    let (_, name) = self.collab.people.remove(i);
                    self.notify(trf("{name} left", &[("name", &name)]));
                }
                self.collab.cursors.retain(|c| c.who != peer);
                self.collab.drafts.retain(|(w, _)| *w != peer);
                if self.collab.follow == Some(peer) {
                    self.collab.follow = None;
                }
                self.collab_send(&self.people_msg(), None);
            }
            Event::Left { .. } => {
                let why = if self.collab.joined {
                    tr("The host ended the session")
                } else {
                    tr("The host hung up")
                };
                self.stop_session(Some(why.into()));
            }
            Event::Failed(why) => {
                if host {
                    self.notify(why);
                } else {
                    self.stop_session(Some(trf("Couldn't join: {error}", &[("error", &why)])));
                }
            }
            Event::Message { peer, msg } => self.collab_message(peer, msg),
        }
    }

    fn collab_message(&mut self, peer: usize, msg: Msg) {
        let host = self.collab.host;
        match msg.kind {
            collab::SNAPSHOT => {
                let Ok(doc) = crate::io::from_pxf(&msg.body) else {
                    return;
                };
                self.apply_snapshot(doc);
                if host {
                    // everyone, the sender too, so all end on the same order
                    self.collab_send(&msg, None);
                }
            }
            collab::PIXELS => {
                let Some(runs) = Runs::decode(&msg.body) else {
                    return;
                };
                if runs.apply(&mut self.doc) {
                    if let Some(b) = &mut self.collab.base {
                        runs.apply(b);
                    }
                    self.dirty = true;
                    self.preview_stale = true;
                    self.image_filled.clear();
                    self.mark_modified();
                    if host {
                        self.collab_send(&msg, None);
                    }
                } else if host {
                    // made for another shape: put them right
                    if let (Some(net), Some(snap)) = (&self.collab.net, snapshot(&self.doc)) {
                        net.send(peer, &snap);
                    }
                }
            }
            collab::CURSOR => {
                let mut v = msg.parse_json().unwrap_or_default();
                if !v.is_object() {
                    return;
                }
                let who = if host {
                    peer
                } else {
                    v["who"].as_u64().unwrap_or(0) as usize
                };
                let c = Cursor::from_json(who, &v);
                match self.collab.cursors.iter_mut().find(|c| c.who == who) {
                    Some(old) => *old = c.clone(),
                    None => self.collab.cursors.push(c.clone()),
                }
                if host {
                    v["who"] = json!(who);
                    v["name"] = json!(c.name);
                    self.collab_send(&Msg::json(collab::CURSOR, &v), Some(peer));
                }
            }
            collab::CHAT => {
                let v = msg.parse_json().unwrap_or_default();
                let who = if host {
                    peer
                } else {
                    v["who"].as_u64().unwrap_or(0) as usize
                };
                let name: String = v["name"].as_str().unwrap_or("").chars().take(32).collect();
                let text: String = v["text"]
                    .as_str()
                    .unwrap_or("")
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(500)
                    .collect();
                if text.is_empty() {
                    return;
                }
                if host {
                    let relay = json!({"who": who, "name": name, "text": text});
                    self.collab_send(&Msg::json(collab::CHAT, &relay), Some(peer));
                }
                self.notify(format!("{name}: {text}"));
                self.push_chat(who, name, text);
            }
            collab::DRAFT => {
                let Some((who, runs)) = collab::read_draft(&msg.body) else {
                    return;
                };
                let who = if host { peer } else { who };
                self.collab.drafts.retain(|(w, _)| *w != who);
                if !runs.is_empty() {
                    self.collab.drafts.push((who, runs.clone()));
                }
                if host {
                    self.collab_send(&collab::draft_msg(who, &runs), Some(peer));
                }
            }
            collab::PEOPLE if !host => {
                if let Some(names) = msg.parse_json().and_then(|v| v.as_array().cloned()) {
                    self.collab.people = names
                        .iter()
                        .map(|p| {
                            let name = p["name"].as_str().unwrap_or("").chars().take(32);
                            (p["who"].as_u64().unwrap_or(0) as usize, name.collect())
                        })
                        .collect();
                }
            }
            _ => {}
        }
    }

    /// Take the whole document someone sent. A guest's first one opens
    /// in a new tab.
    fn apply_snapshot(&mut self, doc: Document) {
        if !self.collab.joined {
            let host = self
                .collab
                .people
                .first()
                .map_or("host".to_string(), |(_, n)| n.clone());
            let name = trf("Shared by {name}", &[("name", &host)]);
            self.open_tab(doc.clone(), None, name);
            self.collab.tab = self.tab_id;
            self.collab.joined = true;
            self.collab.base = Some(doc);
            self.collab.sent = self.revision;
            self.notify(trf("Joined {name}'s session", &[("name", &host)]));
            return;
        }
        if !collab::same_frame(&self.doc, &doc) {
            // undo steps from before can't fit a different shape
            self.history.clear();
        }
        self.doc = doc.clone();
        self.collab.base = Some(doc);
        self.after_structural_change();
        self.mark_modified();
    }

    /// The status bar's word on the session.
    pub fn collab_status(&self) -> Option<String> {
        self.collab.net.as_ref()?;
        Some(if !self.collab.joined {
            tr("Joining…").into()
        } else {
            let n = self.collab.people.len();
            crate::i18n::plural(
                n.saturating_sub(1),
                "Shared with 1 other",
                "Shared with {n} others",
                &[],
            )
        })
    }

    /// The Collaborate window.
    pub fn collab_window(&mut self, ctx: &egui::Context) {
        if !self.collab.open {
            return;
        }
        let mut open = true;
        egui::Window::new(tr("Collaborate"))
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .default_width(340.0)
            .default_pos({
                let r = ctx.content_rect();
                Pos2::new(r.right() - 350.0, r.bottom() - 300.0)
            })
            .show(ctx, |ui| self.collab_ui(ui));
        self.collab.open &= open;
    }

    fn collab_ui(&mut self, ui: &mut Ui) {
        if crate::platform::WEB {
            ui.label(tr("Collaboration needs the desktop app: the browser can't open network connections of its own."));
            return;
        }
        if self.collab.net.is_some() && (self.collab.joined || self.collab.host) {
            if self.collab.host {
                ui.label(tr("Others join with this address and code:"));
                let addr = self
                    .collab
                    .lan
                    .clone()
                    .unwrap_or_else(|| tr("this computer's address").into());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{addr}:{}", self.collab.port))
                            .monospace()
                            .size(16.0),
                    );
                    ui.label(
                        RichText::new(&self.collab.code)
                            .monospace()
                            .strong()
                            .size(16.0),
                    );
                });
                ui.weak(tr(
                    "Only people on your network can reach it, and only with the code.",
                ));
            }
            ui.add_space(6.0);
            ui.label(RichText::new(tr("People")).strong());
            let mut remove = None;
            let mut follow = None;
            let me = self.collab.me;
            for (who, name) in &self.collab.people {
                ui.horizontal(|ui| {
                    let (r, _) =
                        ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, 2.0, colour(*who));
                    let label = match (*who == 0, *who == me) {
                        (true, true) => format!("{name} {}", tr("(you, host)")),
                        (true, false) => format!("{name} {}", tr("(host)")),
                        (false, true) => format!("{name} {}", tr("(you)")),
                        _ => name.clone(),
                    };
                    ui.label(label);
                    if *who != me {
                        let on = self.collab.follow == Some(*who);
                        if ui
                            .selectable_label(on, tr("Follow"))
                            .on_hover_text(tr(
                                "See what they see: their frame, and where they're looking",
                            ))
                            .clicked()
                        {
                            follow = Some((!on).then_some(*who));
                        }
                    }
                    if self.collab.host && *who != 0 && ui.small_button(tr("Remove")).clicked() {
                        remove = Some(*who);
                    }
                });
            }
            if let Some(f) = follow {
                self.collab.follow = f;
                self.collab.followed = None;
            }
            if let (Some(who), Some(net)) = (remove, &self.collab.net) {
                net.kick(who);
            }
            ui.add_space(6.0);
            ui.label(RichText::new(tr("Chat")).strong());
            egui::ScrollArea::vertical()
                .max_height(120.0)
                .stick_to_bottom(true)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    if self.collab.chat.is_empty() {
                        ui.weak(tr("No messages yet"));
                    }
                    for (who, name, text) in &self.collab.chat {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            ui.label(
                                RichText::new(format!("{name}:"))
                                    .color(colour(*who))
                                    .strong(),
                            );
                            ui.label(text);
                        });
                    }
                });
            let input = ui.add(
                egui::TextEdit::singleline(&mut self.collab.chat_input)
                    .hint_text(tr("Say something… (Enter sends)"))
                    .desired_width(f32::INFINITY),
            );
            if input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                let text = std::mem::take(&mut self.collab.chat_input);
                self.send_chat(&text);
                input.request_focus();
            }
            ui.add_space(8.0);
            let label = if self.collab.host {
                tr("Stop sharing")
            } else {
                tr("Leave")
            };
            if ui.button(label).clicked() {
                self.stop_session(None);
            }
            return;
        }
        let mut name = self.settings.collab_name.clone();
        ui.horizontal(|ui| {
            ui.label(tr("Your name"));
            let hint = self.collab_name();
            if ui
                .add(
                    egui::TextEdit::singleline(&mut name)
                        .hint_text(hint)
                        .desired_width(160.0),
                )
                .changed()
            {
                self.settings.collab_name = name.chars().take(32).collect();
                self.save_settings();
            }
        });
        ui.add_space(6.0);
        ui.label(RichText::new(tr("Host this document")).strong());
        ui.horizontal(|ui| {
            ui.label(tr("Port"));
            ui.add(egui::DragValue::new(&mut self.collab.port).range(1024..=65535));
            if ui.button(tr("Start sharing")).clicked() {
                self.host_session();
            }
        });
        ui.add_space(6.0);
        ui.label(RichText::new(tr("Join someone's session")).strong());
        egui::Grid::new("collab-join")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label(tr("Address"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.collab.address)
                        .hint_text("192.168.1.20:47120")
                        .desired_width(180.0),
                );
                ui.end_row();
                ui.label(tr("Code"));
                ui.add(
                    egui::TextEdit::singleline(&mut self.collab.code)
                        .hint_text("ABC234")
                        .desired_width(90.0),
                );
                ui.end_row();
            });
        let joining = self.collab.net.is_some();
        let ready = !self.collab.address.trim().is_empty() && !self.collab.code.trim().is_empty();
        if ui
            .add_enabled(ready && !joining, egui::Button::new(tr("Join")))
            .clicked()
        {
            self.join_session();
        }
        if let Some(s) = &self.collab.status {
            ui.add_space(4.0);
            ui.label(RichText::new(s).color(Color32::from_rgb(240, 200, 120)));
        }
    }
}

/// The colours of the others on layer `layer`, for the layers panel.
pub fn on_layer(app: &App, layer: usize) -> Vec<(Color32, String)> {
    if !app.collab.joined {
        return Vec::new();
    }
    app.collab
        .cursors
        .iter()
        .filter(|c| c.layer == layer)
        .map(|c| (colour(c.who), c.name.clone()))
        .collect()
}

/// Strokes others are partway through, drawn over the canvas: the ones
/// on visible layers of the frame on show.
fn draw_drafts(app: &App, painter: &Painter, canvas: Rect, cell: egui::Vec2) {
    let doc = &app.doc;
    let Some(frame) = doc.frames.get(app.frame) else {
        return;
    };
    let w = doc.width as usize;
    for (_, runs) in &app.collab.drafts {
        if (runs.width, runs.height, runs.images as usize)
            != (doc.width, doc.height, doc.images.len())
        {
            continue;
        }
        let shown = |image: u32| {
            frame
                .cels
                .iter()
                .zip(&doc.layers)
                .any(|(c, l)| c.image == image as usize && l.visible)
        };
        let mut budget = 40_000usize; // pixels: plenty for a stroke
        for (image, start, px) in &runs.runs {
            if !shown(*image) {
                continue;
            }
            // one rectangle per stretch of a colour along a row
            let mut k = 0;
            while k < px.len() && budget > 0 {
                let i = *start as usize + k;
                let (x, y) = (i % w, i / w);
                let c = px[k];
                let mut n = 1;
                while k + n < px.len() && px[k + n] == c && (x + n) < w {
                    n += 1;
                }
                if c[3] > 0 {
                    let min = canvas.min + egui::vec2(x as f32 * cell.x, y as f32 * cell.y);
                    let r = Rect::from_min_size(min, egui::vec2(n as f32 * cell.x, cell.y));
                    painter.rect_filled(
                        r,
                        0.0,
                        Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]),
                    );
                }
                budget = budget.saturating_sub(n);
                k += n;
            }
        }
    }
}

/// Everyone else's pointers on the canvas, each a coloured square with
/// a name.
pub fn draw_cursors(app: &App, painter: &Painter, canvas: Rect) {
    if !app.collab.joined {
        return;
    }
    let cell = app.view.cell();
    draw_drafts(app, painter, canvas, cell);
    // their selections, on the frame on show
    for c in app.collab.cursors.iter().filter(|c| c.frame == app.frame) {
        if let Some([x, y, w, h]) = c.sel {
            let min = canvas.min + egui::vec2(x as f32 * cell.x, y as f32 * cell.y);
            let r = Rect::from_min_size(min, egui::vec2(w as f32 * cell.x, h as f32 * cell.y));
            let stroke = Stroke::new(1.5, colour(c.who));
            let pts = [
                r.left_top(),
                r.right_top(),
                r.right_bottom(),
                r.left_bottom(),
                r.left_top(),
            ];
            painter.extend(egui::Shape::dashed_line(&pts, stroke, 5.0, 3.0));
        }
    }
    for c in &app.collab.cursors {
        let Some((x, y)) = c.at else {
            continue;
        };
        let min = canvas.min + egui::vec2(x as f32 * cell.x, y as f32 * cell.y);
        let r = Rect::from_min_size(min, cell).expand(1.0);
        let col = colour(c.who);
        painter.rect_stroke(r, 0.0, Stroke::new(2.0, col), egui::StrokeKind::Outside);
        let font = egui::FontId::proportional(12.0);
        let galley = painter.layout_no_wrap(c.name.clone(), font, Color32::BLACK);
        let at = Pos2::new(r.right() + 3.0, r.bottom() + 2.0);
        painter.rect_filled(Rect::from_min_size(at, galley.size()).expand(3.0), 3.0, col);
        painter.galley(at, galley, Color32::BLACK);
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::tools::Tool;

    const RED: crate::document::Rgba = [255, 0, 0, 255];
    const BLUE: crate::document::Rgba = [0, 0, 255, 255];

    /// Tick everyone until `done` (or give up after a few seconds).
    fn settle(apps: &mut [&mut App], done: impl Fn(&[&mut App]) -> bool) {
        for i in 0..400 {
            for a in apps.iter_mut() {
                a.tick_collab(i as f64);
            }
            if done(apps) {
                // a few more rounds so echoes land too
                for _ in 0..10 {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                    for a in apps.iter_mut() {
                        a.tick_collab(i as f64);
                    }
                }
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let state: Vec<_> = apps
            .iter()
            .map(|a| {
                (
                    a.collab.joined,
                    a.collab.net.is_some(),
                    a.collab.people.clone(),
                    a.collab.status.clone(),
                    a.doc.width,
                    a.revision,
                    a.collab.sent,
                    a.collab.waiting.len(),
                    a.gesture.is_some(),
                    a.doc.buffer(0, 0)[9],
                    a.doc.buffer(0, 0)[54],
                )
            })
            .collect();
        panic!("never settled: {state:?}");
    }

    fn host() -> App {
        let mut h = App::with_document(Document::new(8, 8));
        h.settings.collab_name = "Host".into();
        h.collab.port = 0;
        h.host_session();
        assert!(h.collab.net.is_some(), "{:?}", h.collab.status);
        h
    }

    fn join(h: &App, name: &str, code: &str) -> App {
        let mut g = App::with_document(Document::new(2, 2));
        g.settings.collab_name = name.into();
        g.collab.address = format!("127.0.0.1:{}", h.collab.port);
        g.collab.code = code.into();
        g.join_session();
        g
    }

    fn paint(a: &mut App, colour: crate::document::Rgba, p: Point) {
        a.set_tool(Tool::Pencil);
        a.primary = colour;
        a.press(p, false, egui::Modifiers::NONE);
        a.release();
    }

    #[test]
    fn two_people_draw_on_one_document() {
        let mut h = host();
        let code = h.collab.code.clone();
        let mut g = join(&h, "Guest", &code);
        settle(&mut [&mut h, &mut g], |a| {
            a[1].collab.joined && a[0].collab.people.len() == 2
        });
        // the guest got the host's document, in a new tab
        assert_eq!((g.doc.width, g.doc.height), (8, 8));
        assert_eq!(g.collab.people.len(), 2);
        assert_eq!(h.collab.people[1].1, "Guest");

        // each draws; both see both
        let r0 = h.revision;
        paint(&mut h, RED, (1, 1));
        paint(&mut g, BLUE, (6, 6));
        assert_eq!(h.doc.buffer(0, 0)[9], RED);
        assert_ne!(h.revision, r0);
        settle(&mut [&mut h, &mut g], |a| {
            a.iter()
                .all(|a| a.doc.buffer(0, 0)[9] == RED && a.doc.buffer(0, 0)[54] == BLUE)
        });

        // a layer added by the guest reaches the host
        g.add_layer();
        settle(&mut [&mut h, &mut g], |a| a[0].doc.layers.len() == 2);
        assert_eq!(h.doc, g.doc);

        // the same pixel at once: both end up agreeing
        paint(&mut h, RED, (3, 3));
        paint(&mut g, BLUE, (3, 3));
        settle(&mut [&mut h, &mut g], |a| {
            a[0].doc.buffer(0, a[0].layer)[27] != [0; 4] && a[0].doc == a[1].doc
        });
        assert_eq!(h.doc, g.doc);

        // pointers: the host sees where the guest is
        g.hover_px = Some((2, 5));
        settle(&mut [&mut h, &mut g], |a| {
            a[0].collab
                .cursors
                .iter()
                .any(|c| c.at == Some((2, 5)) && c.name == "Guest")
        });

        // the host stops: the guest is told
        h.stop_session(None);
        settle(&mut [&mut g], |a| a[0].collab.net.is_none());
        assert!(g.collab_status().is_none());
    }

    #[test]
    fn strokes_show_while_theyre_drawn() {
        let mut h = host();
        let code = h.collab.code.clone();
        let mut g = join(&h, "Guest", &code);
        settle(&mut [&mut h, &mut g], |a| {
            a[1].collab.joined && a[0].collab.people.len() == 2
        });
        // the guest is partway through a line
        g.set_tool(Tool::Pencil);
        g.primary = BLUE;
        // how much of the guest's blue line the host is shown
        let shown = |a: &App| -> usize {
            a.collab
                .drafts
                .iter()
                .flat_map(|(_, r)| &r.runs)
                .map(|(_, _, px)| px.iter().filter(|p| **p == BLUE).count())
                .sum()
        };
        g.press((0, 2), false, egui::Modifiers::NONE);
        g.drag((2, 2), egui::Modifiers::NONE);
        settle(&mut [&mut h, &mut g], |a| shown(a[0]) == 3);
        // and it grows as the stroke goes on
        g.drag((5, 2), egui::Modifiers::NONE);
        settle(&mut [&mut h, &mut g], |a| shown(a[0]) == 6);
        // the host sees it, but it isn't in the host's document yet
        assert!(h.doc.buffer(0, 0)[16..22].iter().all(|p| *p == [0; 4]));
        // let go: the preview goes and the real pixels arrive
        g.release();
        settle(&mut [&mut h, &mut g], |a| {
            a[0].collab.drafts.is_empty()
                && a[0].doc.buffer(0, 0)[16..22].iter().all(|p| *p == BLUE)
        });
        assert_eq!(h.doc, g.doc);
    }

    #[test]
    fn presence_follow_and_chat() {
        let mut h = host();
        h.add_frame();
        h.add_layer();
        let code = h.collab.code.clone();
        let mut g = join(&h, "Guest", &code);
        let mut g2 = join(&h, "Other", &code);
        settle(&mut [&mut h, &mut g, &mut g2], |a| {
            a[1].collab.joined && a[2].collab.joined && a[0].collab.people.len() == 3
        });
        // each guest knows who it is
        assert_ne!(g.collab.me, 0);
        assert_ne!(g.collab.me, g2.collab.me);

        // the host moves to frame 2, layer 1, selects, and zooms in on a corner
        h.set_frame(1);
        h.layer = 0;
        h.selection = Some(crate::selection::Sel::rect(1, 2, 3, 4));
        h.view.zoom = 20.0;
        h.view.pan = egui::vec2(40.0, 60.0);
        settle(&mut [&mut h, &mut g, &mut g2], |a| {
            a[1].collab
                .cursors
                .iter()
                .any(|c| c.who == 0 && c.frame == 1)
        });
        let seen = g
            .collab
            .cursors
            .iter()
            .find(|c| c.who == 0)
            .unwrap()
            .clone();
        assert_eq!((seen.layer, seen.sel), (0, Some([1, 2, 3, 4])));
        let [cx, cy, zoom] = seen.view.unwrap();
        assert_eq!(zoom, 20.0);
        assert_eq!((cx, cy), (4.0 - 2.0, 4.0 - 3.0));
        // other guests see each other too, through the host
        assert!(g2.collab.cursors.iter().any(|c| c.who == 0));

        // follow: the guest's view lands where the host is looking
        g.collab.follow = Some(0);
        settle(&mut [&mut h, &mut g, &mut g2], |a| a[1].frame == 1);
        assert_eq!(g.view.zoom, 20.0);
        assert_eq!(g.view.pan, egui::vec2(40.0, 60.0));
        // and stops once the guest moves the view themselves
        g.view.zoom = 3.0;
        settle(&mut [&mut h, &mut g, &mut g2], |a| {
            a[1].collab.follow.is_none()
        });

        // chat reaches everyone, with names
        g.send_chat("  hello\nthere  ");
        settle(&mut [&mut h, &mut g, &mut g2], |a| {
            a[0].collab.chat.len() == 1 && a[2].collab.chat.len() == 1
        });
        assert_eq!(
            h.collab.chat[0],
            (g.collab.me, "Guest".to_string(), "hellothere".to_string())
        );
        assert_eq!(g2.collab.chat[0].1, "Guest");
        assert_eq!(g.collab.chat.len(), 1, "its own message, once");
    }

    #[test]
    fn a_wrong_code_is_turned_away() {
        let mut h = host();
        let mut g = join(&h, "Guess", "WRONG1");
        settle(&mut [&mut h, &mut g], |a| a[1].collab.net.is_none());
        assert!(g.collab.status.as_deref().unwrap().contains("session code"));
        assert_eq!(h.collab.people.len(), 1);
        // and the guest's own work is untouched
        assert_eq!((g.doc.width, g.doc.height), (2, 2));
    }

    #[test]
    fn changes_wait_for_a_stroke_to_finish() {
        let mut h = host();
        let code = h.collab.code.clone();
        let mut g = join(&h, "Guest", &code);
        settle(&mut [&mut h, &mut g], |a| {
            a[1].collab.joined && a[0].collab.people.len() == 2
        });
        // the host is mid-stroke when the guest paints
        h.set_tool(Tool::Pencil);
        h.primary = RED;
        h.press((0, 0), false, egui::Modifiers::NONE);
        paint(&mut g, BLUE, (7, 7));
        for i in 0..30 {
            h.tick_collab(i as f64);
            g.tick_collab(i as f64);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(h.doc.buffer(0, 0)[63], [0; 4], "waits for the stroke");
        h.release();
        settle(&mut [&mut h, &mut g], |a| {
            a.iter()
                .all(|a| a.doc.buffer(0, 0)[63] == BLUE && a.doc.buffer(0, 0)[0] == RED)
        });
    }
}
