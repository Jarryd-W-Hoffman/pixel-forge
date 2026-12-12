//! Modal dialogs: new canvas, canvas size, unsaved changes, recovery.

use crate::i18n::tr;
use eframe::egui::{self, Color32, Key, RichText, Sense, Vec2};

use crate::app::App;
use crate::colour::{Dither, Scope};
use crate::document::Rgba;
use crate::files::{Dialog, Pending};
use crate::io::MAX_SIZE;
use crate::settings;
use crate::transform::{OutlinePlace, OutlineShape, Resample};

const PRESETS: [u32; 6] = [16, 32, 48, 64, 128, 256];

/// Whether Enter does a dialog's main action. Not while a button or
/// checkbox has the keyboard focus (from Tab): Enter presses that one.
pub(crate) fn enter_submits(ui: &egui::Ui) -> bool {
    match ui.memory(|m| m.focused()) {
        None => true,
        Some(id) => egui::TextEdit::load_state(ui.ctx(), id).is_some(),
    }
}

/// What a dialog decided this frame.
pub(crate) enum Choice {
    /// Still open.
    Keep,
    /// Done (any action has already run).
    Close,
    /// Recovery prompt: restore the autosave.
    Recover,
    /// Recovery prompt: delete the autosave.
    Discard,
}

impl App {
    pub fn show_dialogs(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let id = egui::Id::unique("pf-dialog");
        let mut modal = egui::Modal::new(id);
        if dialog.changes_picture() && !self.hide_panels && !self.focus {
            // over the side panel with a light backdrop, so the canvas (and
            // any preview on it) stays in view
            let (align, x) = if self.settings.prefs.layout.panel_left {
                (egui::Align2::LEFT_TOP, 60.0)
            } else {
                (egui::Align2::RIGHT_TOP, -12.0)
            };
            modal = modal
                .area(egui::Modal::default_area(id).anchor(align, egui::vec2(x, 64.0)))
                .backdrop_color(egui::Color32::from_black_alpha(24));
        }
        let modal = modal.show(ctx, |ui| {
            ui.set_width(360.0);
            let (enter, esc) =
                ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
            let enter = enter && enter_submits(ui);
            match &mut dialog {
                Dialog::Unsaved(action) => unsaved_ui(self, ui, action.clone(), enter, esc),
                Dialog::GridSettings(g) => crate::guides::grid_ui(self, ui, g, enter, esc),
                Dialog::Ramp(o) => crate::ramp::ramp_ui(self, ui, o, enter, esc),
                Dialog::Tween(o) => crate::tween::tween_ui(self, ui, o, enter, esc),
                Dialog::Timing(o) => crate::timing::timing_ui(self, ui, o, enter, esc),
                Dialog::PaletteFromImage(d) => {
                    crate::palette_tools::from_image_ui(self, ui, d, enter, esc)
                }
                Dialog::PaletteCheck(limit) => {
                    crate::palette_tools::check_ui(self, ui, limit, enter, esc)
                }
                Dialog::Normals(o) => crate::normals::normals_ui(self, ui, o, enter, esc),
                Dialog::Adjust {
                    adj,
                    target,
                    original,
                    shown,
                } => crate::adjust::adjust_ui(self, ui, (adj, target, original, shown), enter, esc),
                Dialog::NewDocument { width, height } => {
                    new_ui(self, ui, width, height, enter, esc)
                }
                Dialog::Resize {
                    width,
                    height,
                    anchor,
                } => resize_ui(self, ui, width, height, anchor, enter, esc),
                Dialog::Recover(found) => recover_ui(ui, found.len(), enter, esc),
                Dialog::Preferences {
                    page,
                    recording,
                    filter,
                } => crate::prefs::prefs_ui(self, ui, page, recording, filter, esc),
                Dialog::About => about_ui(ui, enter, esc),
                Dialog::ImportSheet {
                    path,
                    size,
                    grid,
                    use_json,
                    has_json,
                } => import_ui(self, ui, path, *size, grid, use_json, *has_json, enter, esc),
                Dialog::ExportAnimation {
                    kind,
                    sheet,
                    tag,
                    json,
                    variant,
                } => export_ui(self, ui, (kind, sheet, tag, json, variant), enter, esc),
                Dialog::EditTag { index, tag } => tag_ui(self, ui, *index, tag, enter, esc),
                Dialog::ReplaceColour {
                    from,
                    to,
                    tolerance,
                    scope,
                } => replace_ui(self, ui, (from, to, tolerance, scope), enter, esc),
                Dialog::Reduce {
                    colours,
                    dither,
                    original,
                    shown,
                } => crate::variants_ui::reduce_ui(
                    self,
                    ui,
                    (colours, dither, original, shown),
                    enter,
                    esc,
                ),
                Dialog::Variants {
                    variants,
                    selected,
                    original,
                    shown,
                    hue,
                } => crate::variants_ui::variants_ui(
                    self,
                    ui,
                    (variants, selected, original, shown, hue),
                    enter,
                    esc,
                ),
                Dialog::Indexed { dither, changes } => {
                    indexed_ui(self, ui, dither, *changes, enter, esc)
                }
                Dialog::EditColour { index, colour, hex } => {
                    edit_colour_ui(self, ui, *index, colour, hex, enter, esc)
                }
                Dialog::Transform {
                    degrees,
                    percent,
                    how,
                } => transform_ui(self, ui, degrees, percent, how, enter, esc),
                Dialog::ScriptOutput {
                    title,
                    text,
                    failed,
                } => crate::script_ui::output_ui(ui, title, text, *failed, enter, esc),
                Dialog::ScriptParams { info, values } => {
                    crate::script_params::params_ui(self, ui, info, values, enter, esc)
                }
                Dialog::Tilemap {
                    convert,
                    tile_w,
                    tile_h,
                } => crate::tilemap_ui::tilemap_ui(self, ui, *convert, tile_w, tile_h, enter, esc),
                Dialog::Outline {
                    colour,
                    place,
                    shape,
                    frames,
                } => outline_ui(self, ui, (colour, place, shape, frames), enter, esc),
                Dialog::Smear(o) => crate::anim_helpers::smear_ui(self, ui, o, enter, esc),
                Dialog::HueShift(o) => crate::ramp::hue_shift_ui(self, ui, o, enter, esc),
                Dialog::LipSync(o) => crate::anim_helpers::lip_sync_ui(self, ui, o, enter, esc),
                Dialog::Lospec { input, error } => lospec_ui(self, ui, input, error, enter, esc),
                Dialog::Sync { exports } => crate::sync_ui::sync_ui(self, ui, exports, enter, esc),
            }
        });
        match (modal.inner, dialog) {
            (Choice::Recover, Dialog::Recover(found)) => self.recover(found),
            (Choice::Discard, _) => {
                if let Some(st) = &self.storage {
                    settings::clear_all_autosaves(st);
                }
            }
            // an action may have opened a different dialog: don't clobber it
            (Choice::Keep, d) if self.dialog.is_none() => self.dialog = Some(d),
            _ => {}
        }
    }
}

fn unsaved_ui(app: &mut App, ui: &mut egui::Ui, action: Pending, enter: bool, esc: bool) -> Choice {
    let question = match action {
        Pending::CloseTab => tr("You have unsaved changes. Save them before closing it?"),
        Pending::Quit => tr("You have unsaved changes. Save them before quitting?"),
        // these open new tabs and never ask
        Pending::New | Pending::Open(_) | Pending::ImportSheet { .. } => {
            tr("You have unsaved changes. Save them before going on?")
        }
    };
    ui.heading(crate::i18n::trf(
        "Save changes to “{name}”?",
        &[("name", &app.name)],
    ));
    ui.add_space(4.0);
    ui.label(question);
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui.button(RichText::new(tr("Save")).strong()).clicked() || enter {
            // if the save dialog is cancelled, nothing happens and the work stays
            if app.save() {
                app.run(action.clone());
            }
            choice = Choice::Close;
        }
        if ui.button(tr("Don't save")).clicked() {
            app.discard_and_run(action.clone());
            choice = Choice::Close;
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            choice = Choice::Close;
        }
    });
    choice
}

fn size_fields(ui: &mut egui::Ui, width: &mut u32, height: &mut u32) {
    egui::Grid::new("size").num_columns(2).show(ui, |ui| {
        ui.label(tr("Width"));
        ui.add(
            egui::DragValue::new(width)
                .range(1..=MAX_SIZE)
                .suffix(" px"),
        );
        ui.end_row();
        ui.label(tr("Height"));
        ui.add(
            egui::DragValue::new(height)
                .range(1..=MAX_SIZE)
                .suffix(" px"),
        );
        ui.end_row();
    });
}

fn new_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    width: &mut u32,
    height: &mut u32,
    enter: bool,
    esc: bool,
) -> Choice {
    ui.heading(tr("New canvas"));
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        for s in PRESETS {
            let on = *width == s && *height == s;
            if ui.selectable_label(on, format!("{s}×{s}")).clicked() {
                (*width, *height) = (s, s);
            }
        }
    });
    ui.add_space(6.0);
    size_fields(ui, width, height);
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui.button(RichText::new(tr("Create")).strong()).clicked() || enter {
            app.new_document(*width, *height);
            choice = Choice::Close;
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            choice = Choice::Close;
        }
    });
    choice
}

fn resize_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    width: &mut u32,
    height: &mut u32,
    anchor: &mut (u8, u8),
    enter: bool,
    esc: bool,
) -> Choice {
    ui.heading(tr("Canvas size"));
    ui.add_space(4.0);
    ui.label(crate::i18n::trf(
        "Currently {width}×{height}",
        &[("width", &app.doc.width), ("height", &app.doc.height)],
    ));
    ui.add_space(6.0);
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| size_fields(ui, width, height));
        ui.add_space(24.0);
        ui.vertical(|ui| {
            ui.label(tr("Anchor"));
            anchor_picker(ui, anchor);
        });
    });
    if *width < app.doc.width || *height < app.doc.height {
        ui.add_space(4.0);
        ui.label(
            RichText::new(tr("Pixels outside the new size will be cropped."))
                .color(Color32::from_rgb(240, 200, 120)),
        );
    }
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui.button(RichText::new(tr("Resize")).strong()).clicked() || enter {
            app.resize_canvas(*width, *height, *anchor);
            choice = Choice::Close;
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            choice = Choice::Close;
        }
    });
    choice
}

/// A 3×3 grid choosing which edge or corner stays put.
fn anchor_picker(ui: &mut egui::Ui, anchor: &mut (u8, u8)) {
    let cell = 22.0;
    let gap = 2.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(cell * 3.0 + gap * 2.0), Sense::hover());
    for y in 0..3u8 {
        for x in 0..3u8 {
            let min = rect.min + Vec2::new(x as f32, y as f32) * (cell + gap);
            let r = egui::Rect::from_min_size(min, Vec2::splat(cell));
            let resp = ui.interact(r, ui.scope_id().with(("anchor", x, y)), Sense::click());
            let on = *anchor == (x, y);
            let visuals = ui.style().interact_selectable(&resp, on);
            ui.painter().rect_filled(r, 3.0, visuals.weak_bg_fill);
            if on {
                ui.painter().rect_filled(r.shrink(6.0), 2.0, Color32::WHITE);
            }
            if resp.clicked() {
                *anchor = (x, y);
            }
        }
    }
}

type ExportFields<'a> = (
    &'a mut crate::io::ExportKind,
    &'a mut crate::sheet::SheetOptions,
    &'a mut Option<usize>,
    &'a mut bool,
    &'a mut Option<usize>,
);

fn export_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    (kind, sheet, tag, json, variant): ExportFields,
    enter: bool,
    esc: bool,
) -> Choice {
    use crate::io::ExportKind;
    ui.heading(tr("Export animation"));
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        for k in ExportKind::ALL {
            ui.selectable_value(kind, k, k.label());
        }
    });
    ui.add_space(6.0);
    if tag.is_some_and(|t| t >= app.doc.tags.len()) {
        *tag = None;
    }
    ui.horizontal(|ui| {
        ui.label(tr("Frames"));
        let text = tag.map_or(tr("All frames").to_string(), |t| {
            let t = &app.doc.tags[t];
            format!("{} ({}–{})", t.name, t.from + 1, t.to + 1)
        });
        egui::ComboBox::from_id_salt("export-tag")
            .selected_text(text)
            .show_ui(ui, |ui| {
                ui.selectable_value(tag, None, tr("All frames"));
                for (i, t) in app.doc.tags.iter().enumerate() {
                    ui.selectable_value(tag, Some(i), &t.name);
                }
            });
    });
    if variant.is_some_and(|v| v >= app.doc.variants.len()) {
        *variant = None;
    }
    if !app.doc.variants.is_empty() {
        ui.horizontal(|ui| {
            ui.label(tr("Colours"));
            let text = variant.map_or(tr("Original"), |v| app.doc.variants[v].name.as_str());
            egui::ComboBox::from_id_salt("export-variant")
                .selected_text(text)
                .show_ui(ui, |ui| {
                    ui.selectable_value(variant, None, tr("Original"));
                    for (i, v) in app.doc.variants.iter().enumerate() {
                        ui.selectable_value(variant, Some(i), &v.name);
                    }
                });
        });
    }
    ui.horizontal(|ui| {
        ui.label(tr("Scale"));
        for s in [1, 2, 3, 4, 6, 8, 16] {
            ui.selectable_value(&mut sheet.scale, s, format!("{s}×"));
        }
    });
    crate::app::smooth_checkbox(ui, &mut app.export_smooth);
    let (fw, fh) = (app.doc.width * sheet.scale, app.doc.height * sheet.scale);
    ui.add_space(4.0);
    if kind.plays() {
        let steps = crate::anim::sequence(&app.doc, *tag).len();
        let direction = tag.map_or("forward".to_string(), |t| {
            app.doc.tags[t].direction.label().to_lowercase()
        });
        ui.label(crate::i18n::trf(
            "{steps} frames, {fw}×{fh}, looping {direction}",
            &[
                ("steps", &steps),
                ("fw", &fw),
                ("fh", &fh),
                ("direction", &direction),
            ],
        ));
        ui.weak(tr(match kind {
            ExportKind::Gif => {
                "GIF has no partial transparency: pixels under 50% alpha become clear, the rest solid."
            }
            ExportKind::Apng => "Full colour and transparency; plays in every browser.",
            _ => "Lossless, full colour and transparency, and smaller than APNG.",
        }));
    } else {
        let frames = crate::anim::frames_of(&app.doc, *tag);
        let n = frames.len();
        ui.checkbox(&mut sheet.pack, tr("Pack tightly"))
            .on_hover_text(tr(
                "Fit frames together instead of a grid; identical frames are stored once",
            ));
        if !sheet.pack {
            ui.horizontal(|ui| {
                ui.label(tr("Columns"));
                ui.add(egui::DragValue::new(&mut sheet.columns).range(0..=n));
                if sheet.columns == 0 {
                    ui.weak(tr("(all in one row)"));
                }
            });
        }
        ui.checkbox(&mut sheet.trim, tr("Trim")).on_hover_text(tr(
            "Cut each frame down to the pixels it uses; the JSON says where they go",
        ));
        ui.checkbox(&mut sheet.extrude, tr("Extrude edges"))
            .on_hover_text(tr(
            "Repeat each frame's edge pixels outwards, so filtering never bleeds in a neighbour",
        ));
        ui.horizontal(|ui| {
            ui.label(tr("Border"));
            ui.add(
                egui::DragValue::new(&mut sheet.border)
                    .range(0..=64)
                    .suffix(" px"),
            );
            ui.label(tr("Spacing"));
            ui.add(
                egui::DragValue::new(&mut sheet.spacing)
                    .range(0..=64)
                    .suffix(" px"),
            );
        });
        // the size, worked out for real (cheap for sprite-sized canvases)
        if (fw as u64 * fh as u64) * n as u64 <= 16_000_000 {
            let plan = crate::sheet::plan(&app.doc, &frames, sheet);
            ui.label(crate::i18n::trf(
                "{n} frames, each {fw}×{fh}: {width}×{height} image",
                &[
                    ("n", &n),
                    ("fw", &fw),
                    ("fh", &fh),
                    ("width", &plan.width),
                    ("height", &plan.height),
                ],
            ));
        } else {
            ui.label(crate::i18n::trf(
                "{n} frames, each {fw}×{fh}",
                &[("n", &n), ("fw", &fw), ("fh", &fh)],
            ));
        }
        ui.checkbox(json, tr("Also write JSON data (Aseprite format)"))
            .on_hover_text(tr(
                "Frame positions, durations and tags in a .json beside the PNG, for game engines",
            ));
    }
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui.button(RichText::new(tr("Export…")).strong()).clicked() || enter {
            app.export_scale = sheet.scale;
            app.export_kind = *kind;
            app.export_sheet = *sheet;
            app.export_animation(*kind, *sheet, *tag, *json, *variant);
            choice = Choice::Close;
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            choice = Choice::Close;
        }
    });
    choice
}

type ReplaceFields<'a> = (&'a mut Rgba, &'a mut Rgba, &'a mut u8, &'a mut Scope);

fn colour_button(ui: &mut egui::Ui, c: &mut Rgba) {
    ui.color_edit_button_srgba_unmultiplied(c);
    ui.monospace(if c[3] == 0 {
        "clear".to_string()
    } else {
        format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
    });
}

fn replace_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    (from, to, tolerance, scope): ReplaceFields,
    enter: bool,
    esc: bool,
) -> Choice {
    ui.heading(tr("Replace colour"));
    ui.add_space(6.0);
    egui::Grid::new("replace-fields")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            ui.label(tr("Replace"));
            ui.horizontal(|ui| colour_button(ui, from));
            ui.end_row();
            ui.label(tr("With"));
            ui.horizontal(|ui| {
                colour_button(ui, to);
                if ui.small_button(tr("swap")).clicked() {
                    std::mem::swap(from, to);
                }
            });
            ui.end_row();
            ui.label(tr("Tolerance"));
            ui.add(egui::Slider::new(tolerance, 0..=255))
                .on_hover_text(tr("Also replace colours this close, per channel"));
            ui.end_row();
            ui.label(tr("In"));
            ui.vertical(|ui| {
                for s in Scope::ALL {
                    ui.radio_value(scope, s, s.label());
                }
            });
            ui.end_row();
        });
    if *scope == Scope::Cel && app.selection.is_some() {
        ui.weak(tr("Only inside the selection."));
    }
    if app.doc.indexed {
        ui.weak(tr("Indexed mode: the new colour snaps to the palette."));
    }
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui.button(RichText::new(tr("Replace")).strong()).clicked() || enter {
            let n = app.replace_colour(*from, *to, *tolerance, *scope);
            app.notify(match n {
                0 => "No pixels matched".to_string(),
                1 => "Replaced 1 pixel".to_string(),
                n => format!("Replaced {n} pixels"),
            });
            choice = Choice::Close;
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            choice = Choice::Close;
        }
    });
    choice
}

fn indexed_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    dither: &mut Dither,
    changes: usize,
    enter: bool,
    esc: bool,
) -> Choice {
    ui.heading(tr("Indexed colour mode"));
    ui.add_space(6.0);
    ui.label(crate::i18n::trf(
        "Every pixel becomes one of the palette's {len} colours. Changing a \
         palette colour then recolours the art, and loading a palette swaps \
         colours by position.",
        &[("len", &app.doc.palette.len())],
    ));
    ui.add_space(6.0);
    if changes == 0 {
        ui.weak(tr(
            "Every pixel is already a palette colour: nothing changes.",
        ));
    } else {
        ui.label(crate::i18n::plural(
            changes,
            "{n} pixel will change to the nearest palette colour.",
            "{n} pixels will change to the nearest palette colour.",
            &[],
        ));
        ui.horizontal(|ui| {
            ui.label(tr("Dither"));
            ui.selectable_value(dither, Dither::None, tr("None"));
            ui.selectable_value(dither, Dither::Bayer4, tr("Ordered 4×4"))
                .on_hover_text(tr(
                    "Mix nearby palette colours in a pattern for in-between colours",
                ));
        });
    }
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui.button(RichText::new(tr("Convert")).strong()).clicked() || enter {
            app.set_indexed(true, *dither);
            choice = Choice::Close;
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            choice = Choice::Close;
        }
    });
    choice
}

#[allow(clippy::too_many_arguments)]
fn edit_colour_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    index: usize,
    colour: &mut Rgba,
    hex: &mut String,
    enter: bool,
    esc: bool,
) -> Choice {
    let Some(&old) = app.doc.palette.get(index) else {
        return Choice::Close; // undone underneath us
    };
    ui.heading(crate::i18n::trf(
        "Palette colour {index}",
        &[("index", &index)],
    ));
    ui.add_space(6.0);
    // was | now, side by side
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.0), Sense::hover());
    let half = rect.width() / 2.0;
    let left = egui::Rect::from_min_size(rect.min, Vec2::new(half, rect.height()));
    let right = left.translate(Vec2::new(half, 0.0));
    let rgb = |c: Rgba| Color32::from_rgb(c[0], c[1], c[2]);
    ui.painter().rect_filled(left, 0.0, rgb(old));
    ui.painter().rect_filled(right, 0.0, rgb(*colour));
    ui.add_space(6.0);
    let mut moved = false;
    egui::Grid::new("rgb-sliders")
        .num_columns(2)
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            for (ch, label) in ["Red", "Green", "Blue"].into_iter().enumerate() {
                ui.label(label);
                moved |= ui
                    .add(egui::Slider::new(&mut colour[ch], 0..=255))
                    .changed();
                ui.end_row();
            }
            ui.label(tr("Hex"));
            ui.horizontal(|ui| {
                ui.monospace("#");
                let field = egui::TextEdit::singleline(hex)
                    .desired_width(70.0)
                    .font(egui::TextStyle::Monospace);
                if ui.add(field).changed() {
                    let digits = hex.trim().trim_start_matches('#');
                    if let (6, Ok(v)) = (digits.len(), u32::from_str_radix(digits, 16)) {
                        *colour = crate::palette::rgb(v);
                    }
                }
            });
            ui.end_row();
        });
    if moved {
        *hex = format!("{:02x}{:02x}{:02x}", colour[0], colour[1], colour[2]);
    }
    if app.doc.indexed {
        ui.weak(tr("Indexed mode: every pixel of this colour changes too."));
    }
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui.button(RichText::new(tr("OK")).strong()).clicked() || enter {
            app.edit_palette_colour(index, *colour);
            choice = Choice::Close;
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            choice = Choice::Close;
        }
        if ui
            .add_enabled(app.doc.palette.len() > 1, egui::Button::new(tr("Remove")))
            .clicked()
        {
            app.remove_palette_colour(index);
            choice = Choice::Close;
        }
    });
    choice
}

fn lospec_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    input: &mut String,
    error: &mut Option<String>,
    enter: bool,
    esc: bool,
) -> Choice {
    // a finished download closes the dialog, or shows why it failed
    if let Some(rx) = &app.lospec_job {
        match rx.try_recv() {
            Ok(Ok((name, author, colours))) => {
                app.lospec_job = None;
                let by = if author.is_empty() {
                    String::new()
                } else {
                    format!(" by {author}")
                };
                app.use_palette(colours, &format!("{name}{by}"));
                return Choice::Close;
            }
            Ok(Err(e)) => {
                app.lospec_job = None;
                *error = Some(e);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(100));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                app.lospec_job = None;
                *error = Some("the download stopped".into());
            }
        }
    }
    let busy = app.lospec_job.is_some();
    ui.heading(tr("Download a Lospec palette"));
    ui.add_space(6.0);
    ui.label(tr("Type a palette's name or paste its lospec.com link:"));
    let field = ui.add_enabled(
        !busy,
        egui::TextEdit::singleline(input)
            .hint_text(tr("endesga-32  or  https://lospec.com/palette-list/…")),
    );
    if !busy && input.is_empty() {
        field.request_focus();
    }
    ui.horizontal(|ui| {
        ui.weak(tr("Browse thousands at"));
        ui.hyperlink_to(
            tr("lospec.com/palette-list"),
            "https://lospec.com/palette-list",
        );
    });
    if busy {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(tr("Downloading…"));
        });
    } else if let Some(e) = error {
        ui.colored_label(ui.visuals().error_fg_color, e.as_str());
    }
    if app.doc.indexed {
        ui.weak(tr(
            "Indexed mode: the art swaps to the new colours by position.",
        ));
    }
    ui.add_space(12.0);
    let slug = crate::palette::lospec_slug(input);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        let go = ui
            .add_enabled(
                !busy && slug.is_some(),
                egui::Button::new(RichText::new(tr("Download")).strong()),
            )
            .clicked()
            || (enter && !busy);
        if go {
            if let Some(slug) = slug {
                *error = None;
                app.start_lospec(slug);
            }
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            app.lospec_job = None; // the thread finishes on its own
            choice = Choice::Close;
        }
    });
    choice
}

#[allow(clippy::too_many_arguments)]
fn transform_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    degrees: &mut f32,
    percent: &mut f32,
    how: &mut Resample,
    enter: bool,
    esc: bool,
) -> Choice {
    let about = if app.selection.is_some() || app.floating.is_some() {
        tr("Transforms the selection; the result floats so you can place it.")
    } else {
        tr("Transforms the layer; the result floats so you can place it.")
    };
    ui.heading(tr("Rotate and scale"));
    ui.add_space(4.0);
    ui.weak(about);
    ui.add_space(6.0);
    egui::Grid::new("transform-fields")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            ui.label(tr("Rotate"));
            ui.horizontal(|ui| {
                ui.add(
                    egui::Slider::new(degrees, -180.0..=180.0)
                        .suffix("°")
                        .step_by(1.0),
                );
                for a in [-90.0, 45.0, 90.0] {
                    if ui.small_button(format!("{a:+}°")).clicked() {
                        *degrees = a;
                    }
                }
            });
            ui.end_row();
            ui.label(tr("Scale"));
            ui.horizontal(|ui| {
                ui.add(
                    egui::Slider::new(percent, 10.0..=800.0)
                        .suffix("%")
                        .logarithmic(true),
                );
                for p in [50.0, 200.0] {
                    if ui.small_button(format!("{p}%")).clicked() {
                        *percent = p;
                    }
                }
            });
            ui.end_row();
            ui.label(tr("Pixels"));
            ui.horizontal(|ui| {
                for r in [Resample::RotSprite, Resample::Nearest] {
                    ui.selectable_value(how, r, r.label());
                }
            });
            ui.end_row();
        });
    ui.weak(match how {
        Resample::RotSprite => "RotSprite smooths the art before turning it, so lines stay clean.",
        Resample::Nearest => "Nearest neighbour copies the closest pixel: quick, but jagged.",
    });
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui.button(RichText::new(tr("Apply")).strong()).clicked() || enter {
            let (d, s, r) = (*degrees, *percent / 100.0, *how);
            app.transform(|px, w, h| crate::transform::rotate_scale(px, w, h, d, s, r));
            choice = Choice::Close;
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            choice = Choice::Close;
        }
    });
    choice
}

fn outline_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    (colour, place, shape, frames): (
        &mut Rgba,
        &mut OutlinePlace,
        &mut OutlineShape,
        &mut crate::anim_helpers::FrameScope,
    ),
    enter: bool,
    esc: bool,
) -> Choice {
    ui.heading(tr("Outline"));
    ui.add_space(6.0);
    egui::Grid::new("outline-fields")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            ui.label(tr("Colour"));
            ui.horizontal(|ui| colour_button(ui, colour));
            ui.end_row();
            ui.label(tr("Place"));
            ui.horizontal(|ui| {
                ui.selectable_value(place, OutlinePlace::Outside, tr("Outside"))
                    .on_hover_text(tr("Around the art, on the clear pixels touching it"));
                ui.selectable_value(place, OutlinePlace::Inside, tr("Inside"))
                    .on_hover_text(tr("On the art's own edge pixels"));
            });
            ui.end_row();
            ui.label(tr("Corners"));
            ui.horizontal(|ui| {
                ui.selectable_value(shape, OutlineShape::Round, tr("Round"))
                    .on_hover_text(tr("Only pixels touching up, down, left or right"));
                ui.selectable_value(shape, OutlineShape::Square, tr("Square"))
                    .on_hover_text(tr("Diagonal neighbours too"));
            });
            ui.end_row();
            if app.doc.frames.len() > 1 {
                use crate::anim_helpers::FrameScope;
                ui.label(tr("Frames"));
                ui.horizontal(|ui| {
                    for s in [FrameScope::This, FrameScope::Selected, FrameScope::All] {
                        ui.selectable_value(frames, s, s.label());
                    }
                })
                .response
                .on_hover_text(tr(
                    "Outline this layer on more frames at once, as one undo step",
                ));
                ui.end_row();
            }
        });
    if app.selection.is_some() {
        ui.weak(tr("Only inside the selection."));
    }
    ui.add_space(8.0);
    outline_preview(app, ui, *colour, *place, *shape);
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui.button(RichText::new(tr("Outline")).strong()).clicked() || enter {
            app.outline_frames(*colour, *place, *shape, *frames);
            choice = Choice::Close;
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            choice = Choice::Close;
        }
    });
    choice
}

/// This frame as it would look outlined, so the choice can be seen before
/// it's made. Rebuilt only when the options change.
fn outline_preview(
    app: &App,
    ui: &mut egui::Ui,
    colour: Rgba,
    place: OutlinePlace,
    shape: OutlineShape,
) {
    type Cached = (
        Rgba,
        OutlinePlace,
        OutlineShape,
        usize,
        u64,
        egui::TextureHandle,
    );
    let id = egui::Id::unique("outline-preview");
    let key = (colour, place, shape, app.frame, app.revision);
    let cached: Option<Cached> = ui.data(|d| d.get_temp(id));
    let tex = match cached {
        Some((c, p, s, f, r, tex)) if (c, p, s, f, r) == key => tex,
        _ => {
            let mut doc = app.doc.clone();
            let (w, h) = (doc.width as i32, doc.height as i32);
            let before = doc.buffer(app.frame, app.layer).to_vec();
            let paint = app.paint_colour(colour);
            let out = crate::transform::outline(&before, w, h, paint, place, shape);
            let buf = doc.buffer_mut(app.frame, app.layer);
            for (i, p) in out.into_iter().enumerate() {
                let at = ((i as i32) % w, (i as i32) / w);
                if app.selection.as_ref().is_none_or(|s| s.contains(at)) {
                    buf[i] = p;
                }
            }
            let px: Vec<u8> = doc.composite(app.frame).into_iter().flatten().collect();
            let image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px);
            let tex =
                ui.ctx()
                    .load_texture("outline-preview", image, egui::TextureOptions::NEAREST);
            ui.data_mut(|d| d.insert_temp(id, (key.0, key.1, key.2, key.3, key.4, tex.clone())));
            tex
        }
    };
    // whole-pixel scale, at most 160 px on a side
    let (w, h) = (app.doc.width as f32, app.doc.height as f32);
    let fit = 160.0 / w.max(h);
    let scale = if fit >= 1.0 { fit.floor() } else { fit };
    let size = egui::vec2(w * scale, h * scale);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    if let Some((_, checker)) = &app.checker {
        let uv =
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(size.x / 16.0, size.y / 16.0));
        ui.painter()
            .image(checker.id(), rect, uv, egui::Color32::WHITE);
    }
    ui.painter().image(
        tex.id(),
        rect,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
}

#[allow(clippy::too_many_arguments)]
fn import_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    path: &std::path::Path,
    (w, h): (u32, u32),
    grid: &mut crate::import::Grid,
    use_json: &mut bool,
    has_json: bool,
    enter: bool,
    esc: bool,
) -> Choice {
    ui.heading(tr("Import sprite sheet"));
    ui.add_space(4.0);
    ui.weak(format!(
        "{}  ·  {w}×{h}",
        path.file_name().unwrap_or_default().to_string_lossy()
    ));
    ui.add_space(8.0);
    if has_json {
        ui.radio_value(
            use_json,
            true,
            tr("Use its JSON data (frames, durations and tags)"),
        );
        ui.radio_value(use_json, false, tr("Cut it into a grid"));
    }
    if !*use_json {
        egui::Grid::new("import-grid")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label(tr("Frame size"));
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut grid.frame_w).range(1..=w.min(MAX_SIZE)));
                    ui.label("×");
                    ui.add(egui::DragValue::new(&mut grid.frame_h).range(1..=h.min(MAX_SIZE)));
                });
                ui.end_row();
                ui.label("");
                ui.checkbox(
                    &mut grid.skip_empty_tail,
                    tr("Skip empty frames at the end"),
                );
                ui.end_row();
            });
        let (c, r) = grid.cells(w, h);
        ui.label(crate::i18n::trf(
            "{c} × {r} = up to {n} frames, left to right, top to bottom",
            &[("c", &c), ("r", &r), ("n", &(c * r))],
        ));
        if !w.is_multiple_of(grid.frame_w) || !h.is_multiple_of(grid.frame_h) {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                tr("The image isn't a whole number of frames: the leftover edge is ignored."),
            );
        }
    }
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui.button(RichText::new(tr("Import")).strong()).clicked() || enter {
            let grid = (!*use_json).then_some(*grid);
            choice = Choice::Close;
            app.request(Pending::ImportSheet {
                path: path.to_path_buf(),
                grid,
            });
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            choice = Choice::Close;
        }
    });
    choice
}

fn tag_ui(
    app: &mut App,
    ui: &mut egui::Ui,
    index: usize,
    tag: &mut crate::document::Tag,
    enter: bool,
    esc: bool,
) -> Choice {
    if index >= app.doc.tags.len() {
        return Choice::Close; // undone underneath us
    }
    let last = app.doc.frames.len();
    ui.heading(tr("Tag"));
    ui.add_space(6.0);
    egui::Grid::new("tag-fields")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            ui.label(tr("Name"));
            ui.text_edit_singleline(&mut tag.name);
            ui.end_row();
            ui.label(tr("Frames"));
            ui.horizontal(|ui| {
                let (mut from, mut to) = (tag.from + 1, tag.to + 1);
                ui.add(egui::DragValue::new(&mut from).range(1..=last));
                ui.label(tr("to"));
                ui.add(egui::DragValue::new(&mut to).range(1..=last));
                tag.from = from - 1;
                tag.to = to.max(from) - 1;
            });
            ui.end_row();
            ui.label(tr("Loop"));
            ui.horizontal(|ui| {
                for d in crate::document::Direction::ALL {
                    ui.selectable_value(&mut tag.direction, d, d.label());
                }
            });
            ui.end_row();
            ui.label(tr("Repeat"));
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut tag.repeat).range(0..=999).suffix("×"))
                    .on_hover_text(tr("How many times the whole animation plays this tag (in its loop direction) before going on. 0: once, straight through."));
                if tag.repeat == 0 {
                    ui.weak(tr("once"));
                }
            });
            ui.end_row();
            ui.label(tr("Colour"));
            ui.horizontal(|ui| {
                for c in crate::document::TAG_COLOURS {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                    ui.painter()
                        .rect_filled(rect, 4.0, Color32::from_rgb(c[0], c[1], c[2]));
                    if tag.colour == c {
                        ui.painter().rect_stroke(
                            rect,
                            4.0,
                            egui::Stroke::new(2.0, Color32::WHITE),
                            egui::StrokeKind::Outside,
                        );
                    }
                    if resp.clicked() {
                        tag.colour = c;
                    }
                }
            });
            ui.end_row();
        });
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui.button(RichText::new(tr("OK")).strong()).clicked() || enter {
            app.update_tag(index, tag.clone());
            choice = Choice::Close;
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            choice = Choice::Close;
        }
        if ui.button(tr("Delete tag")).clicked() {
            app.delete_tag(index);
            choice = Choice::Close;
        }
    });
    choice
}

/// The essentials; the manual has the full list.
const ABOUT_KEYS: [(&str, &str); 8] = [
    ("B E G L U O I M H", "tools"),
    ("Ctrl+N / O / S", "new, open, save"),
    ("Ctrl+Z / Ctrl+Shift+Z", "undo, redo"),
    ("Ctrl+E / Ctrl+Shift+E", "export PNG, animation"),
    ("[ ]", "brush size"),
    ("X", "swap colours"),
    ("P  ,  .", "play, previous, next frame"),
    ("0  #", "fit, grid"),
];

fn about_ui(ui: &mut egui::Ui, enter: bool, esc: bool) -> Choice {
    ui.horizontal(|ui| {
        let px = 4.0;
        let n = crate::appicon::SIZE as usize;
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(px * n as f32), Sense::hover());
        for (i, c) in crate::appicon::pixels().into_iter().enumerate() {
            if c[3] > 0 {
                let min = rect.min + Vec2::new((i % n) as f32, (i / n) as f32) * px;
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(min, Vec2::splat(px)),
                    0.0,
                    Color32::from_rgb(c[0], c[1], c[2]),
                );
            }
        }
        ui.add_space(8.0);
        ui.vertical(|ui| {
            ui.heading(tr("Pixel Forge"));
            ui.label(crate::i18n::trf(
                "Version {version}",
                &[("version", &env!("CARGO_PKG_VERSION"))],
            ));
            ui.weak(tr("A desktop pixel art editor. MIT licence."));
        });
    });
    ui.add_space(10.0);
    egui::Grid::new("about-keys").num_columns(2).show(ui, |ui| {
        for (k, what) in ABOUT_KEYS {
            ui.monospace(k);
            ui.label(what);
            ui.end_row();
        }
    });
    ui.add_space(6.0);
    ui.weak(tr(
        "Every shortcut is in the user manual, under docs/manual.",
    ));
    ui.add_space(10.0);
    if ui.button(tr("Close")).clicked() || enter || esc {
        Choice::Close
    } else {
        Choice::Keep
    }
}

fn recover_ui(ui: &mut egui::Ui, files: usize, enter: bool, esc: bool) -> Choice {
    ui.heading(tr("Recover unsaved work?"));
    ui.add_space(4.0);
    ui.label(if files == 1 {
        "Pixel Forge didn't close cleanly last time. \
         An autosave of your unsaved work is available."
            .to_string()
    } else {
        format!(
            "Pixel Forge didn't close cleanly last time. \
             Autosaves of {files} files with unsaved work are available; \
             each opens in its own tab."
        )
    });
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui.button(RichText::new(tr("Recover")).strong()).clicked() || enter {
            choice = Choice::Recover;
        }
        if ui.button(tr("Discard")).clicked() {
            choice = Choice::Discard;
        }
        if ui
            .button(tr("Decide later"))
            .on_hover_text(tr("Keeps the autosave for next time"))
            .clicked()
            || esc
        {
            choice = Choice::Close;
        }
    });
    choice
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tab to the Cancel button and press Enter: only Cancel happens.
    /// Enter with nothing focused still creates the canvas.
    #[test]
    fn enter_presses_the_focused_button() {
        let ctx = egui::Context::default();
        let key = |key, shift| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers {
                shift,
                ..Default::default()
            },
        };
        let mut frame = 0.0;
        let mut pass = |a: &mut App, events: Vec<egui::Event>| {
            frame += 0.1;
            ctx.begin_pass(egui::RawInput {
                time: Some(frame),
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1200.0, 900.0),
                )),
                events,
                ..Default::default()
            });
            a.show_dialogs(&ctx);
            ctx.end_pass().textures_delta.clear();
        };
        let new = || Dialog::NewDocument {
            width: 16,
            height: 16,
        };

        let mut a = App::with_document(crate::document::Document::new(4, 4));
        a.dialog = Some(new());
        for _ in 0..3 {
            pass(&mut a, vec![]);
        }
        // Tab to the first widget, Shift+Tab wraps round to the last
        for shift in [false, true] {
            pass(&mut a, vec![key(Key::Tab, shift)]);
            pass(&mut a, vec![]);
        }
        assert!(
            ctx.memory(|m| m.focused()).is_some(),
            "Tab focuses a widget"
        );
        pass(&mut a, vec![key(Key::Enter, false)]);
        pass(&mut a, vec![]);
        assert!(a.dialog.is_none(), "Cancel closed it");
        assert_eq!(a.doc.width, 4, "and nothing was created");

        let mut a = App::with_document(crate::document::Document::new(4, 4));
        ctx.memory_mut(|m| m.stop_text_input());
        a.dialog = Some(new());
        for _ in 0..3 {
            pass(&mut a, vec![]);
        }
        pass(&mut a, vec![key(Key::Enter, false)]);
        assert!(a.dialog.is_none());
        assert_eq!(a.doc.width, 16, "Enter is Create");
    }
}
