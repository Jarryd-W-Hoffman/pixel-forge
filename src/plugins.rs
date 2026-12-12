//! Plugins: scripts in your scripts folder that run by themselves when
//! something happens. A script becomes a plugin with an `on:` line:
//!
//! ```text
//! // on: save, new-frame
//! ```
//!
//! It runs with `event` set to what happened. Events are queued and run
//! between frames, except `save`, which runs just before the file is
//! written so the plugin's changes are saved.

use crate::app::App;
use crate::script::{self, ScriptInfo};

/// Every event, and when it happens.
pub const EVENTS: [(&str, &str); 5] = [
    ("open", "a file is opened"),
    ("save", "just before a file is saved"),
    ("draw", "after each change made with a drawing tool"),
    ("new-frame", "after a frame is added or duplicated"),
    ("new-layer", "after a layer is added or duplicated"),
];

impl App {
    /// The plugins in the scripts folder (read once, then again each time
    /// the Scripts menu opens).
    pub fn plugins(&mut self) -> &[ScriptInfo] {
        if self.plugins.is_none() {
            let found = self
                .scripts_dir()
                .map(|d| script::scan(&d))
                .unwrap_or_default();
            self.plugins = Some(found.into_iter().filter(|s| !s.events.is_empty()).collect());
        }
        self.plugins.as_deref().unwrap_or_default()
    }

    pub fn plugin_on(&self, name: &str) -> bool {
        !self.settings.plugins_off.iter().any(|n| n == name) && !self.plugins_failed.contains(name)
    }

    pub fn set_plugin_on(&mut self, name: &str, on: bool) {
        self.settings.plugins_off.retain(|n| n != name);
        if on {
            self.plugins_failed.remove(name);
        } else {
            self.settings.plugins_off.push(name.to_string());
        }
        self.save_settings();
    }

    /// Note that `event` happened; its plugins run before the next frame.
    pub fn queue_event(&mut self, event: &'static str) {
        if !self.firing && !self.queued_events.contains(&event) {
            self.queued_events.push(event);
        }
    }

    pub fn run_queued_events(&mut self) {
        for e in std::mem::take(&mut self.queued_events) {
            self.fire(e);
        }
    }

    /// Run every plugin that's on for `event`, now. Plugins' own changes
    /// don't fire events.
    pub fn fire(&mut self, event: &str) {
        if self.firing {
            return;
        }
        let due: Vec<ScriptInfo> = self
            .plugins()
            .iter()
            .filter(|p| p.events.iter().any(|e| e == event))
            .cloned()
            .collect();
        let due: Vec<ScriptInfo> = due
            .into_iter()
            .filter(|p| self.plugin_on(&p.name))
            .collect();
        if due.is_empty() {
            return;
        }
        self.firing = true;
        for p in due {
            self.run_plugin(&p, event);
        }
        self.firing = false;
    }

    fn run_plugin(&mut self, info: &ScriptInfo, event: &str) {
        let text = match info.text() {
            Ok(t) => t,
            Err(e) => {
                self.plugins_failed.insert(info.name.clone());
                self.notify(crate::i18n::trf(
                    "Couldn't read plugin {name}: {error}",
                    &[("name", &info.name), ("error", &e)],
                ));
                return;
            }
        };
        let vars = script::Vars {
            params: crate::script_params::values_for(self, info)
                .into_iter()
                .zip(&info.params)
                .map(|(v, p)| (p.name.clone(), v))
                .collect(),
            event: event.to_string(),
            folder: self.script_folder(info),
        };
        let sel = self.selection.clone();
        match script::run_with(&text, &self.doc, (self.frame, self.layer), sel, &vars) {
            Ok(out) => {
                if let Some(mut doc) = out.doc {
                    for l in 0..doc.layers.len() {
                        doc.absorb_tiles(l);
                    }
                    self.structural_named(Some(format!("Plugin: {}", info.name)), |d| *d = doc);
                }
                if let Some(last) = out.log.last() {
                    self.notify(format!("{}: {last}", info.name));
                }
            }
            Err((error, log)) => {
                // one failure switches it off, so it can't fail every stroke
                self.plugins_failed.insert(info.name.clone());
                let mut text = log.join("\n");
                if !text.is_empty() {
                    text.push_str("\n\n");
                }
                text.push_str(&error);
                text.push_str(
                    "\n\nThe plugin is switched off until you turn it on again in Scripts → Plugins.",
                );
                self.dialog = Some(crate::files::Dialog::ScriptOutput {
                    title: format!("{} (plugin, on {event})", info.name),
                    text,
                    failed: true,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::app::App;
    use crate::document::Document;
    use crate::script::{ScriptInfo, ScriptSource};

    fn plugin(text: &'static str) -> ScriptInfo {
        ScriptInfo::parse(text, "p", ScriptSource::Builtin(text))
    }

    #[test]
    fn plugins_run_on_their_events() {
        let mut a = App::with_document(Document::new(2, 2));
        a.plugins = Some(vec![plugin(
            "// name: Mark\n// on: new-frame\nsprite.set(0, 0, 0xff0000ff, sprite.frames - 1, 0);\nprint(event);",
        )]);
        assert_eq!(a.plugins()[0].events, vec!["new-frame"]);
        a.add_layer();
        a.run_queued_events();
        assert_eq!(a.doc.frames.len(), 1);
        a.add_frame();
        a.run_queued_events();
        assert_eq!(
            a.doc.buffer(1, 0)[0],
            [255, 0, 0, 255],
            "the plugin marked the new frame"
        );
        assert!(a
            .toast
            .as_ref()
            .is_some_and(|(s, _)| s.contains("new-frame")));
        // its change is its own undo step
        a.undo();
        assert_eq!(a.doc.frames.len(), 2);
        assert_eq!(a.doc.buffer(1, 0)[0][3], 0);
        a.set_plugin_on("Mark", false);
        a.add_frame();
        a.run_queued_events();
        assert_eq!(a.doc.buffer(a.frame, 0)[0][3], 0, "switched off");
    }

    #[test]
    fn a_failing_plugin_switches_off() {
        let mut a = App::with_document(Document::new(2, 2));
        a.plugins = Some(vec![plugin("// name: Bad\n// on: draw\nthrow \"no\";")]);
        a.fire("draw");
        assert!(a.dialog.is_some());
        assert!(!a.plugin_on("Bad"));
        a.dialog = None;
        a.fire("draw");
        assert!(a.dialog.is_none());
    }
}
