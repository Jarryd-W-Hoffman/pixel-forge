//! The Reduce colours and Colour variants dialogs. Both preview on the
//! canvas while open, and put the original back on Cancel.

use crate::i18n::{plural, tr, trf};
use eframe::egui::{self, Color32, RichText, Sense, Ui, Vec2};

use crate::app::App;
use crate::colour::Dither;
use crate::dialogs::Choice;
use crate::document::{Document, Rgba};
use crate::files::Dialog;
use crate::variants::{self, Variant};

impl App {
    pub fn open_reduce(&mut self) {
        self.commit_floating();
        self.cancel_gesture();
        let used = variants::colour_counts(&self.doc).len();
        self.dialog = Some(Dialog::Reduce {
            colours: used.clamp(2, 16),
            dither: Dither::None,
            original: Box::new(self.doc.clone()),
            shown: None,
        });
    }

    pub fn open_variants(&mut self) {
        self.commit_floating();
        self.cancel_gesture();
        self.dialog = Some(Dialog::Variants {
            variants: self.doc.variants.clone(),
            selected: (!self.doc.variants.is_empty()).then_some(0),
            original: Box::new(self.doc.clone()),
            shown: None,
            hue: 0,
        });
    }
}

/// A colour swatch, `size` square, with a checkerboard under see-through
/// colours.
fn swatch(ui: &mut Ui, c: Rgba, size: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let p = ui.painter();
    if c[3] < 255 {
        p.rect_filled(rect, 2.0, Color32::from_gray(90));
        let half = egui::Rect::from_min_size(rect.min, rect.size() / 2.0);
        p.rect_filled(half, 0.0, Color32::from_gray(160));
        p.rect_filled(
            half.translate(rect.size() / 2.0),
            0.0,
            Color32::from_gray(160),
        );
    }
    p.rect_filled(
        rect,
        2.0,
        Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]),
    );
    p.rect_stroke(
        rect,
        2.0,
        ui.visuals().widgets.noninteractive.bg_stroke,
        egui::StrokeKind::Inside,
    );
    resp
}

pub fn reduce_ui(
    app: &mut App,
    ui: &mut Ui,
    (colours, dither, original, shown): (
        &mut usize,
        &mut Dither,
        &mut Box<Document>,
        &mut Option<(usize, Dither)>,
    ),
    enter: bool,
    esc: bool,
) -> Choice {
    ui.set_width(420.0);
    ui.heading(tr("Reduce colours"));
    ui.add_space(4.0);
    let used = variants::colour_counts(original).len();
    ui.label(plural(
        used,
        "The art uses {n} colour. Choose how many to keep: Pixel Forge picks the ones that keep it looking most like itself, and they become the palette.",
        "The art uses {n} colours. Choose how many to keep: Pixel Forge picks the ones that keep it looking most like itself, and they become the palette.",
        &[],
    ));
    ui.add_space(6.0);
    let most = used.clamp(2, 256);
    ui.horizontal(|ui| {
        ui.label(tr("Colours"));
        ui.add(egui::Slider::new(colours, 2..=most));
    });
    ui.horizontal(|ui| {
        ui.label(tr("Dither"));
        ui.selectable_value(dither, Dither::None, tr("None"));
        ui.selectable_value(dither, Dither::Bayer4, tr("Ordered 4×4"))
            .on_hover_text(tr(
                "Mix nearby palette colours in a pattern for in-between colours",
            ));
    });
    // live preview, redone only when something changed
    let now = (*colours, *dither);
    if *shown != Some(now) {
        let mut doc = (**original).clone();
        variants::reduce(&mut doc, *colours, *dither);
        app.doc = doc;
        app.dirty = true;
        *shown = Some(now);
    }
    ui.add_space(6.0);
    ui.label(tr("The new palette"));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(2.0);
        for c in app.doc.palette.clone() {
            swatch(ui, c, 16.0);
        }
    });
    ui.weak(tr(
        "Only the art changes: normal maps and reference layers keep their colours.",
    ));
    ui.add_space(12.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        if ui.button(RichText::new(tr("Reduce")).strong()).clicked() || enter {
            let reduced = std::mem::replace(&mut app.doc, (**original).clone());
            let name = trf("Reduce to {n} colours", &[("n", &reduced.palette.len())]);
            app.structural_named(Some(name.as_str()), move |d| *d = reduced);
            app.primary = app.paint_colour(app.primary);
            app.secondary = app.paint_colour(app.secondary);
            app.dirty = true;
            choice = Choice::Close;
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            app.doc = (**original).clone();
            app.dirty = true;
            choice = Choice::Close;
        }
    });
    choice
}

/// The colours the art uses, palette colours first (in palette order),
/// then the rest, most used first.
fn used_colours(doc: &Document) -> Vec<Rgba> {
    let counts = variants::colour_counts(doc);
    let mut out: Vec<Rgba> = Vec::new();
    for c in &doc.palette {
        if counts.contains_key(&[c[0], c[1], c[2]]) && !out.iter().any(|o| o[..3] == c[..3]) {
            out.push([c[0], c[1], c[2], 255]);
        }
    }
    let mut rest: Vec<([u8; 3], u32)> = counts
        .into_iter()
        .filter(|(c, _)| !out.iter().any(|o| o[..3] == c[..]))
        .collect();
    rest.sort_unstable_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    out.extend(rest.into_iter().map(|(c, _)| [c[0], c[1], c[2], 255]));
    out
}

/// The Colour variants dialog's state: the variants being edited, the
/// one shown, the document as it was, what the canvas shows, the hue shift.
type VariantFields<'a> = (
    &'a mut Vec<Variant>,
    &'a mut Option<usize>,
    &'a mut Box<Document>,
    &'a mut Option<(Vec<Variant>, Option<usize>)>,
    &'a mut i32,
);

/// At most this many colours are listed (a painted image may have more).
const LISTED: usize = 128;

pub fn variants_ui(
    app: &mut App,
    ui: &mut Ui,
    (list, selected, original, shown, hue): VariantFields,
    enter: bool,
    esc: bool,
) -> Choice {
    ui.set_width(600.0);
    ui.heading(tr("Colour variants"));
    ui.add_space(4.0);
    ui.label(tr(
        "The same sprite in other colours: a red team and a blue team, a green slime and a fire slime. Each variant swaps some colours, is saved with the sprite, and syncs to the game beside it.",
    ));
    ui.add_space(8.0);
    let colours = used_colours(original);
    ui.horizontal_top(|ui| {
        // the variants
        ui.vertical(|ui| {
            ui.set_width(170.0);
            if ui
                .selectable_label(selected.is_none(), tr("Original"))
                .clicked()
            {
                *selected = None;
            }
            for (i, v) in list.iter().enumerate() {
                if ui
                    .selectable_label(*selected == Some(i), &v.name)
                    .clicked()
                {
                    *selected = Some(i);
                    *hue = 0;
                }
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("New")).clicked() {
                    list.push(Variant {
                        name: trf("Variant {n}", &[("n", &(list.len() + 1))]),
                        swaps: Vec::new(),
                    });
                    *selected = Some(list.len() - 1);
                    *hue = 0;
                }
                if let Some(i) = *selected {
                    if ui.button(tr("Duplicate")).clicked() {
                        let mut copy = list[i].clone();
                        copy.name = trf("{name} copy", &[("name", &copy.name)]);
                        list.insert(i + 1, copy);
                        *selected = Some(i + 1);
                    }
                    if ui.button(tr("Delete")).clicked() {
                        list.remove(i);
                        *selected = i.checked_sub(1).or((!list.is_empty()).then_some(0));
                    }
                }
            });
            // the variant, at a size the dialog doesn't hide
            ui.add_space(10.0);
            if let Some(tex) = ui.data(|d| d.get_temp::<egui::TextureHandle>(thumb_id())) {
                let [w, h] = tex.resolution();
                let k = (160 / w.max(h).max(1)).max(1) as f32;
                ui.image((tex.id(), Vec2::new(w as f32 * k, h as f32 * k)));
            }
        });
        ui.add_space(16.0);
        // the selected variant's swaps
        ui.vertical(|ui| {
            let Some(i) = *selected else {
                ui.weak(tr("The sprite as you drew it. Make a variant with New."));
                return;
            };
            let v = &mut list[i];
            ui.horizontal(|ui| {
                ui.label(tr("Name"));
                ui.text_edit_singleline(&mut v.name);
            });
            ui.weak(trf("Syncs as …_{slug}", &[("slug", &v.slug())]));
            ui.horizontal(|ui| {
                ui.label(tr("Shift every hue"));
                if ui
                    .add(egui::Slider::new(hue, -180..=180).suffix("°"))
                    .on_hover_text(tr(
                        "Sets every colour to the original turned round the colour wheel; then fine-tune any of them",
                    ))
                    .changed()
                {
                    for c in &colours {
                        let (h, s, l) = crate::adjust::rgb_to_hsl(*c);
                        let [r, g, b] = crate::adjust::hsl_to_rgb(h + *hue as f32, s, l);
                        v.set(*c, [r, g, b, 255]);
                    }
                }
                if !v.swaps.is_empty() && ui.small_button(tr("Reset")).clicked() {
                    v.swaps.clear();
                    *hue = 0;
                }
            });
            ui.add_space(4.0);
            if colours.len() > LISTED {
                ui.weak(trf(
                    "The {n} most used colours (painted art can have many):",
                    &[("n", &LISTED)],
                ));
            }
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                egui::Grid::new("variant-swaps")
                    .num_columns(4)
                    .spacing([8.0, 4.0])
                    .show(ui, |ui| {
                        for &from in colours.iter().take(LISTED) {
                            let to = v.to(from).unwrap_or(from);
                            swatch(ui, from, 20.0).on_hover_text(hex(from));
                            ui.label(tr("becomes"));
                            let mut c32 = Color32::from_rgb(to[0], to[1], to[2]);
                            ui.horizontal(|ui| {
                                if ui.color_edit_button_srgba(&mut c32).changed() {
                                    v.set(from, [c32.r(), c32.g(), c32.b(), 255]);
                                }
                                ui.menu_button(tr("Palette"), |ui| {
                                    ui.set_max_width(200.0);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::splat(2.0);
                                        for &p in &original.palette {
                                            if swatch(ui, p, 18.0).on_hover_text(hex(p)).clicked() {
                                                v.set(from, p);
                                                ui.close();
                                            }
                                        }
                                    });
                                });
                            });
                            if v.to(from).is_some() {
                                if ui.small_button(tr("Keep")).on_hover_text(tr("Leave this colour as it is")).clicked() {
                                    v.set(from, from);
                                }
                            } else {
                                ui.label("");
                            }
                            ui.end_row();
                        }
                    });
            });
        });
    });

    // the canvas shows the chosen variant
    let now = (list.clone(), *selected);
    if shown.as_ref() != Some(&now) {
        let mut doc = (**original).clone();
        if let Some(v) = selected.and_then(|i| list.get(i)) {
            v.apply(&mut doc);
        }
        let frame = app.frame.min(doc.frames.len() - 1);
        let px: Vec<u8> = doc.composite(frame).into_iter().flatten().collect();
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [doc.width as usize, doc.height as usize],
            &px,
        );
        let tex = ui
            .ctx()
            .load_texture("variant-thumb", image, egui::TextureOptions::NEAREST);
        ui.data_mut(|d| d.insert_temp(thumb_id(), tex));
        app.doc = doc;
        app.dirty = true;
        *shown = Some(now);
    }

    ui.add_space(10.0);
    let mut choice = Choice::Keep;
    ui.horizontal(|ui| {
        let restore = |app: &mut App| {
            app.doc = (**original).clone();
            app.dirty = true;
        };
        if ui.button(RichText::new(tr("OK")).strong()).clicked() || enter {
            restore(app);
            if *list != app.doc.variants {
                let new = list.clone();
                app.structural_named(Some(tr("Colour variants")), move |d| d.variants = new);
            }
            choice = Choice::Close;
        }
        if let Some(i) = *selected {
            if ui
                .button(tr("Paint it into the art"))
                .on_hover_text(tr(
                    "Recolour the sprite itself with this variant (it can be undone)",
                ))
                .clicked()
            {
                restore(app);
                let (new, v) = (list.clone(), list[i].clone());
                let name = v.name.clone();
                app.structural_named(Some(name.as_str()), move |d| {
                    d.variants = new;
                    v.apply(d);
                });
                choice = Choice::Close;
            }
        }
        if ui.button(tr("Cancel")).clicked() || esc {
            restore(app);
            choice = Choice::Close;
        }
    });
    choice
}

fn thumb_id() -> egui::Id {
    egui::Id::unique("variant-thumb")
}

fn hex(c: Rgba) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgba = [224, 84, 58, 255];
    const BLUE: Rgba = [58, 140, 224, 255];

    fn pass(a: &mut App, ctx: &egui::Context, key: Option<egui::Key>) {
        let events = key
            .map(|key| {
                vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Default::default(),
                }]
            })
            .unwrap_or_default();
        ctx.begin_pass(egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1400.0, 1000.0),
            )),
            events,
            ..Default::default()
        });
        a.show_dialogs(ctx);
        ctx.end_pass().textures_delta.clear();
    }

    /// Four shades of red and a blue: plenty to reduce.
    fn shaded() -> App {
        let mut doc = Document::new(5, 1);
        doc.buffer_mut(0, 0).copy_from_slice(&[
            RED,
            [230, 90, 60, 255],
            [220, 80, 55, 255],
            [226, 86, 59, 255],
            BLUE,
        ]);
        App::with_document(doc)
    }

    #[test]
    fn reduce_previews_then_applies_as_one_step() {
        let ctx = egui::Context::default();
        let mut a = shaded();
        let before = a.doc.clone();
        a.open_reduce();
        if let Some(Dialog::Reduce { colours, .. }) = &mut a.dialog {
            assert_eq!(*colours, 5, "starts at what the art uses, up to 16");
            *colours = 2;
        }
        pass(&mut a, &ctx, None);
        assert_eq!(
            variants::colour_counts(&a.doc).len(),
            2,
            "the canvas previews it"
        );
        pass(&mut a, &ctx, Some(egui::Key::Escape));
        assert!(a.dialog.is_none());
        assert_eq!(a.doc, before, "Cancel puts it back");

        a.open_reduce();
        if let Some(Dialog::Reduce { colours, .. }) = &mut a.dialog {
            *colours = 2;
        }
        for _ in 0..3 {
            pass(&mut a, &ctx, None);
        }
        pass(&mut a, &ctx, Some(egui::Key::Enter));
        assert!(a.dialog.is_none());
        assert_eq!(a.doc.palette.len(), 2);
        let px = a.doc.buffer(0, 0);
        assert_ne!(px[4], px[0], "the blue and the reds stay apart");
        assert!(px.iter().all(|p| a.doc.palette.contains(p)));
        a.undo();
        assert_eq!(a.doc, before, "one undo step");
    }

    #[test]
    fn variants_preview_and_save_with_the_sprite() {
        let ctx = egui::Context::default();
        let mut a = shaded();
        let before = a.doc.clone();
        a.open_variants();
        if let Some(Dialog::Variants {
            variants, selected, ..
        }) = &mut a.dialog
        {
            assert!(variants.is_empty() && selected.is_none());
            variants.push(Variant {
                name: "Blue".into(),
                swaps: vec![(RED, BLUE)],
            });
            *selected = Some(0);
        }
        pass(&mut a, &ctx, None);
        assert_eq!(a.doc.buffer(0, 0)[0], BLUE, "the canvas shows the variant");
        pass(&mut a, &ctx, Some(egui::Key::Escape));
        assert_eq!(a.doc, before, "Cancel puts it back");

        a.open_variants();
        if let Some(Dialog::Variants {
            variants, selected, ..
        }) = &mut a.dialog
        {
            variants.push(Variant {
                name: "Blue".into(),
                swaps: vec![(RED, BLUE)],
            });
            *selected = Some(0);
        }
        for _ in 0..3 {
            pass(&mut a, &ctx, None);
        }
        pass(&mut a, &ctx, Some(egui::Key::Enter));
        assert!(a.dialog.is_none());
        assert_eq!(a.doc.buffer(0, 0)[0], RED, "OK keeps the art as drawn");
        assert_eq!(a.doc.variants.len(), 1, "and saves the variant with it");
        a.undo();
        assert!(a.doc.variants.is_empty());
    }

    #[test]
    fn used_colours_list_palette_colours_first() {
        let mut doc = Document::new(4, 1);
        doc.palette = vec![[9, 9, 9, 255], [1, 1, 1, 255], [5, 5, 5, 255]];
        doc.buffer_mut(0, 0).copy_from_slice(&[
            [7, 7, 7, 255],
            [7, 7, 7, 255],
            [5, 5, 5, 255],
            [1, 1, 1, 128],
        ]);
        assert_eq!(
            used_colours(&doc),
            vec![[1, 1, 1, 255], [5, 5, 5, 255], [7, 7, 7, 255]],
            "palette order (unused 9 left out), then the rest"
        );
    }
}
