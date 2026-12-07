use crate::presets::{Preset, PRESETS};
use crate::DreamwarpParams;
use nih_plug::prelude::*;
use nih_plug_egui::egui::{self, Color32, RichText};
use nih_plug_egui::{create_egui_editor, widgets::ParamSlider, EguiState};
use std::sync::Arc;

const BG: Color32 = Color32::from_rgb(18, 10, 30);
const MAGENTA: Color32 = Color32::from_rgb(255, 70, 200);
const CYAN: Color32 = Color32::from_rgb(60, 230, 255);
const LIME: Color32 = Color32::from_rgb(170, 255, 80);
const ORANGE: Color32 = Color32::from_rgb(255, 160, 40);
const VIOLET: Color32 = Color32::from_rgb(170, 120, 255);

pub fn default_state() -> Arc<EguiState> {
    EguiState::from_size(400, 720)
}

pub fn create(params: Arc<DreamwarpParams>) -> Option<Box<dyn Editor>> {
    create_egui_editor(
        params.editor_state.clone(),
        (),
        |ctx, _| {
            let mut visuals = egui::Visuals::dark();
            visuals.panel_fill = BG;
            visuals.selection.bg_fill = MAGENTA;
            ctx.set_visuals(visuals);
        },
        move |ctx, setter, _| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("DREAMWARP").size(30.0).strong().color(MAGENTA));
                    ui.label(RichText::new("psychedelic multi-fx  ·  by SmokedSalmonSounds").italics().color(CYAN));
                });
                ui.add_space(8.0);

                section(ui, "PRESETS", Color32::WHITE, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for preset in PRESETS {
                            if ui.button(preset.name).clicked() {
                                apply_preset(&params, setter, preset);
                            }
                        }
                    });
                });
                section(ui, "TRIP  (master intensity)", MAGENTA, |ui| {
                    slider(ui, "Trip", &params.trip, setter);
                });
                section(ui, "MOTION", CYAN, |ui| {
                    slider(ui, "Rate", &params.rate, setter);
                    slider(ui, "Sync", &params.rate_sync, setter);
                    slider(ui, "Division", &params.rate_div, setter);
                    slider(ui, "Warp", &params.warp, setter);
                });
                section(ui, "PHASER", LIME, |ui| {
                    slider(ui, "Amount", &params.phaser, setter);
                    slider(ui, "Resonance", &params.resonance, setter);
                });
                section(ui, "ECHO", ORANGE, |ui| {
                    slider(ui, "Amount", &params.echo, setter);
                    slider(ui, "Time", &params.echo_time, setter);
                    slider(ui, "Sync", &params.echo_sync, setter);
                    slider(ui, "Division", &params.echo_div, setter);
                    slider(ui, "Feedback", &params.feedback, setter);
                });
                section(ui, "SPACE", VIOLET, |ui| {
                    slider(ui, "Amount", &params.space, setter);
                    slider(ui, "Decay", &params.decay, setter);
                    slider(ui, "Shimmer", &params.shimmer, setter);
                });
                section(ui, "OUTPUT", Color32::LIGHT_GRAY, |ui| {
                    slider(ui, "Width", &params.width, setter);
                    slider(ui, "Mix", &params.mix, setter);
                    slider(ui, "Output", &params.gain, setter);
                });
            });
        },
    )
}

fn section(ui: &mut egui::Ui, title: &str, color: Color32, body: impl FnOnce(&mut egui::Ui)) {
    ui.label(RichText::new(title).strong().color(color));
    ui.indent(title, body);
    ui.add_space(6.0);
}

fn slider<P: Param>(ui: &mut egui::Ui, label: &str, param: &P, setter: &ParamSetter) {
    ui.horizontal(|ui| {
        ui.add_sized([80.0, 18.0], egui::Label::new(label));
        ui.add(ParamSlider::for_param(param, setter).with_width(220.0));
    });
}

fn set<P: Param>(setter: &ParamSetter, param: &P, value: P::Plain) {
    setter.begin_set_parameter(param);
    setter.set_parameter(param, value);
    setter.end_set_parameter(param);
}

/// Loads a factory preset. Output gain is left alone so switching presets
/// doesn't change the level of your mix.
fn apply_preset(p: &DreamwarpParams, setter: &ParamSetter, preset: &Preset) {
    let s = &preset.settings;
    set(setter, &p.trip, s.trip);
    set(setter, &p.rate, s.rate_hz);
    set(setter, &p.rate_sync, preset.rate_sync.is_some());
    if let Some(div) = preset.rate_sync {
        set(setter, &p.rate_div, div);
    }
    set(setter, &p.warp, s.warp);
    set(setter, &p.phaser, s.phaser);
    set(setter, &p.resonance, s.resonance);
    set(setter, &p.echo, s.echo);
    set(setter, &p.echo_time, s.echo_time_ms);
    set(setter, &p.echo_sync, preset.echo_sync.is_some());
    if let Some(div) = preset.echo_sync {
        set(setter, &p.echo_div, div);
    }
    set(setter, &p.feedback, s.feedback);
    set(setter, &p.space, s.space);
    set(setter, &p.decay, s.decay_s);
    set(setter, &p.shimmer, s.shimmer);
    set(setter, &p.width, s.width);
    set(setter, &p.mix, s.mix);
}
