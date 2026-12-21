//! Main menu, tuning panel, controls overlay, keyboard shortcuts and autoplay.

use egui::{Align2, Button, Color32, Id, Key, LayerId, Order, RichText, Slider, Window};
use serde::{Deserialize, Serialize};

use super::{GuiMode, SamsaraApp};
use crate::app::calculate::util::{Algorithm, GenerationSettings};
use crate::app::morph_sim::{MOODS, SimParams};

/// What happens once a transformation has finished forming.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) enum Autoplay {
    /// stop on the finished face (the original behaviour)
    Off,
    /// replay the same transformation
    Loop,
    /// play it backwards, then forwards, forever
    PingPong,
    /// jump to a random preset
    Shuffle,
}

/// Everything the tuning panel controls. Saved between runs.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Tuning {
    pub sim: SimParams,
    /// physics steps per frame
    pub speed: f32,
    pub autoplay: Autoplay,
    /// seconds to hold the finished face before autoplay moves on
    pub hold_secs: f32,
    pub new_resolution: u32,
    pub new_proximity: i64,
    pub new_algorithm: Algorithm,
    pub start_on_menu: bool,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            sim: SimParams::default(),
            speed: 1.0,
            autoplay: Autoplay::Off,
            hold_secs: 2.0,
            new_resolution: 128,
            new_proximity: 13,
            new_algorithm: Algorithm::Genetic,
            start_on_menu: true,
        }
    }
}

impl Tuning {
    /// Generation settings for a new image, using the defaults from the panel.
    pub fn new_settings(&self, name: String) -> GenerationSettings {
        let mut s = GenerationSettings::default(uuid::Uuid::new_v4(), name);
        s.sidelen = self.new_resolution;
        s.proximity_importance = self.new_proximity;
        s.algorithm = self.new_algorithm;
        s
    }

    fn current_mood(&self) -> Option<&'static str> {
        MOODS
            .iter()
            .find(|m| m.params == self.sim && m.speed == self.speed)
            .map(|m| m.name)
    }
}

/// Per-session UI state for this module (not saved).
#[derive(Default)]
pub(crate) struct MenuState {
    pub show_menu: bool,
    pub show_tuning: bool,
    pub show_help: bool,
    step_accum: f32,
    settled_since: Option<f64>,
    anim_frames: u32,
    last_age: u32,
    rng_counter: u64,
}

impl MenuState {
    pub fn new(show_menu: bool) -> Self {
        Self {
            show_menu,
            ..Default::default()
        }
    }
}

const SHORTCUTS: &[(&str, &str)] = &[
    ("esc", "main menu"),
    ("space", "replay"),
    ("r", "flip direction (reverse)"),
    ("e", "explode"),
    ("s", "shuffle: random preset"),
    ("← / →", "previous / next preset"),
    ("1 – 8", "switch mood"),
    ("t", "tuning panel"),
    ("h", "this list"),
    #[cfg(not(target_arch = "wasm32"))]
    ("f11", "fullscreen"),
];

impl SamsaraApp {
    // ---------- per-frame hooks called from gui.rs ----------

    /// How many physics steps to run this frame, from the speed setting.
    pub(super) fn steps_this_frame(&mut self) -> u32 {
        self.sim.params = self.gui.tuning.sim;
        let m = &mut self.gui.menu;
        m.step_accum += self.gui.tuning.speed;
        let n = m.step_accum.floor();
        m.step_accum -= n;
        n as u32
    }

    /// After a transformation finishes, hold it, then loop / ping-pong /
    /// shuffle. The main menu always ping-pongs so the backdrop stays alive.
    pub(super) fn run_autoplay(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, time: f64) {
        let busy = !matches!(self.gui.mode, GuiMode::Transform)
            || !self.gui.animate
            || self.gif_recorder.is_recording()
            || self.preview_image.is_some()
            || self.gui.configuring_generation.is_some()
            || self.gui.show_progress_modal.is_some();
        let (mode, hold) = if self.gui.menu.show_menu {
            (Autoplay::PingPong, 1.5)
        } else {
            (self.gui.tuning.autoplay, self.gui.tuning.hold_secs as f64)
        };
        if busy || mode == Autoplay::Off {
            self.gui.menu.settled_since = None;
            return;
        }

        let age = self.sim.age();
        let m = &mut self.gui.menu;
        if age < m.last_age {
            // something restarted the animation
            m.anim_frames = 0;
            m.settled_since = None;
        }
        m.last_age = age;
        m.anim_frames += 1;

        let (dist, _) = self.sim.stats(&self.seeds, self.size.0);
        // chaotic moods never fully settle, so give up waiting after 25s
        let finished = dist < 0.12 || m.anim_frames > 60 * 25;
        if !finished {
            m.settled_since = None;
            return;
        }
        let since = *m.settled_since.get_or_insert(time);
        if time - since < hold {
            return;
        }
        m.settled_since = None;
        m.anim_frames = 0;

        match mode {
            Autoplay::Off => {}
            Autoplay::Loop => self.replay(),
            Autoplay::PingPong => {
                self.reverse = !self.reverse;
                self.replay();
            }
            Autoplay::Shuffle => self.shuffle_preset(device, queue),
        }
    }

    /// Keyboard shortcuts (transform mode only, and not while typing).
    pub(super) fn handle_shortcuts(
        &mut self,
        ctx: &egui::Context,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) {
        if !matches!(self.gui.mode, GuiMode::Transform)
            || ctx.wants_keyboard_input()
            || self.gui.configuring_generation.is_some()
            || self.gui.show_progress_modal.is_some()
            || self.gif_recorder.is_recording()
        {
            return;
        }
        let pressed = |k: Key| ctx.input(|i| i.key_pressed(k));

        if pressed(Key::Escape) {
            let m = &mut self.gui.menu;
            if m.show_help || m.show_tuning {
                m.show_help = false;
                m.show_tuning = false;
            } else {
                m.show_menu = !m.show_menu;
            }
        }
        if pressed(Key::Space) {
            self.gui.menu.show_menu = false;
            self.replay();
        }
        if pressed(Key::R) {
            self.reverse = !self.reverse;
            self.gui.animate = true;
            self.reset_sim(device, queue);
        }
        if pressed(Key::E) {
            self.explode();
        }
        if pressed(Key::S) {
            self.shuffle_preset(device, queue);
        }
        if pressed(Key::ArrowRight) {
            self.step_preset(device, queue, 1);
        }
        if pressed(Key::ArrowLeft) {
            self.step_preset(device, queue, -1);
        }
        if pressed(Key::T) {
            self.gui.menu.show_tuning = !self.gui.menu.show_tuning;
            self.gui.menu.show_menu = false;
        }
        if pressed(Key::H) || pressed(Key::F1) {
            self.gui.menu.show_help = !self.gui.menu.show_help;
            self.gui.menu.show_menu = false;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if pressed(Key::F11) {
            toggle_fullscreen(ctx);
        }
        let number_keys = [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
            Key::Num8,
        ];
        for (i, k) in number_keys.into_iter().enumerate() {
            if i < MOODS.len() && pressed(k) {
                self.set_mood(i);
            }
        }
    }

    // ---------- actions ----------

    fn replay(&mut self) {
        self.gui.animate = true;
        self.sim.prepare_play(&mut self.seeds, self.reverse);
    }

    fn explode(&mut self) {
        self.gui.animate = true;
        self.sim.explode(&mut self.seeds, self.size.0);
    }

    fn set_mood(&mut self, i: usize) {
        self.gui.tuning.sim = MOODS[i].params;
        self.gui.tuning.speed = MOODS[i].speed;
        self.replay();
    }

    fn random_index(&mut self, n: usize) -> usize {
        self.gui.menu.rng_counter += 1;
        let seed = (self.frame_count as u64)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(self.gui.menu.rng_counter);
        frand::Rand::with_seed(seed).gen_range(0..n as u64) as usize
    }

    fn shuffle_preset(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let n = self.gui.presets.len();
        if n == 0 {
            return;
        }
        let mut i = self.random_index(n);
        if n > 1 && i == self.gui.current_preset {
            i = (i + 1) % n;
        }
        self.load_preset(device, queue, i);
    }

    fn step_preset(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, delta: i32) {
        let n = self.gui.presets.len() as i32;
        if n == 0 {
            return;
        }
        let i = (self.gui.current_preset as i32 + delta).rem_euclid(n) as usize;
        self.load_preset(device, queue, i);
    }

    fn load_preset(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, i: usize) {
        let preset = self.gui.presets[i].clone();
        self.change_sim(device, queue, preset, i);
        self.gui.animate = true;
    }

    // ---------- windows ----------

    pub(super) fn menu_ui(&mut self, ctx: &egui::Context, device: &wgpu::Device, queue: &wgpu::Queue) {
        if !self.gui.menu.show_menu {
            return;
        }
        // dim the animation behind the menu
        let screen = ctx.screen_rect();
        ctx.layer_painter(LayerId::new(Order::Middle, Id::new("menu_dim")))
            .rect_filled(screen, 0.0, Color32::from_black_alpha(150));

        let btn = |ui: &mut egui::Ui, label: &str, hint: &str| {
            ui.add_sized([300.0, 44.0], Button::new(RichText::new(label).size(20.0)))
                .on_hover_text(hint)
                .clicked()
        };

        egui::Area::new(Id::new("main_menu"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_black_alpha(200))
                    .corner_radius(16.0)
                    .inner_margin(32.0)
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            let t = ui.input(|i| i.time) as f32;
                            let hue = (t * 0.05).fract();
                            let title_color: Color32 =
                                egui::ecolor::Hsva::new(hue, 0.55, 1.0, 1.0).into();
                            ui.label(RichText::new("samsara").size(72.0).strong().color(title_color));
                            ui.label(
                                RichText::new("revolutionary new technology that reincarnates any image as sam")
                                    .size(15.0)
                                    .weak(),
                            );
                            ui.add_space(24.0);

                            if btn(ui, "▶  watch the presets", "close the menu and replay") {
                                self.gui.menu.show_menu = false;
                                self.replay();
                            }
                            if btn(ui, "🖼  reincarnate an image", "pick any image and turn it into the face") {
                                self.gui.menu.show_menu = false;
                                self.begin_reincarnate();
                            }
                            #[cfg(not(target_arch = "wasm32"))]
                            if btn(ui, "✏  draw something", "draw, and watch it rearrange live") {
                                self.gui.menu.show_menu = false;
                                self.gui.mode = GuiMode::Draw;
                                self.init_canvas(device, queue);
                            }
                            if btn(ui, "🎲  surprise me", "random preset, random mood") {
                                let mood = self.random_index(MOODS.len());
                                self.gui.tuning.sim = MOODS[mood].params;
                                self.gui.tuning.speed = MOODS[mood].speed;
                                self.gui.menu.show_menu = false;
                                self.shuffle_preset(device, queue);
                            }
                            if btn(ui, "⚙  tuning & options", "speed, physics, moods, autoplay, defaults") {
                                self.gui.menu.show_menu = false;
                                self.gui.menu.show_tuning = true;
                            }
                            if btn(ui, "⌨  controls", "keyboard shortcuts") {
                                self.gui.menu.show_menu = false;
                                self.gui.menu.show_help = true;
                            }
                            #[cfg(not(target_arch = "wasm32"))]
                            if btn(ui, "✖  quit", "close samsara") {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }

                            ui.add_space(16.0);
                            let mood = self.gui.tuning.current_mood().unwrap_or("custom");
                            ui.label(
                                RichText::new(format!(
                                    "mood: {mood}   ·   esc: menu   ·   space: replay   ·   h: all controls"
                                ))
                                .size(13.0)
                                .weak(),
                            );
                        });
                    });
            });
    }

    pub(super) fn tuning_ui(&mut self, ctx: &egui::Context) {
        let mut open = self.gui.menu.show_tuning;
        Window::new("⚙ tuning")
            .open(&mut open)
            .resizable(false)
            .default_pos(ctx.screen_rect().right_top() + egui::vec2(-20.0, 60.0))
            .pivot(Align2::RIGHT_TOP)
            .show(ctx, |ui| {
                ui.set_max_width(360.0);
                let t = &mut self.gui.tuning;

                ui.heading("mood");
                let mut picked = None;
                ui.horizontal_wrapped(|ui| {
                    let current = t.current_mood();
                    for (i, m) in MOODS.iter().enumerate() {
                        if ui
                            .selectable_label(current == Some(m.name), m.name)
                            .on_hover_text(format!("{} (key {})", m.blurb, i + 1))
                            .clicked()
                        {
                            picked = Some(i);
                        }
                    }
                });

                ui.separator();
                ui.heading("motion");
                ui.add(Slider::new(&mut t.speed, 0.1..=4.0).text("speed"))
                    .on_hover_text("physics steps per frame. 1 = normal");
                ui.add(Slider::new(&mut t.sim.pull, 0.1..=4.0).text("pull strength"))
                    .on_hover_text("how hard each pixel is dragged toward its spot in the face");
                ui.add(Slider::new(&mut t.sim.damping, 0.80..=0.995).text("glide"))
                    .on_hover_text("how much speed pixels keep each step. higher = longer, floatier glides");
                ui.add(Slider::new(&mut t.sim.max_velocity, 1.0..=30.0).text("top speed"))
                    .on_hover_text("fastest a pixel may move per step");
                ui.add(Slider::new(&mut t.sim.personal_space, 0.3..=2.0).text("personal space"))
                    .on_hover_text("how far apart pixels try to stay while flying");
                ui.add(Slider::new(&mut t.sim.alignment, 0.0..=1.0).text("flocking"))
                    .on_hover_text("how much pixels copy their neighbours' direction. high = swarms");
                ui.add(Slider::new(&mut t.sim.chaos, 0.0..=2.0).text("chaos"))
                    .on_hover_text("random shove on every pixel, every step. the face will never sit still");

                let mut replay = false;
                let mut explode = false;
                ui.horizontal(|ui| {
                    replay = ui.button("▶ replay").on_hover_text("space").clicked();
                    explode = ui.button("explode").on_hover_text("e").clicked();
                    if ui.button("reset motion").clicked() {
                        t.sim = SimParams::default();
                        t.speed = 1.0;
                    }
                });

                ui.separator();
                ui.heading("playback");
                ui.label("when the face finishes forming:");
                ui.horizontal_wrapped(|ui| {
                    ui.radio_value(&mut t.autoplay, Autoplay::Off, "stop");
                    ui.radio_value(&mut t.autoplay, Autoplay::Loop, "loop");
                    ui.radio_value(&mut t.autoplay, Autoplay::PingPong, "ping-pong");
                    ui.radio_value(&mut t.autoplay, Autoplay::Shuffle, "shuffle presets");
                });
                ui.add_enabled(
                    t.autoplay != Autoplay::Off,
                    Slider::new(&mut t.hold_secs, 0.0..=10.0).text("hold the face (s)"),
                );

                ui.separator();
                ui.heading("new image defaults");
                ui.label(RichText::new("starting values for \"reincarnate new image\"").weak());
                ui.add(Slider::new(&mut t.new_resolution, 64..=256).text("resolution"))
                    .on_hover_text("cells per side. higher = more detail, slower");
                ui.add(Slider::new(&mut t.new_proximity, 0..=50).text("proximity importance"))
                    .on_hover_text("higher = pixels stay nearer home, more subtle result");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut t.new_algorithm, Algorithm::Genetic, "fast");
                    ui.radio_value(&mut t.new_algorithm, Algorithm::Optimal, "optimal");
                });

                ui.separator();
                ui.heading("app");
                ui.checkbox(&mut t.start_on_menu, "open on the main menu");
                ui.horizontal(|ui| {
                    #[cfg(not(target_arch = "wasm32"))]
                    if ui.button("fullscreen (f11)").clicked() {
                        toggle_fullscreen(ui.ctx());
                    }
                    if ui.button("reset all tuning").clicked() {
                        *t = Tuning::default();
                    }
                });

                if let Some(i) = picked {
                    self.set_mood(i);
                }
                if replay {
                    self.replay();
                }
                if explode {
                    self.explode();
                }
            });
        self.gui.menu.show_tuning = open;
    }

    pub(super) fn help_ui(&mut self, ctx: &egui::Context) {
        let mut open = self.gui.menu.show_help;
        Window::new("⌨ controls")
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::Grid::new("shortcuts").striped(true).spacing([24.0, 6.0]).show(ui, |ui| {
                    for (key, what) in SHORTCUTS {
                        ui.label(RichText::new(*key).monospace().strong());
                        ui.label(*what);
                        ui.end_row();
                    }
                });
                ui.add_space(8.0);
                ui.label(RichText::new("moods: ").weak());
                for (i, m) in MOODS.iter().enumerate() {
                    ui.label(format!("{}  {} — {}", i + 1, m.name, m.blurb));
                }
                ui.add_space(8.0);
                ui.label(RichText::new("in drawing mode, 1–9 pick colours instead").weak());
            });
        self.gui.menu.show_help = open;
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn toggle_fullscreen(ctx: &egui::Context) {
    let fs = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!fs));
}
