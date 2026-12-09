//! Script parameters: a script lists what it needs in comment lines at
//! the top, and running it asks for them in a dialog.
//!
//! ```text
//! // param: dx int -8..8 = 1 ; Across
//! // param: colour colour = #00000060 ; Shadow colour
//! // param: mode choice light|dark = dark
//! ```
//!
//! `name kind [range or choices] = default ; label`. The script reads them
//! as `params.dx` and so on.

use crate::i18n::tr;
use eframe::egui::{self, RichText};
use rhai::{Dynamic, INT};

use crate::app::App;
use crate::dialogs::Choice;
use crate::document::Rgba;
use crate::script::ScriptInfo;

#[derive(Clone, Debug, PartialEq)]
pub enum ParamKind {
    Int { min: INT, max: INT },
    Number { min: f64, max: f64 },
    Bool,
    Colour,
    Choice(Vec<String>),
    Text,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Int(INT),
    Number(f64),
    Bool(bool),
    Colour(Rgba),
    Text(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub name: String,
    pub kind: ParamKind,
    pub default: Value,
    /// Shown in the dialog; the name if empty.
    pub label: String,
}

impl Value {
    /// The value as a script sees it (colours as `0xRRGGBBAA` numbers).
    pub fn to_dynamic(&self) -> Dynamic {
        match self {
            Value::Int(n) => Dynamic::from_int(*n),
            Value::Number(n) => Dynamic::from_float(*n),
            Value::Bool(b) => Dynamic::from_bool(*b),
            Value::Colour(c) => Dynamic::from_int(crate::script::to_int(*c)),
            Value::Text(s) => Dynamic::from(s.clone()),
        }
    }

    /// Read a value of `kind` from text: a default in a script, or
    /// `--param name=value` on the command line.
    pub fn parse(kind: &ParamKind, s: &str) -> Result<Value, String> {
        let s = s.trim();
        Ok(match kind {
            ParamKind::Int { min, max } => Value::Int(
                s.parse::<INT>()
                    .map_err(|_| format!("“{s}” isn't a whole number"))?
                    .clamp(*min, *max),
            ),
            ParamKind::Number { min, max } => Value::Number(
                s.parse::<f64>()
                    .map_err(|_| format!("“{s}” isn't a number"))?
                    .clamp(*min, *max),
            ),
            ParamKind::Bool => Value::Bool(match s.to_lowercase().as_str() {
                "true" | "yes" | "on" | "1" => true,
                "false" | "no" | "off" | "0" => false,
                _ => return Err(format!("“{s}” isn't true or false")),
            }),
            ParamKind::Colour => Value::Colour(colour(s).ok_or(format!(
                "“{s}” isn't a colour (#rrggbb, #rrggbbaa or 0xRRGGBBAA)"
            ))?),
            ParamKind::Choice(options) => {
                let s = unquote(s);
                if !options.iter().any(|o| o == s) {
                    return Err(format!("“{s}” isn't one of {}", options.join(", ")));
                }
                Value::Text(s.to_string())
            }
            ParamKind::Text => Value::Text(unquote(s).to_string()),
        })
    }

    /// The value used when a script gives no default.
    fn fallback(kind: &ParamKind) -> Value {
        match kind {
            ParamKind::Int { min, max } => Value::Int(0.clamp(*min, *max)),
            ParamKind::Number { min, max } => Value::Number(0.0f64.clamp(*min, *max)),
            ParamKind::Bool => Value::Bool(false),
            ParamKind::Colour => Value::Colour([0, 0, 0, 255]),
            ParamKind::Choice(o) => Value::Text(o[0].clone()),
            ParamKind::Text => Value::Text(String::new()),
        }
    }
}

fn unquote(s: &str) -> &str {
    s.strip_prefix('"')
        .and_then(|t| t.strip_suffix('"'))
        .unwrap_or(s)
}

fn colour(s: &str) -> Option<Rgba> {
    if let Some(hex) = s.strip_prefix("0x") {
        let v = u32::from_str_radix(hex, 16).ok()?;
        return Some(crate::script::from_int(v as INT));
    }
    let hex = s.strip_prefix('#')?;
    let v = u32::from_str_radix(hex, 16).ok()?;
    match hex.len() {
        6 => Some([(v >> 16) as u8, (v >> 8) as u8, v as u8, 255]),
        8 => Some(crate::script::from_int(v as INT)),
        _ => None,
    }
}

fn range<T: std::str::FromStr>(spec: Option<&str>, lo: T, hi: T) -> Result<(T, T), String> {
    let Some(spec) = spec else {
        return Ok((lo, hi));
    };
    let (a, b) = spec
        .split_once("..")
        .ok_or(format!("“{spec}” isn't a range like 1..8"))?;
    let bad = || format!("“{spec}” isn't a range like 1..8");
    Ok((a.parse().map_err(|_| bad())?, b.parse().map_err(|_| bad())?))
}

/// Read one `param:` line (after the `param:`).
pub fn parse_param(line: &str) -> Result<Param, String> {
    let (decl, label) = line.split_once(';').unwrap_or((line, ""));
    let (head, default) = match decl.split_once('=') {
        Some((h, d)) => (h, Some(d.trim())),
        None => (decl, None),
    };
    let mut words = head.split_whitespace();
    let name = words.next().ok_or("a param needs a name")?;
    if !name.chars().all(|c| c.is_alphanumeric() || c == '_') || name.starts_with(char::is_numeric)
    {
        return Err(format!(
            "“{name}” can't be a param name (letters, digits and _)"
        ));
    }
    let kind_word = words.next().unwrap_or("text");
    let spec = words.next();
    let kind = match kind_word {
        "int" => {
            let (min, max) = range(spec, INT::MIN, INT::MAX)?;
            ParamKind::Int {
                min: min.min(max),
                max: max.max(min),
            }
        }
        "number" => {
            let (min, max) = range(spec, f64::MIN, f64::MAX)?;
            ParamKind::Number {
                min: min.min(max),
                max: max.max(min),
            }
        }
        "bool" => ParamKind::Bool,
        "colour" | "color" => ParamKind::Colour,
        "choice" => {
            let options: Vec<String> = spec
                .ok_or("a choice needs its options, like light|dark")?
                .split('|')
                .map(str::to_string)
                .collect();
            ParamKind::Choice(options)
        }
        "text" => ParamKind::Text,
        k => {
            return Err(format!(
                "“{k}” isn't a param kind (int, number, bool, colour, choice, text)"
            ))
        }
    };
    let default = match default {
        Some(d) if !d.is_empty() || kind == ParamKind::Text => Value::parse(&kind, d)?,
        _ => Value::fallback(&kind),
    };
    Ok(Param {
        name: name.to_string(),
        kind,
        default,
        label: label.trim().to_string(),
    })
}

/// The values a script runs with: what you chose last time (if the
/// params haven't changed since), or the defaults.
pub fn values_for(app: &App, info: &ScriptInfo) -> Vec<Value> {
    let defaults: Vec<Value> = info.params.iter().map(|p| p.default.clone()).collect();
    match app.script_params.get(&info.name) {
        Some(v)
            if v.len() == defaults.len()
                && v.iter()
                    .zip(&defaults)
                    .all(|(a, b)| std::mem::discriminant(a) == std::mem::discriminant(b)) =>
        {
            v.clone()
        }
        _ => defaults,
    }
}

fn value_ui(ui: &mut egui::Ui, p: &Param, v: &mut Value) {
    match (&p.kind, v) {
        (ParamKind::Int { min, max }, Value::Int(n)) => {
            if max.saturating_sub(*min) <= 1000 {
                ui.add(egui::Slider::new(n, *min..=*max));
            } else {
                ui.add(egui::DragValue::new(n).range(*min..=*max));
            }
        }
        (ParamKind::Number { min, max }, Value::Number(n)) => {
            if min.is_finite() && max.is_finite() && max - min <= 1e6 {
                ui.add(egui::Slider::new(n, *min..=*max));
            } else {
                ui.add(egui::DragValue::new(n).speed(0.1));
            }
        }
        (ParamKind::Bool, Value::Bool(b)) => {
            ui.checkbox(b, "");
        }
        (ParamKind::Colour, Value::Colour(c)) => {
            // only when changed: showing a see-through colour rounds it
            let mut shown = *c;
            if ui
                .color_edit_button_srgba_unmultiplied(&mut shown)
                .changed()
            {
                *c = shown;
            }
        }
        (ParamKind::Choice(options), Value::Text(s)) => {
            egui::ComboBox::from_id_salt(("param", &p.name))
                .selected_text(s.as_str())
                .show_ui(ui, |ui| {
                    for o in options {
                        ui.selectable_value(s, o.clone(), o);
                    }
                });
        }
        (ParamKind::Text, Value::Text(s)) => {
            ui.text_edit_singleline(s);
        }
        _ => {
            ui.weak("?");
        }
    }
}

/// A row for each param: its label and a control for its value.
pub(crate) fn param_grid(ui: &mut egui::Ui, params: &[Param], values: &mut [Value]) {
    egui::Grid::new("script-params")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            for (p, v) in params.iter().zip(values.iter_mut()) {
                let label = if p.label.is_empty() {
                    &p.name
                } else {
                    &p.label
                };
                ui.label(label).on_hover_text(format!("params.{}", p.name));
                value_ui(ui, p, v);
                ui.end_row();
            }
        });
}

pub(crate) fn params_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    info: &ScriptInfo,
    values: &mut Vec<Value>,
    enter: bool,
    esc: bool,
) -> Choice {
    ui.heading(&info.name);
    if !info.about.is_empty() {
        ui.weak(&info.about);
    }
    ui.add_space(6.0);
    param_grid(ui, &info.params, values);
    for problem in &info.problems {
        ui.colored_label(ui.visuals().warn_fg_color, problem);
    }
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui.button(RichText::new(tr("Run")).strong()).clicked() || enter {
            app.script_params.insert(info.name.clone(), values.clone());
            app.run_script_with(info, values.clone());
            choice = Choice::Close;
        }
        if ui.button(tr("Defaults")).clicked() {
            *values = info.params.iter().map(|p| p.default.clone()).collect();
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            choice = Choice::Close;
        }
    });
    choice
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn params_read_from_one_line() {
        let p = parse_param(" dx int -8..8 = 3 ; Across").unwrap();
        assert_eq!(p.name, "dx");
        assert_eq!(p.kind, ParamKind::Int { min: -8, max: 8 });
        assert_eq!(p.default, Value::Int(3));
        assert_eq!(p.label, "Across");
        let p = parse_param("tint colour = #ff000080").unwrap();
        assert_eq!(p.default, Value::Colour([255, 0, 0, 128]));
        let p = parse_param("tint colour = 0x00ff00ff").unwrap();
        assert_eq!(p.default, Value::Colour([0, 255, 0, 255]));
        let p = parse_param("mode choice light|dark = dark").unwrap();
        assert_eq!(p.default, Value::Text("dark".into()));
        let p = parse_param("mode choice light|dark").unwrap();
        assert_eq!(p.default, Value::Text("light".into()), "the first choice");
        let p = parse_param("big int 1..5 = 99").unwrap();
        assert_eq!(p.default, Value::Int(5), "clamped");
        assert_eq!(
            parse_param("on bool = yes").unwrap().default,
            Value::Bool(true)
        );
        assert_eq!(
            parse_param("title text = \"Hi there\"").unwrap().default,
            Value::Text("Hi there".into())
        );
    }

    #[test]
    fn bad_params_say_why() {
        assert!(parse_param("x float").unwrap_err().contains("kind"));
        assert!(parse_param("x int 1-8").unwrap_err().contains("range"));
        assert!(parse_param("x choice").unwrap_err().contains("options"));
        assert!(parse_param("x choice a|b = c")
            .unwrap_err()
            .contains("one of"));
        assert!(parse_param("2x int").unwrap_err().contains("name"));
    }
}
