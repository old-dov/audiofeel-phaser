//! egui editor: preset browser on top, one slider per parameter below.

use nih_plug::prelude::*;
use nih_plug_egui::{
    create_egui_editor,
    egui::{self, Color32, FontId, RichText},
    widgets, EguiState,
};
use std::sync::Arc;

use crate::presets::{Preset, PRESETS};
use crate::dsp::{allpass_coeff, lfo, response_db, swept_frequency};
use crate::{PhaserParams, Telemetry};
use std::sync::atomic::Ordering;

const ACCENT: Color32 = Color32::from_rgb(0xE0, 0x8A, 0x1E);
const BG: Color32 = Color32::from_rgb(0x10, 0x10, 0x12);
const PANEL: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1E);
const TEXT_DIM: Color32 = Color32::from_rgb(0x9A, 0x9A, 0xA2);

pub fn default_state() -> Arc<EguiState> {
    EguiState::from_size(480, 500)
}

pub fn create(
    params: Arc<PhaserParams>,
    telemetry: Arc<Telemetry>,
    state: Arc<EguiState>,
) -> Option<Box<dyn Editor>> {
    create_egui_editor(
        state,
        (),
        |ctx, _| apply_style(ctx),
        move |ctx, setter, _| {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::same(16)))
                .show(ctx, |ui| draw(ui, &params, &telemetry, setter));
        },
    )
}

fn apply_style(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.panel_fill = BG;
    style.visuals.window_fill = PANEL;
    style.visuals.extreme_bg_color = PANEL;
    style.visuals.selection.bg_fill = ACCENT;
    style.visuals.widgets.inactive.bg_fill = PANEL;
    style.visuals.widgets.inactive.weak_bg_fill = PANEL;
    style.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x26, 0x26, 0x2C);
    style.visuals.widgets.active.weak_bg_fill = Color32::from_rgb(0x32, 0x32, 0x3A);
    // Sharp corners everywhere (professional-tool look).
    let sharp = egui::CornerRadius::ZERO;
    style.visuals.widgets.noninteractive.corner_radius = sharp;
    style.visuals.widgets.inactive.corner_radius = sharp;
    style.visuals.widgets.hovered.corner_radius = sharp;
    style.visuals.widgets.active.corner_radius = sharp;
    style.visuals.widgets.open.corner_radius = sharp;
    style.visuals.window_corner_radius = sharp;
    style.visuals.menu_corner_radius = sharp;
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    ctx.set_style(style);
}

fn set<P: Param>(setter: &ParamSetter, param: &P, value: P::Plain) {
    setter.begin_set_parameter(param);
    setter.set_parameter(param, value);
    setter.end_set_parameter(param);
}

fn apply_preset(setter: &ParamSetter, p: &PhaserParams, pr: &Preset) {
    set(setter, &p.rate, pr.rate_hz);
    set(setter, &p.depth, pr.depth_oct);
    set(setter, &p.center, pr.center_hz);
    set(setter, &p.feedback, pr.feedback);
    set(setter, &p.stereo, pr.stereo_deg);
    set(setter, &p.stages, pr.stages);
    set(setter, &p.mix, pr.mix);
    set(setter, &p.invert, pr.invert);
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3 * (1.0 + b.abs())
}

/// Index of the preset whose values equal the current parameters, if any.
fn current_preset(p: &PhaserParams) -> Option<usize> {
    PRESETS.iter().position(|pr| {
        close(p.rate.value(), pr.rate_hz)
            && close(p.depth.value(), pr.depth_oct)
            && close(p.center.value(), pr.center_hz)
            && close(p.feedback.value(), pr.feedback)
            && close(p.stereo.value(), pr.stereo_deg)
            && p.stages.value() == pr.stages
            && close(p.mix.value(), pr.mix)
            && p.invert.value() == pr.invert
    })
}

fn draw(ui: &mut egui::Ui, params: &Arc<PhaserParams>, telemetry: &Telemetry, setter: &ParamSetter) {
    ui.label(RichText::new("AUDIOFEEL PHASER").font(FontId::monospace(18.0)).color(ACCENT));
    ui.separator();

    // Preset browser: previous / dropdown / next.
    let current = current_preset(params);
    let label = match current {
        Some(i) => PRESETS[i].name.to_string(),
        None => "Custom".to_string(),
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new("PRESET").font(FontId::monospace(12.0)).color(TEXT_DIM));
        let n = PRESETS.len();
        let from = current.unwrap_or(0);
        if ui.button("<").clicked() {
            apply_preset(setter, params, &PRESETS[(from + n - 1) % n]);
        }
        egui::ComboBox::from_id_salt("preset")
            .width(200.0)
            .selected_text(RichText::new(label).font(FontId::monospace(13.0)))
            .show_ui(ui, |ui| {
                for (i, pr) in PRESETS.iter().enumerate() {
                    if ui.selectable_label(current == Some(i), pr.name).clicked() {
                        apply_preset(setter, params, pr);
                    }
                }
            });
        if ui.button(">").clicked() {
            apply_preset(setter, params, &PRESETS[(from + 1) % n]);
        }
    });
    ui.separator();

    draw_response(ui, params, telemetry);
    ui.separator();

    egui::Grid::new("params").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
        row(ui, "RATE", |ui| ui.add(widgets::ParamSlider::for_param(&params.rate, setter)));
        row(ui, "DEPTH", |ui| ui.add(widgets::ParamSlider::for_param(&params.depth, setter)));
        row(ui, "CENTER", |ui| ui.add(widgets::ParamSlider::for_param(&params.center, setter)));
        row(ui, "FEEDBACK", |ui| ui.add(widgets::ParamSlider::for_param(&params.feedback, setter)));
        row(ui, "STEREO", |ui| ui.add(widgets::ParamSlider::for_param(&params.stereo, setter)));
        row(ui, "STAGES", |ui| ui.add(widgets::ParamSlider::for_param(&params.stages, setter)));
        row(ui, "MIX", |ui| ui.add(widgets::ParamSlider::for_param(&params.mix, setter)));
        row(ui, "INVERT", |ui| ui.add(widgets::ParamSlider::for_param(&params.invert, setter)));
    });
}

fn row(ui: &mut egui::Ui, name: &str, add: impl FnOnce(&mut egui::Ui) -> egui::Response) {
    ui.label(RichText::new(name).font(FontId::monospace(12.0)).color(TEXT_DIM));
    add(ui);
    ui.end_row();
}

/// Frequency response of the effect with the current settings, plus a marker at the all-pass
/// break frequency the LFO is sweeping right now (left channel bright, right channel dim).
fn draw_response(ui: &mut egui::Ui, params: &PhaserParams, telemetry: &Telemetry) {
    const F_MIN: f32 = 20.0;
    const F_MAX: f32 = 20_000.0;
    const DB_MIN: f32 = -40.0;
    const DB_MAX: f32 = 12.0;

    let size = egui::vec2(ui.available_width(), 130.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, PANEL);

    let x_of = |f: f32| rect.left() + rect.width() * (f / F_MIN).ln() / (F_MAX / F_MIN).ln();
    let y_of = |db: f32| rect.bottom() - rect.height() * (db - DB_MIN) / (DB_MAX - DB_MIN);
    let grid = Color32::from_rgb(0x2C, 0x2C, 0x33);

    for f in [100.0, 1_000.0, 10_000.0] {
        painter.line_segment(
            [egui::pos2(x_of(f), rect.top()), egui::pos2(x_of(f), rect.bottom())],
            egui::Stroke::new(1.0, grid),
        );
    }
    for db in [-30.0, -20.0, -10.0, 0.0] {
        painter.line_segment(
            [egui::pos2(rect.left(), y_of(db)), egui::pos2(rect.right(), y_of(db))],
            egui::Stroke::new(1.0, grid),
        );
    }

    let sr = telemetry.sample_rate.load(Ordering::Relaxed).max(8_000.0);
    let phase = telemetry.phase.load(Ordering::Relaxed);
    let stereo = params.stereo.value() / 360.0;
    let center = params.center.value();
    let depth = params.depth.value();
    let n_stages = match params.stages.value() {
        crate::StageCount::Two => 2,
        crate::StageCount::Four => 4,
        crate::StageCount::Six => 6,
        crate::StageCount::Eight => 8,
        crate::StageCount::Twelve => 12,
    };
    let feedback = params.feedback.value();
    let mix = params.mix.value();
    let invert = params.invert.value();

    // Left channel's current break frequency drives the curve.
    let f_left = swept_frequency(center, depth, lfo(phase));
    let f_right = swept_frequency(center, depth, lfo((phase + stereo).fract()));
    let coeff = allpass_coeff(f_left, sr);

    let points: Vec<egui::Pos2> = (0..=240)
        .map(|i| {
            let f = F_MIN * (F_MAX / F_MIN).powf(i as f32 / 240.0);
            egui::pos2(x_of(f), y_of(response_db(f, sr, coeff, n_stages, feedback, mix, invert)))
        })
        .collect();
    painter.add(egui::Shape::line(points, egui::Stroke::new(1.5, ACCENT)));

    for (f, alpha) in [(f_right, 90u8), (f_left, 255u8)] {
        let x = x_of(f.clamp(F_MIN, F_MAX));
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            egui::Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xE0, 0x8A, 0x1E, alpha)),
        );
    }
    painter.text(
        rect.left_top() + egui::vec2(6.0, 4.0),
        egui::Align2::LEFT_TOP,
        format!("{:.0} Hz", f_left),
        FontId::monospace(11.0),
        TEXT_DIM,
    );
}
