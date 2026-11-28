mod viewport;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use electrocad_simulation::{demonstration_model, run_until, Material, SimulationModel, StopEvent};
use electrocad_units::Seconds;
use gpui::{
    div, gpu_canvas, prelude::*, px, rgb, size, AnyElement, App, Bounds, Context, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Render, ScrollDelta,
    ScrollWheelEvent, Window, WindowBounds, WindowOptions,
};

const BG: u32 = 0x0d1118;
const PANEL: u32 = 0x141a23;
const PANEL_ALT: u32 = 0x1b2330;
const BORDER: u32 = 0x283443;
const TEXT: u32 = 0xe8edf4;
const BODY: u32 = 0xc0c9d6;
const MUTED: u32 = 0x8794a5;
const DIM: u32 = 0x667487;
const ACCENT: u32 = 0x62d6d0;
const GOLD: u32 = 0xf3c969;
const BLUE: u32 = 0x55b9ea;
const ORANGE: u32 = 0xf0a365;
const PURPLE: u32 = 0xa895ee;
const GOOD: u32 = 0x76d7a5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Battery,
    Outbound,
    Return,
    Load,
}

impl Part {
    const ALL: [Self; 4] = [Self::Battery, Self::Outbound, Self::Return, Self::Load];

    fn title(self) -> &'static str {
        match self {
            Self::Battery => "Battery",
            Self::Outbound => "Outbound wire",
            Self::Return => "Return wire",
            Self::Load => "Load",
        }
    }

    fn subtitle(self, model: Option<&SimulationModel>) -> String {
        let Some(config) = model.map(SimulationModel::config) else {
            return "Unavailable".to_owned();
        };
        match self {
            Self::Battery => format!(
                "{:.0} V · {:.0} Ah",
                config.battery.nominal_voltage.get(),
                config.battery.capacity.get()
            ),
            Self::Outbound | Self::Return => {
                let index = if self == Self::Outbound { 0 } else { 1 };
                let wire = config.conductors[index];
                let material = match wire.material {
                    Material::Copper => "Cu",
                    Material::Aluminum => "Al",
                };
                format!("{material} · AWG {} · {:.2} m", wire.awg, wire.length.get())
            }
            Self::Load => format!("{:.2} Ω resistive", config.load_resistance.get()),
        }
    }

    fn color(self) -> u32 {
        match self {
            Self::Battery => GOLD,
            Self::Outbound => BLUE,
            Self::Return => ORANGE,
            Self::Load => PURPLE,
        }
    }
}

#[derive(Clone, Debug)]
struct ResultSnapshot {
    time_s: f64,
    soc: f64,
    current_a: f64,
    terminal_v: f64,
    load_v: f64,
    wire_temp_c: f64,
    residual_j: f64,
    stop: Option<StopEvent>,
}

struct Workbench {
    model: Option<SimulationModel>,
    model_error: Option<String>,
    selected: Rc<Cell<Part>>,
    camera: Rc<Cell<viewport::CameraState>>,
    last_pointer: Option<(f32, f32)>,
    viewport_scene: viewport::SharedViewport,
    viewport_error: Arc<std::sync::Mutex<Option<String>>>,
    running: bool,
    status: String,
    result: Option<ResultSnapshot>,
}

impl Workbench {
    fn new() -> Self {
        match demonstration_model() {
            Ok(model) => Self {
                model: Some(model),
                model_error: None,
                selected: Rc::new(Cell::new(Part::Battery)),
                camera: Rc::new(Cell::new(viewport::CameraState::default())),
                last_pointer: None,
                viewport_scene: viewport::shared(),
                viewport_error: Arc::new(std::sync::Mutex::new(None)),
                running: false,
                status: "Ready · 1 s fixed steps · 1 h run".to_owned(),
                result: None,
            },
            Err(error) => Self {
                model: None,
                model_error: Some(error.to_string()),
                selected: Rc::new(Cell::new(Part::Battery)),
                camera: Rc::new(Cell::new(viewport::CameraState::default())),
                last_pointer: None,
                viewport_scene: viewport::shared(),
                viewport_error: Arc::new(std::sync::Mutex::new(None)),
                running: false,
                status: "Example model could not be created".to_owned(),
                result: None,
            },
        }
    }

    fn run_one_hour(&mut self, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        let Some(model) = self.model.clone() else {
            self.status = self
                .model_error
                .clone()
                .unwrap_or_else(|| "No valid model".to_owned());
            cx.notify();
            return;
        };

        self.running = true;
        self.result = None;
        self.status = "Running · solver time is independent of the viewport".to_owned();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let initial = model.initial_state();
                    run_until(
                        &model,
                        initial,
                        Seconds::new(3_600.0).expect("finite one-hour duration"),
                        Seconds::new(1.0).expect("finite one-second maximum step"),
                    )
                })
                .await;

            let _ = this.update(cx, |view, cx| {
                view.running = false;
                match result {
                    Ok(summary) => {
                        let final_state = &summary.final_state;
                        let last = summary.reports.last();
                        let residual = final_state.energy().residual();
                        match (last, residual) {
                            (Some(report), Ok(residual)) => {
                                view.result = Some(ResultSnapshot {
                                    time_s: final_state.time().get(),
                                    soc: final_state.state_of_charge(),
                                    current_a: report.current.get(),
                                    terminal_v: report.battery_terminal_voltage.get(),
                                    load_v: report.load_voltage.get(),
                                    wire_temp_c: final_state.wire_temperatures()[0].get(),
                                    residual_j: residual.get(),
                                    stop: final_state.stop_event().copied(),
                                });
                                view.status = if let Some(event) = final_state.stop_event() {
                                    format!("Stopped · {event}")
                                } else {
                                    "Complete".to_owned()
                                };
                            }
                            _ => view.status = "Run produced no result samples".to_owned(),
                        }
                    }
                    Err(error) => {
                        view.status = format!("Simulation error · {error}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for Workbench {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scene = self.viewport_scene.clone();
        let viewport_error = self.viewport_error.clone();
        let camera = self.camera.clone();

        let tree_rows = Part::ALL.into_iter().map(|part| {
            tree_row(
                cx,
                part,
                self.selected.get() == part,
                self.selected.clone(),
                self.model.as_ref(),
            )
        });

        let left = div()
            .w(px(226.0))
            .flex_none()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .bg(rgb(PANEL))
            .border_1()
            .border_color(rgb(BORDER))
            .rounded_md()
            .child(section_label("Project"))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(TEXT))
                    .child("48 V discharge bench"),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child("4 physical entities"),
            )
            .child(separator())
            .child(section_label("Hierarchy"))
            .children(tree_rows)
            .child(div().flex_1())
            .child(
                div()
                    .p_2()
                    .bg(rgb(0x19251f))
                    .border_1()
                    .border_color(rgb(0x2e5641))
                    .rounded_md()
                    .text_xs()
                    .text_color(rgb(GOOD))
                    .child("Closed series loop"),
            );

        let center = viewport_panel(cx, scene, viewport_error, self.selected.clone(), camera);

        let right = inspector_panel(
            self.selected.get(),
            self.model.as_ref(),
            self.model_error.as_deref(),
        );

        let header = header_bar();
        let sim_bar = simulation_bar(
            cx,
            self.running,
            &self.status,
            self.result.as_ref(),
            self.model_error.as_deref(),
        );

        let work_area = div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_row()
            .gap_2()
            .px(px(10.0))
            .pb(px(10.0))
            .child(left)
            .child(center)
            .child(right);

        let fidelity = div()
            .px_2()
            .py_1()
            .bg(rgb(0x2c2631))
            .border_1()
            .border_color(rgb(0x4a3b55))
            .rounded_md()
            .text_xs()
            .text_color(rgb(0xe4c5ef))
            .child("REDUCED-ORDER · SOURCE-BACKED MATERIAL PROFILES · APPROXIMATE");

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(BG))
            .child(header)
            .child(work_area)
            .child(fidelity)
            .child(sim_bar)
    }
}

fn main() {
    if std::env::args().any(|arg| arg == "--help" || arg == "-h") {
        println!(
            "ElectroCAD workbench prototype\n\nRuns the built-in lumped battery, two-wire, and resistor example.\nThe schematic preview is design-only and is not to scale."
        );
        return;
    }
    let app = gpui::application();
    app.run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1440.0), px(900.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(|_| Workbench::new()),
        )
        .expect("ElectroCAD workbench window opens");
        cx.activate(true);
    });
}

fn header_bar() -> AnyElement {
    div()
        .h(px(56.0))
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .px(px(16.0))
        .bg(rgb(0x10151d))
        .border_b_1()
        .border_color(rgb(BORDER))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(div().text_lg().text_color(rgb(ACCENT)).child("ElectroCAD"))
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(TEXT))
                        .child("48 V discharge bench"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(MUTED))
                        .child("● demo project · not saved"),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(MUTED))
                        .child("SIMULATION TIME"),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(TEXT))
                        .child("independent of rendering"),
                ),
        )
        .into_any_element()
}

fn tree_row(
    cx: &mut Context<Workbench>,
    part: Part,
    selected: bool,
    selected_part: Rc<Cell<Part>>,
    model: Option<&SimulationModel>,
) -> AnyElement {
    let background = if selected { PANEL_ALT } else { PANEL };
    div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .p_2()
        .bg(rgb(background))
        .rounded_md()
        .border_1()
        .border_color(rgb(if selected { ACCENT } else { PANEL }))
        .id(part.title())
        .on_click(cx.listener(move |_, _, _, cx| {
            selected_part.set(part);
            cx.notify();
        }))
        .child(
            div()
                .w(px(8.0))
                .h(px(8.0))
                .rounded_full()
                .bg(rgb(part.color())),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .child(div().text_sm().text_color(rgb(TEXT)).child(part.title()))
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(MUTED))
                        .child(part.subtitle(model)),
                ),
        )
        .child(div().text_xs().text_color(rgb(DIM)).child("›"))
        .into_any_element()
}

fn inspector_panel(
    selected: Part,
    model: Option<&SimulationModel>,
    error: Option<&str>,
) -> AnyElement {
    let Some(model) = model else {
        return side_panel(
            "Inspector",
            div()
                .text_xs()
                .text_color(rgb(ORANGE))
                .child(error.unwrap_or("Model unavailable").to_owned())
                .into_any_element(),
        );
    };
    let config = model.config();
    let values = match selected {
        Part::Battery => vec![
            (
                "Open-circuit voltage",
                format!("{} V", config.battery.nominal_voltage.get()),
            ),
            ("Capacity", format!("{} Ah", config.battery.capacity.get())),
            (
                "Internal resistance",
                format!("{} Ω", config.battery.internal_resistance.get()),
            ),
            (
                "Voltage cutoff",
                format!("{} V", config.battery.cutoff_voltage.get()),
            ),
            (
                "SOC cutoff",
                format!("{:.0}%", config.battery.cutoff_soc * 100.0),
            ),
        ],
        Part::Outbound | Part::Return => {
            let index = if selected == Part::Outbound { 0 } else { 1 };
            let wire = config.conductors[index];
            let profile = wire.material.profile();
            let area = wire.cross_section_area().map(|area| area.get() * 1.0e6);
            vec![
                ("Material profile", material_name(wire.material).to_owned()),
                ("Conductor size", format!("AWG {}", wire.awg)),
                ("Length", format!("{} m", wire.length.get())),
                (
                    "Profile range",
                    format!(
                        "{:.0}–{:.0} °C",
                        profile.valid_temperature_min_c, profile.valid_temperature_max_c
                    ),
                ),
                (
                    "Bare area",
                    area.map_or_else(|_| "invalid".to_owned(), |area| format!("{area:.3} mm²")),
                ),
                (
                    "Ambient",
                    format!("{} °C", config.ambient_temperature.get()),
                ),
                (
                    "Convection",
                    format!("{} W/(m²·K)", config.convection_coefficient.get()),
                ),
            ]
        }
        Part::Load => vec![
            ("Load type", "Resistive".to_owned()),
            ("Resistance", format!("{} Ω", config.load_resistance.get())),
        ],
    };
    let property_rows = values
        .into_iter()
        .map(|(label, value)| property_row(label, value));

    let selected_title = selected.title();
    let header = div()
        .flex()
        .flex_col()
        .gap_1()
        .child(section_label("Selection"))
        .child(
            div()
                .text_base()
                .text_color(rgb(TEXT))
                .child(selected_title),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(MUTED))
                .child("Read-only prototype inspector"),
        );

    let mut content = div()
        .flex()
        .flex_col()
        .gap_3()
        .child(header)
        .child(separator())
        .child(section_label("Parameters"));
    for row in property_rows {
        content = content.child(row);
    }
    content = content
        .child(separator())
        .child(section_label("Model assumptions"))
        .child(
            div()
                .text_xs()
                .text_color(rgb(BODY))
                .child("Flat battery OCV; no battery thermal state. Wire heat uses a lumped node with fixed-ambient convection."),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(ORANGE))
                .child("Material profiles are source-backed but approximate; generic profiles do not represent a certified conductor lot."),
        );

    side_panel("Properties", content.into_any_element())
}

fn side_panel(title: &'static str, content: AnyElement) -> AnyElement {
    div()
        .w(px(282.0))
        .flex_none()
        .flex()
        .flex_col()
        .gap_3()
        .p_3()
        .bg(rgb(PANEL))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded_md()
        .child(
            div()
                .text_xs()
                .text_color(rgb(MUTED))
                .child(title.to_uppercase()),
        )
        .child(content)
        .into_any_element()
}

fn property_row(label: &'static str, value: String) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .justify_between()
        .gap_2()
        .child(div().text_xs().text_color(rgb(MUTED)).child(label))
        .child(div().text_xs().text_color(rgb(TEXT)).child(value))
        .into_any_element()
}

fn viewport_panel(
    cx: &mut Context<Workbench>,
    scene: viewport::SharedViewport,
    viewport_error: Arc<std::sync::Mutex<Option<String>>>,
    selected: Rc<Cell<Part>>,
    camera: Rc<Cell<viewport::CameraState>>,
) -> AnyElement {
    let error_slot = viewport_error.clone();
    let scene_slot = scene.clone();
    let selected_for_draw = selected.clone();
    let camera_for_draw = camera.clone();
    let canvas = gpu_canvas(move |gpu| {
        let bounds = gpu.bounds();
        let scale = gpu.scale_factor();
        let width = (bounds.size.width.0 * scale).round().max(1.0) as u32;
        let height = (bounds.size.height.0 * scale).round().max(1.0) as u32;
        let mut slot = scene_slot.borrow_mut();
        if slot.is_none() {
            match viewport::Viewport::new(gpu, width, height) {
                Ok(viewport) => *slot = Some(viewport),
                Err(error) => {
                    *error_slot.lock().unwrap() = Some(format!("{error:#}"));
                    return;
                }
            }
        }
        if let Some(viewport) = slot.as_mut() {
            if let Err(error) = viewport.draw(
                gpu,
                width,
                height,
                selected_for_draw.get(),
                camera_for_draw.get(),
            ) {
                *error_slot.lock().unwrap() = Some(format!("{error:#}"));
            }
        }
    })
    .size_full();

    let camera_for_drag = camera.clone();
    let camera_for_zoom = camera.clone();
    let camera_for_reset = camera.clone();
    let viewport = div()
        .relative()
        .flex_1()
        .min_w(px(420.0))
        .min_h(px(300.0))
        .overflow_hidden()
        .bg(rgb(0x0b121a))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded_md()
        .child(canvas)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, event: &MouseDownEvent, _, _| {
                this.last_pointer = Some((event.position.x.0, event.position.y.0));
            }),
        )
        .on_mouse_down(
            MouseButton::Middle,
            cx.listener(|this, event: &MouseDownEvent, _, _| {
                this.last_pointer = Some((event.position.x.0, event.position.y.0));
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(|this, event: &MouseDownEvent, _, _| {
                this.last_pointer = Some((event.position.x.0, event.position.y.0));
            }),
        )
        .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
            let position = (event.position.x.0, event.position.y.0);
            let Some(button) = event.pressed_button else {
                this.last_pointer = None;
                return;
            };
            if let Some((last_x, last_y)) = this.last_pointer {
                let delta_x = position.0 - last_x;
                let delta_y = position.1 - last_y;
                let mut view_camera = camera_for_drag.get();
                match button {
                    MouseButton::Left => view_camera.orbit(delta_x, delta_y),
                    MouseButton::Middle | MouseButton::Right => view_camera.pan(delta_x, delta_y),
                    MouseButton::Navigate(_) => {}
                }
                camera_for_drag.set(view_camera);
                cx.notify();
            }
            this.last_pointer = Some(position);
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _: &MouseUpEvent, _, _| {
                this.last_pointer = None;
            }),
        )
        .on_mouse_up(
            MouseButton::Middle,
            cx.listener(|this, _: &MouseUpEvent, _, _| {
                this.last_pointer = None;
            }),
        )
        .on_mouse_up(
            MouseButton::Right,
            cx.listener(|this, _: &MouseUpEvent, _, _| {
                this.last_pointer = None;
            }),
        )
        .on_scroll_wheel(cx.listener(move |_, event: &ScrollWheelEvent, _, cx| {
            let delta_y = match event.delta {
                ScrollDelta::Lines(delta) => delta.y,
                ScrollDelta::Pixels(delta) => delta.y.0 / 40.0,
            };
            let mut view_camera = camera_for_zoom.get();
            view_camera.zoom(delta_y);
            camera_for_zoom.set(view_camera);
            cx.notify();
        }));

    let error = viewport_error.lock().unwrap().clone().map(|message| {
        div()
            .absolute()
            .left(px(16.0))
            .right(px(16.0))
            .bottom(px(16.0))
            .p_3()
            .bg(rgb(0x35241f))
            .border_1()
            .border_color(rgb(0x744532))
            .rounded_md()
            .text_xs()
            .text_color(rgb(ORANGE))
            .child(format!("Viewport unavailable: {message}"))
            .into_any_element()
    });

    let viewport = viewport
        .child(
            div()
                .absolute()
                .top(px(12.0))
                .left(px(12.0))
                .px_2()
                .py_1()
                .bg(rgb(0x17202a))
                .border_1()
                .border_color(rgb(BORDER))
                .rounded_md()
                .text_xs()
                .text_color(rgb(ACCENT))
                .child("3D LAYOUT PREVIEW · NOT TO SCALE · NO FIELD DATA"),
        )
        .child(
            div()
                .absolute()
                .bottom(px(12.0))
                .left(px(12.0))
                .px_2()
                .py_1()
                .bg(rgb(0x17202a))
                .border_1()
                .border_color(rgb(BORDER))
                .rounded_md()
                .text_xs()
                .text_color(rgb(MUTED))
                .child("Left drag: orbit · middle/right drag: pan · wheel: zoom"),
        )
        .child(
            div()
                .absolute()
                .top(px(12.0))
                .right(px(12.0))
                .px_2()
                .py_1()
                .bg(rgb(0x17202a))
                .border_1()
                .border_color(rgb(BORDER))
                .rounded_md()
                .text_xs()
                .text_color(rgb(ACCENT))
                .id("reset-camera")
                .on_click(cx.listener(move |_, _, _, cx| {
                    camera_for_reset.set(viewport::CameraState::default());
                    cx.notify();
                }))
                .child("Reset view"),
        )
        .children(error);

    div()
        .flex_1()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .h(px(34.0))
                .flex_none()
                .flex()
                .items_center()
                .justify_between()
                .px_2()
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(TEXT))
                        .child("Circuit layout"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(MUTED))
                        .child("Illustrative scene · direct wgpu"),
                ),
        )
        .child(viewport)
        .into_any_element()
}

fn simulation_bar(
    cx: &mut Context<Workbench>,
    running: bool,
    status: &str,
    result: Option<&ResultSnapshot>,
    model_error: Option<&str>,
) -> AnyElement {
    let run_label = if running { "Running…" } else { "Run 1 hour" };
    let run_disabled = running || model_error.is_some();
    let run_button = div()
        .px_3()
        .py_2()
        .rounded_md()
        .border_1()
        .border_color(rgb(if run_disabled { BORDER } else { ACCENT }))
        .bg(rgb(if run_disabled { PANEL_ALT } else { 0x163038 }))
        .text_sm()
        .text_color(rgb(if run_disabled { MUTED } else { ACCENT }))
        .id("run-one-hour")
        .on_click(cx.listener(move |this, _, _, cx| {
            if !run_disabled {
                this.run_one_hour(cx);
            }
        }))
        .child(run_label);

    let metrics = result.map_or_else(
        || {
            vec![
                ("CURRENT", "— A".to_owned()),
                ("TERMINAL", "— V".to_owned()),
                ("STATE OF CHARGE", "— %".to_owned()),
                ("WIRE TEMP", "— °C".to_owned()),
                ("ENERGY RESIDUAL", "— J".to_owned()),
            ]
        },
        |result| {
            vec![
                ("CURRENT", format!("{:.3} A", result.current_a)),
                ("TERMINAL", format!("{:.3} V", result.terminal_v)),
                ("STATE OF CHARGE", format!("{:.2}%", result.soc * 100.0)),
                ("WIRE TEMP", format!("{:.2} °C", result.wire_temp_c)),
                ("ENERGY RESIDUAL", format!("{:.3e} J", result.residual_j)),
            ]
        },
    );

    let metric_tiles = metrics.into_iter().map(|(label, value)| {
        div()
            .flex_1()
            .min_w(px(94.0))
            .flex()
            .flex_col()
            .gap_1()
            .px_2()
            .py_1()
            .bg(rgb(PANEL_ALT))
            .rounded_md()
            .child(div().text_xs().text_color(rgb(MUTED)).child(label))
            .child(div().text_sm().text_color(rgb(TEXT)).child(value))
            .into_any_element()
    });

    let run_info = match result {
        Some(result) => match result.stop {
            Some(event) => format!("Stopped · {event} · {:.0} s", result.time_s),
            None => format!(
                "Complete · {:.0} s · load {:.2} V",
                result.time_s, result.load_v
            ),
        },
        None => status.to_owned(),
    };

    div()
        .h(px(144.0))
        .flex_none()
        .flex()
        .flex_col()
        .gap_2()
        .px(px(12.0))
        .pt(px(8.0))
        .pb(px(12.0))
        .bg(rgb(0x10151d))
        .border_t_1()
        .border_color(rgb(BORDER))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .child(section_label("Simulation"))
                        .child(run_button)
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(if running { GOLD } else { MUTED }))
                                .child(run_info),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(MUTED))
                        .child("1 s max step · stores: battery + wires · load/internal heat out"),
                ),
        )
        .child(div().flex().flex_row().gap_2().children(metric_tiles))
        .into_any_element()
}

fn section_label(label: &'static str) -> AnyElement {
    div()
        .text_xs()
        .text_color(rgb(DIM))
        .child(label.to_uppercase())
        .into_any_element()
}

fn separator() -> AnyElement {
    div()
        .w_full()
        .h(px(1.0))
        .flex_none()
        .bg(rgb(BORDER))
        .into_any_element()
}

fn material_name(material: Material) -> &'static str {
    material.display_name()
}
