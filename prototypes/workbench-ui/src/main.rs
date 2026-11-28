mod viewport;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use electrocad_simulation::{demonstration_model, run_until, Material, SimulationModel, StopEvent};
use electrocad_units::Seconds;
use gpui::{
    canvas, div, gpu_canvas, point, prelude::*, px, rgb, size, AnyElement, App, Bounds, Context,
    FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Path, Pixels, Render, ScrollDelta, ScrollHandle,
    ScrollWheelEvent, StatefulInteractiveElement, Window, WindowBounds, WindowOptions,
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
const MIN_SUPPORTED_WINDOW_WIDTH: f32 = 1_000.0;
const MIN_SUPPORTED_WINDOW_HEIGHT: f32 = 700.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Battery,
    Outbound,
    Return,
    Load,
}

impl Part {
    const ALL: [Self; 4] = [Self::Battery, Self::Outbound, Self::Return, Self::Load];

    fn index(self) -> usize {
        match self {
            Self::Battery => 0,
            Self::Outbound => 1,
            Self::Return => 2,
            Self::Load => 3,
        }
    }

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

struct ViewportOptions {
    fit_focus: FocusHandle,
    reset_focus: FocusHandle,
    gizmo_focus: [FocusHandle; 6],
    min_width: f32,
    compact: bool,
}

struct SimulationBarLayout {
    compact: bool,
    dense: bool,
}

struct Workbench {
    model: Option<SimulationModel>,
    model_error: Option<String>,
    selected: Rc<Cell<Part>>,
    camera: Rc<Cell<viewport::CameraState>>,
    last_pointer: Option<(f32, f32)>,
    viewport_scene: viewport::SharedViewport,
    viewport_error: Arc<std::sync::Mutex<Option<String>>>,
    observed_viewport_error: Option<String>,
    root_focus: FocusHandle,
    hierarchy_focus: [FocusHandle; 4],
    hierarchy_scroll: ScrollHandle,
    inspector_scroll: ScrollHandle,
    fit_focus: FocusHandle,
    reset_focus: FocusHandle,
    gizmo_focus: [FocusHandle; 6],
    run_focus: FocusHandle,
    running: bool,
    run_id: u64,
    status: String,
    result: Option<ResultSnapshot>,
}

impl Workbench {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let model_result = demonstration_model();
        let workbench = match model_result {
            Ok(model) => Self {
                model: Some(model),
                model_error: None,
                selected: Rc::new(Cell::new(Part::Battery)),
                camera: Rc::new(Cell::new(viewport::CameraState::default())),
                last_pointer: None,
                viewport_scene: viewport::shared(),
                viewport_error: Arc::new(std::sync::Mutex::new(None)),
                observed_viewport_error: None,
                root_focus: cx.focus_handle(),
                hierarchy_focus: std::array::from_fn(|index| {
                    cx.focus_handle()
                        .tab_index(index as isize + 1)
                        .tab_stop(true)
                }),
                hierarchy_scroll: ScrollHandle::new(),
                inspector_scroll: ScrollHandle::new(),
                fit_focus: cx.focus_handle().tab_index(5).tab_stop(true),
                reset_focus: cx.focus_handle().tab_index(6).tab_stop(true),
                gizmo_focus: std::array::from_fn(|index| {
                    cx.focus_handle()
                        .tab_index(index as isize + 7)
                        .tab_stop(true)
                }),
                run_focus: cx.focus_handle().tab_index(13).tab_stop(true),
                running: false,
                run_id: 0,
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
                observed_viewport_error: None,
                root_focus: cx.focus_handle(),
                hierarchy_focus: std::array::from_fn(|index| {
                    cx.focus_handle()
                        .tab_index(index as isize + 1)
                        .tab_stop(true)
                }),
                hierarchy_scroll: ScrollHandle::new(),
                inspector_scroll: ScrollHandle::new(),
                fit_focus: cx.focus_handle().tab_index(5).tab_stop(true),
                reset_focus: cx.focus_handle().tab_index(6).tab_stop(true),
                gizmo_focus: std::array::from_fn(|index| {
                    cx.focus_handle()
                        .tab_index(index as isize + 7)
                        .tab_stop(true)
                }),
                run_focus: cx.focus_handle().tab_index(13).tab_stop(true),
                running: false,
                run_id: 0,
                status: "Example model could not be created".to_owned(),
                result: None,
            },
        };

        // gpu_canvas's draw callback has no GPUI entity context. Poll its tiny
        // error slot and notify only when the visible error state changes.
        let monitor = cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(100))
                .await;
            let result = this.update(cx, |view, cx| {
                let current = view.viewport_error.lock().unwrap().clone();
                if current != view.observed_viewport_error {
                    view.observed_viewport_error = current;
                    cx.notify();
                }
            });
            if result.is_err() {
                break;
            }
        });
        monitor.detach();

        window.focus(&workbench.hierarchy_focus[0], cx);
        workbench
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
        self.run_id = self.run_id.saturating_add(1);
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let window_width = window.bounds().size.width.0;
        let window_height = window.bounds().size.height.0;
        let compact = window_width < 1_180.0;
        let left_width = if compact { 164.0 } else { 226.0 };
        let right_width = if compact { 210.0 } else { 282.0 };
        let viewport_min_width = if compact { 220.0 } else { 260.0 };
        let dense = window_width < 1_080.0 || window_height < 700.0;
        let scene = self.viewport_scene.clone();
        let viewport_error = self.viewport_error.clone();
        let camera = self.camera.clone();
        let hierarchy_focus = self.hierarchy_focus.clone();

        let tree_rows: Vec<_> = Part::ALL
            .into_iter()
            .map(|part| {
                tree_row(
                    cx,
                    part,
                    self.selected.get() == part,
                    self.selected.clone(),
                    self.model.as_ref(),
                    hierarchy_focus[part.index()].clone(),
                    hierarchy_focus.clone(),
                )
            })
            .collect();

        let left = div()
            .w(px(left_width))
            .flex_none()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .id("hierarchy-scroll")
            .overflow_y_scroll()
            .track_scroll(&self.hierarchy_scroll)
            .on_scroll_wheel(cx.listener(|_, _, _, cx| cx.stop_propagation()))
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
            .child(
                div()
                    .id("physical-hierarchy")
                    .role(gpui::accesskit::Role::Tree)
                    .aria_label("Physical component hierarchy")
                    .children(tree_rows),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(DIM))
                    .child("Tab · ↑/↓ · Enter/Space"),
            )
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

        let center = viewport_panel(
            cx,
            scene,
            viewport_error,
            self.selected.clone(),
            camera,
            ViewportOptions {
                fit_focus: self.fit_focus.clone(),
                reset_focus: self.reset_focus.clone(),
                gizmo_focus: self.gizmo_focus.clone(),
                min_width: viewport_min_width,
                compact,
            },
        );

        let right = inspector_panel(
            cx,
            self.selected.get(),
            self.model.as_ref(),
            self.model_error.as_deref(),
            right_width,
            &self.inspector_scroll,
        );

        let header = header_bar(self.run_id, compact);
        let sim_bar = simulation_bar(
            cx,
            self.running,
            &self.status,
            self.result.as_ref(),
            self.model_error.as_deref(),
            self.run_focus.clone(),
            SimulationBarLayout { compact, dense },
        );

        let work_area = div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_row()
            .gap(px(if compact { 6.0 } else { 8.0 }))
            .px(px(if compact { 6.0 } else { 10.0 }))
            .pb(px(if compact { 6.0 } else { 10.0 }))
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
            .id("electrocad-workbench")
            .track_focus(&self.root_focus)
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "tab" && !window.default_prevented() {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    window.prevent_default();
                }
            }))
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
                window_min_size: Some(size(
                    px(MIN_SUPPORTED_WINDOW_WIDTH),
                    px(MIN_SUPPORTED_WINDOW_HEIGHT),
                )),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| Workbench::new(window, cx)),
        )
        .expect("ElectroCAD workbench window opens");
        cx.activate(true);
    });
}

fn header_bar(run_id: u64, compact: bool) -> AnyElement {
    let run_identity = if run_id == 0 {
        "RUN #—".to_owned()
    } else {
        format!("RUN #{run_id}")
    };
    let title = if compact {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(div().text_lg().text_color(rgb(ACCENT)).child("ElectroCAD"))
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(GOLD))
                    .child("READ-ONLY DEMO"),
            )
            .child(div().text_xs().text_color(rgb(MUTED)).child(run_identity))
    } else {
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
                    .text_color(rgb(GOLD))
                    .child("READ-ONLY DEMO · NO PROJECT FILE"),
            )
            .child(div().text_xs().text_color(rgb(MUTED)).child(run_identity))
    };
    let simulation_time = if compact {
        div()
            .text_xs()
            .text_color(rgb(MUTED))
            .child("Physics time independent of rendering")
    } else {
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
            )
    };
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
        .child(title)
        .child(simulation_time)
        .into_any_element()
}

// Focused elements with `on_click` use GPUI's synthesized Enter/Space click.
// Keydown handlers below deliberately process navigation keys only so an
// activation does not run once on keydown and again on synthesized click.
fn tree_row(
    cx: &mut Context<Workbench>,
    part: Part,
    selected: bool,
    selected_part: Rc<Cell<Part>>,
    model: Option<&SimulationModel>,
    focus: FocusHandle,
    sibling_focus: [FocusHandle; 4],
) -> AnyElement {
    let background = if selected { PANEL_ALT } else { PANEL };
    let selected_for_click = selected_part.clone();
    let selected_for_key = selected_part;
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
        .tab_index(part.index() as isize + 1)
        .track_focus(&focus)
        .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
        .role(gpui::accesskit::Role::TreeItem)
        .aria_selected(selected)
        .aria_label(format!("{}: {}", part.title(), part.subtitle(model)))
        .aria_description("Use Enter or Space to select. Up and Down move between hierarchy items.")
        .on_click(cx.listener(move |_, _, _, cx| {
            selected_for_click.set(part);
            cx.notify();
        }))
        .on_key_down(cx.listener(move |_, event: &KeyDownEvent, window, cx| {
            let key = event.keystroke.key.as_str();
            match key {
                "tab" => {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    window.prevent_default();
                }
                "up" | "arrowup" | "down" | "arrowdown" => {
                    let offset = if key == "up" || key == "arrowup" {
                        3
                    } else {
                        1
                    };
                    let next = (part.index() + offset) % Part::ALL.len();
                    selected_for_key.set(Part::ALL[next]);
                    window.focus(&sibling_focus[next], cx);
                    cx.notify();
                }
                _ => {}
            }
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
    cx: &mut Context<Workbench>,
    selected: Part,
    model: Option<&SimulationModel>,
    error: Option<&str>,
    width: f32,
    scroll_handle: &ScrollHandle,
) -> AnyElement {
    let Some(model) = model else {
        return side_panel(
            cx,
            "Inspector",
            div()
                .text_xs()
                .text_color(rgb(ORANGE))
                .child(error.unwrap_or("Model unavailable").to_owned())
                .into_any_element(),
            width,
            scroll_handle,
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

    side_panel(
        cx,
        "Properties",
        content.into_any_element(),
        width,
        scroll_handle,
    )
}

fn side_panel(
    cx: &mut Context<Workbench>,
    title: &'static str,
    content: AnyElement,
    width: f32,
    scroll_handle: &ScrollHandle,
) -> AnyElement {
    div()
        .w(px(width))
        .min_w(px(0.0))
        .min_h(px(0.0))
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
        .child(
            div()
                .flex_1()
                .min_h(px(0.0))
                .id("inspector-scroll")
                .overflow_y_scroll()
                .track_scroll(scroll_handle)
                .on_scroll_wheel(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                .child(content),
        )
        .into_any_element()
}

fn property_row(label: &'static str, value: String) -> AnyElement {
    div()
        .flex()
        .w_full()
        .min_w(px(0.0))
        .flex_col()
        .gap_1()
        .child(div().text_xs().text_color(rgb(MUTED)).child(label))
        .child(
            div()
                .w_full()
                .min_w(px(0.0))
                .text_sm()
                .text_color(rgb(TEXT))
                .child(value),
        )
        .into_any_element()
}

fn viewport_panel(
    cx: &mut Context<Workbench>,
    scene: viewport::SharedViewport,
    viewport_error: Arc<std::sync::Mutex<Option<String>>>,
    selected: Rc<Cell<Part>>,
    camera: Rc<Cell<viewport::CameraState>>,
    options: ViewportOptions,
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
            } else {
                *error_slot.lock().unwrap() = None;
            }
        }
    })
    .size_full();

    let camera_for_drag = camera.clone();
    let camera_for_zoom = camera.clone();
    let camera_for_reset = camera.clone();
    let camera_for_fit = camera.clone();
    let camera_for_gizmo = camera.clone();
    let viewport = div()
        .relative()
        .flex_1()
        .min_w(px(options.min_width))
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
                .child(if options.compact {
                    "3D PREVIEW · NOT TO SCALE"
                } else {
                    "3D LAYOUT PREVIEW · NOT TO SCALE · NO FIELD DATA"
                }),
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
                .child(if options.compact {
                    "Orbit · pan · zoom"
                } else {
                    "Left drag: orbit · middle/right drag: pan · wheel: zoom"
                }),
        )
        .child(
            div()
                .absolute()
                .top(px(12.0))
                .right(px(12.0))
                .flex()
                .gap_2()
                .child(
                    div()
                        .px_2()
                        .py_1()
                        .bg(rgb(0x17202a))
                        .border_1()
                        .border_color(rgb(BORDER))
                        .rounded_md()
                        .text_xs()
                        .text_color(rgb(ACCENT))
                        .id("fit-camera")
                        .tab_index(5)
                        .track_focus(&options.fit_focus)
                        .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
                        .role(gpui::accesskit::Role::Button)
                        .aria_label("Fit scene to viewport")
                        .on_click(cx.listener(move |_, _, _, cx| {
                            let mut view_camera = camera_for_fit.get();
                            view_camera.fit_scene();
                            camera_for_fit.set(view_camera);
                            cx.notify();
                        }))
                        .on_key_down(cx.listener(move |_, event: &KeyDownEvent, window, cx| {
                            if event.keystroke.key == "tab" {
                                if event.keystroke.modifiers.shift {
                                    window.focus_prev(cx);
                                } else {
                                    window.focus_next(cx);
                                }
                                window.prevent_default();
                            }
                        }))
                        .child("Fit scene"),
                )
                .child(
                    div()
                        .px_2()
                        .py_1()
                        .bg(rgb(0x17202a))
                        .border_1()
                        .border_color(rgb(BORDER))
                        .rounded_md()
                        .text_xs()
                        .text_color(rgb(ACCENT))
                        .id("reset-camera")
                        .tab_index(6)
                        .track_focus(&options.reset_focus)
                        .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
                        .role(gpui::accesskit::Role::Button)
                        .aria_label("Reset camera to default view")
                        .on_click(cx.listener(move |_, _, _, cx| {
                            camera_for_reset.set(viewport::CameraState::default());
                            cx.notify();
                        }))
                        .on_key_down(cx.listener(move |_, event: &KeyDownEvent, window, cx| {
                            if event.keystroke.key == "tab" {
                                if event.keystroke.modifiers.shift {
                                    window.focus_prev(cx);
                                } else {
                                    window.focus_next(cx);
                                }
                                window.prevent_default();
                            }
                        }))
                        .child("Reset view"),
                ),
        )
        .child(view_gizmo(
            cx,
            camera_for_gizmo,
            options.gizmo_focus.clone(),
        ))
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
                        .child(if options.compact {
                            "3D preview"
                        } else {
                            "Circuit layout"
                        }),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(MUTED))
                        .child(if options.compact {
                            "Not to scale"
                        } else {
                            "Illustrative scene · direct wgpu"
                        }),
                ),
        )
        .child(viewport)
        .into_any_element()
}

fn view_gizmo(
    cx: &mut Context<Workbench>,
    camera: Rc<Cell<viewport::CameraState>>,
    focus_handles: [FocusHandle; 6],
) -> AnyElement {
    let indicators = camera.get().orientation_indicators();
    let (center_x, center_y) = viewport::VIEW_GIZMO_TRIAD_CENTER_PX;
    let triad_stems = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let origin = point(
                bounds.origin.x + px(center_x),
                bounds.origin.y + px(center_y),
            );
            for indicator in indicators {
                let side = indicator.side;
                let (x, y) = (indicator.x, indicator.y);
                if indicator.depth_cue.is_some() {
                    continue;
                }
                let length = x.hypot(y);
                let direction = (x / length, y / length);
                let perpendicular = (-direction.1, direction.0);
                let endpoint = (x, y);
                let arrow_length = 5.0_f32.min(length * 0.55);
                let arrow_base = (
                    endpoint.0 - direction.0 * arrow_length,
                    endpoint.1 - direction.1 * arrow_length,
                );

                // A two-pixel quadrilateral reaches from the visible origin to
                // the arrowhead base; all geometry stays in fixed widget pixels.
                let stem_half_width = 1.2;
                let stem_points = [
                    (
                        0.0 + perpendicular.0 * stem_half_width,
                        0.0 + perpendicular.1 * stem_half_width,
                    ),
                    (
                        arrow_base.0 + perpendicular.0 * stem_half_width,
                        arrow_base.1 + perpendicular.1 * stem_half_width,
                    ),
                    (
                        arrow_base.0 - perpendicular.0 * stem_half_width,
                        arrow_base.1 - perpendicular.1 * stem_half_width,
                    ),
                    (
                        0.0 - perpendicular.0 * stem_half_width,
                        0.0 - perpendicular.1 * stem_half_width,
                    ),
                ];
                let stem_points =
                    stem_points.map(|(dx, dy)| point(origin.x + px(dx), origin.y + px(dy)));
                window.paint_path(filled_polygon(&stem_points), rgb(side.axis_color()));

                // A triangular arrowhead marks the projected positive direction.
                let arrow_half_width = 3.2;
                let arrow_points = [
                    endpoint,
                    (
                        arrow_base.0 + perpendicular.0 * arrow_half_width,
                        arrow_base.1 + perpendicular.1 * arrow_half_width,
                    ),
                    (
                        arrow_base.0 - perpendicular.0 * arrow_half_width,
                        arrow_base.1 - perpendicular.1 * arrow_half_width,
                    ),
                ]
                .map(|(dx, dy)| point(origin.x + px(dx), origin.y + px(dy)));
                window.paint_path(filled_polygon(&arrow_points), rgb(side.axis_color()));
            }
        },
    )
    .absolute()
    .left(px(0.0))
    .top(px(0.0))
    .w_full()
    .h_full();
    let depth_cue_element = indicators.iter().find_map(|indicator| {
        let cue = indicator.depth_cue?;
        let diameter = viewport::VIEW_GIZMO_DEPTH_CUE_DIAMETER_PX;
        let marker = div()
            .absolute()
            .left(px(center_x - diameter * 0.5))
            .top(px(center_y - diameter * 0.5))
            .w(px(diameter))
            .h(px(diameter))
            .rounded_full();
        let marker = match cue {
            viewport::AxisDepthCue::TowardCamera => marker
                .bg(rgb(indicator.side.axis_color()))
                .border_1()
                .border_color(rgb(0x0c1118)),
            viewport::AxisDepthCue::AwayFromCamera => marker
                .bg(rgb(0x17202a))
                .border_2()
                .border_color(rgb(indicator.side.axis_color())),
        };
        Some(marker.id("orientation-depth-cue").into_any_element())
    });

    let legend = [
        viewport::AxisSide::PositiveX,
        viewport::AxisSide::PositiveY,
        viewport::AxisSide::PositiveZ,
    ]
    .into_iter()
    .enumerate()
    .map(|(index, side)| {
        let (legend_x, legend_y) = viewport::VIEW_GIZMO_LEGEND_ORIGIN_PX;
        div()
            .absolute()
            .left(px(legend_x))
            .top(px(
                legend_y + index as f32 * viewport::VIEW_GIZMO_LEGEND_ROW_PITCH_PX
            ))
            .w(px(44.0))
            .h(px(12.0))
            .flex()
            .items_center()
            .gap_1()
            .text_xs()
            .text_color(rgb(side.axis_color()))
            .child(
                div()
                    .w(px(6.0))
                    .h(px(6.0))
                    .bg(rgb(side.axis_color()))
                    .rounded_md(),
            )
            .child(side.label())
            .into_any_element()
    });

    let snap_buttons = viewport::AxisSide::ALL
        .into_iter()
        .enumerate()
        .map(|(index, side)| {
            let camera_for_click = camera.clone();
            let focus = focus_handles[index].clone();
            let (column, row) = side.control_grid();
            let (origin_x, origin_y) = viewport::VIEW_SNAP_CONTROL_ORIGIN_PX;
            let (pitch_x, pitch_y) = viewport::VIEW_SNAP_CONTROL_PITCH_PX;
            let (button_width, button_height) = viewport::VIEW_SNAP_CONTROL_SIZE_PX;
            div()
                .absolute()
                .left(px(origin_x + column as f32 * pitch_x))
                .top(px(origin_y + row as f32 * pitch_y))
                .w(px(button_width))
                .h(px(button_height))
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(0x111923))
                .border_1()
                .border_color(rgb(side.axis_color()))
                .rounded_md()
                .text_xs()
                .text_color(rgb(side.axis_color()))
                .id(format!("view-snap-{}", index))
                .tab_index(index as isize + 7)
                .track_focus(&focus)
                .focus_visible(|style| style.border_2().border_color(rgb(TEXT)))
                .role(gpui::accesskit::Role::Button)
                .aria_label(side.accessible_name())
                .aria_description(
                    "Snaps the view to this axis side. This is a view control, not a physical scale or project coordinate frame.",
                )
                .on_click(cx.listener(move |_, _, _, cx| {
                    let mut view_camera = camera_for_click.get();
                    view_camera.snap_to_axis(side);
                    camera_for_click.set(view_camera);
                    cx.notify();
                }))
                .on_key_down(cx.listener(move |_, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "tab" {
                        if event.keystroke.modifiers.shift {
                            window.focus_prev(cx);
                        } else {
                            window.focus_next(cx);
                        }
                        window.prevent_default();
                    }
                }))
                .child(side.label())
                .into_any_element()
        });

    div()
        .absolute()
        .bottom(px(viewport::VIEW_GIZMO_MARGIN_PX))
        .right(px(viewport::VIEW_GIZMO_MARGIN_PX))
        .w(px(viewport::VIEW_GIZMO_WIDTH_PX))
        .h(px(viewport::VIEW_GIZMO_HEIGHT_PX))
        .bg(rgb(0x17202a))
        .border_1()
        .border_color(rgb(BORDER))
        .rounded_md()
        .child(
            div()
                .absolute()
                .top(px(3.0))
                .w_full()
                .text_xs()
                .text_center()
                .text_color(rgb(MUTED))
                .child("VIEW ORIENTATION"),
        )
        .child(
            div()
                .absolute()
                .left(px(viewport::VIEW_GIZMO_CAMERA_HEADING_ORIGIN_PX.0))
                .top(px(viewport::VIEW_GIZMO_CAMERA_HEADING_ORIGIN_PX.1))
                .w(px(viewport::VIEW_GIZMO_CAMERA_HEADING_WIDTH_PX))
                .text_xs()
                .text_color(rgb(MUTED))
                .child("CAMERA AXES"),
        )
        .child(triad_stems)
        .children(depth_cue_element)
        .children(legend)
        // Draw the shared origin after the depth marker and all stems/arrows.
        .child(
            div()
                .absolute()
                .left(px(center_x - viewport::VIEW_GIZMO_ORIGIN_DIAMETER_PX * 0.5))
                .top(px(center_y - viewport::VIEW_GIZMO_ORIGIN_DIAMETER_PX * 0.5))
                .w(px(viewport::VIEW_GIZMO_ORIGIN_DIAMETER_PX))
                .h(px(viewport::VIEW_GIZMO_ORIGIN_DIAMETER_PX))
                .border_1()
                .border_color(rgb(TEXT))
                .rounded_full()
                .id("orientation-origin"),
        )
        .child(
            div()
                .absolute()
                .left(px(viewport::VIEW_GIZMO_SNAP_HEADING_ORIGIN_PX.0))
                .top(px(viewport::VIEW_GIZMO_SNAP_HEADING_ORIGIN_PX.1))
                .w(px(72.0))
                .text_xs()
                .text_color(rgb(MUTED))
                .child("SNAP VIEW"),
        )
        .children(snap_buttons)
        .into_any_element()
}

fn filled_polygon(points: &[gpui::Point<Pixels>]) -> Path<Pixels> {
    assert!(
        points.len() >= 3,
        "filled polygons need at least three points"
    );
    let mut path = Path::new(points[0]);
    for point in &points[1..] {
        path.line_to(*point);
    }
    path
}

fn simulation_bar(
    cx: &mut Context<Workbench>,
    running: bool,
    status: &str,
    result: Option<&ResultSnapshot>,
    model_error: Option<&str>,
    run_focus: FocusHandle,
    layout: SimulationBarLayout,
) -> AnyElement {
    let compact = layout.compact;
    let dense = layout.dense;
    let run_label = if running { "Running…" } else { "Run 1 hour" };
    let run_disabled = running || model_error.is_some();
    let run_accessible_label = if running {
        "Simulation running; run unavailable".to_owned()
    } else if model_error.is_some() {
        "Run unavailable because the model is invalid".to_owned()
    } else {
        "Run simulation for one simulated hour".to_owned()
    };
    let run_accessible_description = if running {
        "The current one-hour simulation is still running."
    } else if model_error.is_some() {
        "Correct the model error before starting a simulation."
    } else {
        "Runs the read-only demonstration model for one simulated hour."
    };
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
        .tab_index(13)
        .track_focus(&run_focus)
        .focus_visible(|style| style.border_2().border_color(rgb(ACCENT)))
        .role(gpui::accesskit::Role::Button)
        .aria_label(run_accessible_label)
        .aria_description(run_accessible_description)
        .on_click(cx.listener(move |this, _, _, cx| {
            if !run_disabled {
                this.run_one_hour(cx);
            }
        }))
        .on_key_down(cx.listener(move |_, event: &KeyDownEvent, window, cx| {
            if event.keystroke.key == "tab" {
                if event.keystroke.modifiers.shift {
                    window.focus_prev(cx);
                } else {
                    window.focus_next(cx);
                }
                window.prevent_default();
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
                ("RESIDUAL · NO LIMIT", "— J".to_owned()),
            ]
        },
        |result| {
            vec![
                ("CURRENT", format!("{:.3} A", result.current_a)),
                ("TERMINAL", format!("{:.3} V", result.terminal_v)),
                ("STATE OF CHARGE", format!("{:.2}%", result.soc * 100.0)),
                ("WIRE TEMP", format!("{:.2} °C", result.wire_temp_c)),
                (
                    "RESIDUAL · NO LIMIT",
                    format!("{:.3e} J", result.residual_j),
                ),
            ]
        },
    );

    let metric_tiles = metrics.into_iter().map(|(label, value)| {
        let label = if dense {
            match label {
                "TERMINAL" => "TERM V",
                "STATE OF CHARGE" => "SOC",
                "WIRE TEMP" => "WIRE TEMP",
                other => other,
            }
        } else {
            label
        };
        div()
            .flex_1()
            .min_w(px(if dense { 72.0 } else { 94.0 }))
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
            Some(_) if compact => format!("Stopped · {:.0} s", result.time_s),
            Some(event) => format!("Stopped · {event} · {:.0} s", result.time_s),
            None if compact => format!("Complete · {:.0} s", result.time_s),
            None => format!(
                "Complete · {:.0} s · load {:.2} V",
                result.time_s, result.load_v
            ),
        },
        None if dense && running => "Running…".to_owned(),
        None if dense && model_error.is_some() => "Model unavailable".to_owned(),
        None if dense => "Ready".to_owned(),
        None => status.to_owned(),
    };
    let boundary_info = if compact {
        "Boundary: battery + wire stores; load + heat leave. No residual tolerance is configured."
    } else {
        "Energy boundary: battery chemical reservoir + wire thermal nodes stored; load, battery heat, and wire heat to ambient leave. No energy-residual tolerance is configured."
    };
    let summary = if compact {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.0))
            .gap_1()
            .text_xs()
            .text_color(rgb(MUTED))
            .child("1 s maximum step")
            .child(div().w_full().min_w(px(0.0)).child(boundary_info))
            .into_any_element()
    } else {
        div()
            .text_xs()
            .text_color(rgb(MUTED))
            .child(format!("1 s max step · {boundary_info}"))
            .into_any_element()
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
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .child(section_label("Simulation"))
                        .child(run_button)
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .overflow_hidden()
                                .text_xs()
                                .text_color(rgb(if running { GOLD } else { MUTED }))
                                .child(run_info),
                        ),
                )
                .child(summary),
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
