use crate::i18n::{Language, Text};
use crate::{branding, engine, mesh_io, theme, viewport};
use eframe::egui::{self, RichText};
use lumislice_core::{PrintJob, Printer, PrinterDatabase};
use lumislice_slice::Mesh;
use lumislice_supports::SupportLevel;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Operation {
    Hollow,
    Supports,
    Slice,
    Export,
}

enum WorkerResult {
    Mesh { operation: Operation, mesh: Mesh },
    Sliced(PrintJob),
    Exported { bytes: usize, path: PathBuf },
    Failed { error: String },
}

pub struct LumisliceApp {
    language: Language,
    printers: Vec<Printer>,
    vendors: Vec<String>,
    selected_printer: usize,
    selected_vendor: usize,
    model: Option<Arc<Mesh>>,
    model_path: Option<PathBuf>,
    wall_thickness: f32,
    drain: bool,
    drain_diameter: f32,
    support_level: SupportLevel,
    layer_height: f32,
    job: Option<PrintJob>,
    orbit: viewport::Orbit,
    splash_texture: Option<egui::TextureHandle>,
    splash_started: Instant,
    splash_duration: Duration,
    show_about: bool,
    busy: Option<Operation>,
    worker_rx: Option<Receiver<WorkerResult>>,
    status: String,
    status_is_error: bool,
}

impl LumisliceApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        initial_model: Option<PathBuf>,
    ) -> Result<Self, String> {
        let database = PrinterDatabase::built_in().map_err(|error| error.to_string())?;
        let printers = database.printers().to_vec();
        let selected_printer = printers
            .iter()
            .position(|printer| printer.id == "elegoo-mars-3-pro")
            .unwrap_or(0);
        let mut vendors: Vec<String> = printers
            .iter()
            .map(|printer| printer.vendor.clone())
            .collect();
        vendors.sort();
        vendors.dedup();
        let layer_height = printers[selected_printer]
            .defaults
            .default_layer_height_mm
            .unwrap_or(0.05);
        viewport::initialize(cc);
        let splash_duration = std::env::var("LUMISLICE_SPLASH_MS")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .map(Duration::from_millis)
            .unwrap_or(Duration::from_millis(3000));
        let mut app = Self {
            language: Language::default(),
            printers,
            vendors,
            selected_printer,
            selected_vendor: 0,
            model: None,
            model_path: None,
            wall_thickness: 2.0,
            drain: true,
            drain_diameter: 5.0,
            support_level: SupportLevel::Medium,
            layer_height,
            job: None,
            orbit: viewport::Orbit::default(),
            splash_texture: branding::splash_texture(&cc.egui_ctx),
            splash_started: Instant::now(),
            splash_duration,
            show_about: false,
            busy: None,
            worker_rx: None,
            status: Text::Ready.get(Language::default()).to_owned(),
            status_is_error: false,
        };
        if let Some(path) = initial_model {
            app.load_path(path)?;
        }
        Ok(app)
    }

    fn t(&self, text: Text) -> &'static str {
        text.get(self.language)
    }

    fn printer(&self) -> &Printer {
        &self.printers[self.selected_printer]
    }

    fn invalidate_job(&mut self) {
        self.job = None;
    }

    fn open_model(&mut self) {
        let path = rfd::FileDialog::new()
            .add_filter("3D models", &["stl", "3mf", "obj"])
            .pick_file();
        let Some(path) = path else {
            return;
        };
        if let Err(error) = self.load_path(path) {
            self.set_error(error);
        }
    }

    fn load_path(&mut self, path: PathBuf) -> Result<(), String> {
        let mesh = mesh_io::load_model(&path)?;
        self.model = Some(Arc::new(mesh));
        self.model_path = Some(path);
        self.job = None;
        self.status = self.t(Text::ModelLoaded).to_owned();
        self.status_is_error = false;
        Ok(())
    }

    fn set_error(&mut self, error: String) {
        self.status = format!("{}: {error}", self.t(Text::OperationFailed));
        self.status_is_error = true;
    }

    fn start_mesh_operation(&mut self, operation: Operation, ctx: &egui::Context) {
        let Some(mesh) = self.model.as_deref().cloned() else {
            return;
        };
        let (sender, receiver) = std::sync::mpsc::channel();
        let wall_thickness = self.wall_thickness;
        let drain = self.drain;
        let drain_diameter = self.drain_diameter;
        let support_level = self.support_level;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = match operation {
                Operation::Hollow => lumislice_mesh_ops::hollow(&mesh, wall_thickness)
                    .and_then(|mesh| {
                        if drain {
                            lumislice_mesh_ops::drain_holes(&mesh, drain_diameter, &[])
                        } else {
                            Ok(mesh)
                        }
                    })
                    .map(|mesh| WorkerResult::Mesh { operation, mesh }),
                Operation::Supports => lumislice_supports::add_supports(&mesh, support_level)
                    .map(|mesh| WorkerResult::Mesh { operation, mesh }),
                _ => unreachable!(),
            }
            .unwrap_or_else(|error| WorkerResult::Failed {
                error: error.to_string(),
            });
            let _ = sender.send(result);
            ctx.request_repaint();
        });
        self.worker_rx = Some(receiver);
        self.busy = Some(operation);
        self.status = self.t(Text::Working).to_owned();
        self.status_is_error = false;
    }

    fn start_slicing(&mut self, ctx: &egui::Context) {
        let Some(mesh) = self.model.as_deref().cloned() else {
            return;
        };
        let printer = self.printer().clone();
        let layer_height = self.layer_height;
        let (sender, receiver) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = match engine::slice_model(&mesh, &printer, layer_height) {
                Ok(job) => WorkerResult::Sliced(job),
                Err(error) => WorkerResult::Failed { error },
            };
            let _ = sender.send(result);
            ctx.request_repaint();
        });
        self.worker_rx = Some(receiver);
        self.busy = Some(Operation::Slice);
        self.status = self.t(Text::Working).to_owned();
        self.status_is_error = false;
    }

    fn start_export(&mut self, ctx: &egui::Context) {
        let Some(job) = self.job.clone() else {
            return;
        };
        let path = rfd::FileDialog::new()
            .set_file_name("lumislice.ctb")
            .add_filter("CTB", &["ctb"])
            .save_file();
        let Some(path) = path else {
            return;
        };
        let printer = self.printer().clone();
        let (sender, receiver) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = match engine::export_ctb(&job, &printer, &path) {
                Ok(bytes) => WorkerResult::Exported { bytes, path },
                Err(error) => WorkerResult::Failed { error },
            };
            let _ = sender.send(result);
            ctx.request_repaint();
        });
        self.worker_rx = Some(receiver);
        self.busy = Some(Operation::Export);
        self.status = self.t(Text::Working).to_owned();
        self.status_is_error = false;
    }

    fn poll_worker(&mut self) {
        let result = match self.worker_rx.as_ref() {
            Some(receiver) => match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    self.busy = None;
                    self.worker_rx = None;
                    self.set_error("The worker stopped without a result".into());
                    return;
                }
            },
            None => None,
        };
        let Some(result) = result else {
            return;
        };
        self.busy = None;
        self.worker_rx = None;
        match result {
            WorkerResult::Mesh { operation, mesh } => {
                self.model = Some(Arc::new(mesh));
                self.job = None;
                self.status = self
                    .t(if operation == Operation::Hollow {
                        Text::HollowDone
                    } else {
                        Text::SupportsDone
                    })
                    .to_owned();
                self.status_is_error = false;
            }
            WorkerResult::Sliced(job) => {
                self.status = format!("{}: {}", self.t(Text::SliceDone), job.layers.len());
                self.status_is_error = false;
                self.job = Some(job);
            }
            WorkerResult::Exported { bytes, path } => {
                self.status = format!(
                    "{}: {} ({} bytes)",
                    self.t(Text::ExportDone),
                    path.display(),
                    bytes
                );
                self.status_is_error = false;
            }
            WorkerResult::Failed { error } => self.set_error(error),
        }
    }

    fn splash(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(theme::BACKGROUND))
            .show(ui, |ui| {
                let width = ui.available_width();
                let image_width = width.min(960.0);
                let image_height = image_width * 9.0 / 16.0;
                ui.add_space(((ui.available_height() - image_height - 100.0) * 0.5).max(20.0));
                ui.vertical_centered(|ui| {
                    if let Some(texture) = &self.splash_texture {
                        ui.add(
                            egui::Image::new(texture)
                                .fit_to_exact_size(egui::vec2(image_width, image_height)),
                        );
                    }
                    ui.add_space(20.0);
                    ui.label(
                        RichText::new("Lumislice")
                            .size(54.0)
                            .color(theme::TEXT)
                            .strong(),
                    );
                    ui.label(
                        RichText::new(env!("CARGO_PKG_VERSION"))
                            .size(24.0)
                            .color(theme::GOLD),
                    );
                });
            });
        ctx.request_repaint_after(Duration::from_millis(16));
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Lumislice")
                        .size(24.0)
                        .color(theme::GOLD)
                        .strong(),
                );
                ui.label(RichText::new(env!("CARGO_PKG_VERSION")).color(theme::MUTED));
                ui.separator();
                ui.label(RichText::new(self.t(Text::Theme)).color(theme::PURPLE_LIGHT));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button(self.t(Text::About))
                        .on_hover_text(self.t(Text::AboutHint))
                        .clicked()
                    {
                        self.show_about = true;
                    }
                    egui::ComboBox::from_id_salt("language")
                        .selected_text(self.language.name())
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.language,
                                Language::Russian,
                                RichText::new("Русский").color(theme::TEXT),
                            )
                            .on_hover_text(self.t(Text::LanguageHint));
                            ui.selectable_value(
                                &mut self.language,
                                Language::English,
                                RichText::new("English").color(theme::TEXT),
                            )
                            .on_hover_text(self.t(Text::LanguageHint));
                        })
                        .response
                        .on_hover_text(self.t(Text::LanguageHint));
                    if ui
                        .button(self.t(Text::ResetView))
                        .on_hover_text(self.t(Text::ResetViewHint))
                        .clicked()
                    {
                        self.orbit = viewport::Orbit::default();
                    }
                });
            });
        });
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        egui::Panel::left("controls")
            .resizable(false)
            .default_size(310.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if ui
                        .add_sized(
                            [ui.available_width(), 36.0],
                            egui::Button::new(self.t(Text::OpenModel)),
                        )
                        .on_hover_text(self.t(Text::OpenModelHint))
                        .clicked()
                    {
                        self.open_model();
                    }
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(self.t(Text::Model))
                            .color(theme::GOLD)
                            .strong(),
                    );
                    if let Some(mesh) = &self.model {
                        let (lo, hi) = mesh.bounds();
                        ui.label(
                            self.model_path
                                .as_ref()
                                .and_then(|path| path.file_name())
                                .map(|name| name.to_string_lossy())
                                .unwrap_or_default(),
                        );
                        ui.label(format!("{}: {}", self.t(Text::Triangles), mesh.tris.len()));
                        ui.label(format!(
                            "{}: {:.1} × {:.1} × {:.1}",
                            self.t(Text::Dimensions),
                            hi[0] - lo[0],
                            hi[1] - lo[1],
                            hi[2] - lo[2]
                        ));
                    } else {
                        ui.label(RichText::new(self.t(Text::NoModel)).color(theme::MUTED));
                    }
                    ui.add_space(12.0);
                    ui.label(RichText::new(self.t(Text::Vendor)).color(theme::GOLD));
                    let all_vendors = self.t(Text::AllVendors);
                    let vendor_name = if self.selected_vendor == 0 {
                        all_vendors.to_owned()
                    } else {
                        self.vendors[self.selected_vendor - 1].clone()
                    };
                    let previous_vendor = self.selected_vendor;
                    egui::ComboBox::from_id_salt("vendor")
                        .selected_text(vendor_name)
                        .width(ui.available_width())
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.selected_vendor,
                                0,
                                RichText::new(all_vendors).color(theme::TEXT),
                            );
                            for (index, vendor) in self.vendors.iter().enumerate() {
                                ui.selectable_value(
                                    &mut self.selected_vendor,
                                    index + 1,
                                    RichText::new(vendor).color(theme::TEXT),
                                );
                            }
                        })
                        .response
                        .on_hover_text(self.t(Text::VendorHint));
                    if previous_vendor != self.selected_vendor {
                        let visible = self.visible_printers();
                        if !visible.contains(&self.selected_printer) {
                            if let Some(index) = visible.first() {
                                self.selected_printer = *index;
                                self.invalidate_job();
                            }
                        }
                    }
                    ui.label(RichText::new(self.t(Text::Printer)).color(theme::GOLD));
                    let selected_name = self.printer().full_name();
                    let previous_printer = self.selected_printer;
                    egui::ComboBox::from_id_salt("printer")
                        .selected_text(selected_name)
                        .width(ui.available_width())
                        .show_ui(ui, |ui| {
                            for index in self.visible_printers() {
                                ui.selectable_value(
                                    &mut self.selected_printer,
                                    index,
                                    RichText::new(self.printers[index].full_name())
                                        .color(theme::TEXT),
                                );
                            }
                        })
                        .response
                        .on_hover_text(self.t(Text::PrinterHint));
                    if previous_printer != self.selected_printer {
                        self.invalidate_job();
                    }
                    let printer = self.printer();
                    ui.label(format!(
                        "{}: {:.1} × {:.1}",
                        self.t(Text::Plate),
                        printer.display_mm_x,
                        printer.display_mm_y
                    ));
                    ui.label(format!(
                        "{} × {} px",
                        printer.resolution_x, printer.resolution_y
                    ));
                    ui.add_space(12.0);
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(self.t(Text::WallThickness));
                        ui.add(
                            egui::DragValue::new(&mut self.wall_thickness)
                                .range(0.3..=10.0)
                                .speed(0.1),
                        )
                        .on_hover_text(self.t(Text::WallThicknessHint));
                    });
                    ui.horizontal(|ui| {
                        ui.label(self.t(Text::Drain));
                        ui.checkbox(&mut self.drain, "")
                            .on_hover_text(self.t(Text::DrainHint));
                        ui.add(
                            egui::DragValue::new(&mut self.drain_diameter)
                                .range(1.0..=20.0)
                                .speed(0.5),
                        )
                        .on_hover_text(self.t(Text::DrainHint));
                    });
                    if ui
                        .add_enabled(
                            self.model.is_some() && self.busy.is_none(),
                            egui::Button::new(self.t(Text::Hollow)),
                        )
                        .on_hover_text(self.t(Text::HollowHint))
                        .clicked()
                    {
                        self.start_mesh_operation(Operation::Hollow, &ctx);
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(self.t(Text::SupportLevel));
                        let light = self.t(Text::Light);
                        let medium = self.t(Text::Medium);
                        let heavy = self.t(Text::Heavy);
                        egui::ComboBox::from_id_salt("support-level")
                            .selected_text(match self.support_level {
                                SupportLevel::Light => light,
                                SupportLevel::Medium => medium,
                                SupportLevel::Heavy => heavy,
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.support_level,
                                    SupportLevel::Light,
                                    RichText::new(light).color(theme::TEXT),
                                );
                                ui.selectable_value(
                                    &mut self.support_level,
                                    SupportLevel::Medium,
                                    RichText::new(medium).color(theme::TEXT),
                                );
                                ui.selectable_value(
                                    &mut self.support_level,
                                    SupportLevel::Heavy,
                                    RichText::new(heavy).color(theme::TEXT),
                                );
                            })
                            .response
                            .on_hover_text(self.t(Text::SupportLevelHint));
                    });
                    if ui
                        .add_enabled(
                            self.model.is_some() && self.busy.is_none(),
                            egui::Button::new(self.t(Text::Supports)),
                        )
                        .on_hover_text(self.t(Text::SupportsHint))
                        .clicked()
                    {
                        self.start_mesh_operation(Operation::Supports, &ctx);
                    }
                    ui.add_space(12.0);
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(self.t(Text::LayerHeight));
                        if ui
                            .add(
                                egui::DragValue::new(&mut self.layer_height)
                                    .range(0.01..=0.3)
                                    .speed(0.005),
                            )
                            .on_hover_text(self.t(Text::LayerHeightHint))
                            .changed()
                        {
                            self.invalidate_job();
                        }
                    });
                    if ui
                        .add_sized(
                            [ui.available_width(), 36.0],
                            egui::Button::new(self.t(Text::Slice)),
                        )
                        .on_hover_text(self.t(Text::SliceHint))
                        .clicked()
                        && self.model.is_some()
                        && self.busy.is_none()
                    {
                        self.start_slicing(&ctx);
                    }
                    if ui
                        .add_enabled(
                            self.job.is_some() && self.busy.is_none(),
                            egui::Button::new(self.t(Text::Export)),
                        )
                        .on_hover_text(self.t(Text::ExportHint))
                        .clicked()
                    {
                        self.start_export(&ctx);
                    }
                    if let Some(job) = &self.job {
                        ui.label(format!("{}: {}", self.t(Text::Layers), job.layers.len()));
                    }
                    if self.busy.is_some() {
                        ui.add_space(12.0);
                        ui.spinner();
                        ui.label(self.t(Text::Working));
                        ui.ctx().request_repaint_after(Duration::from_millis(100));
                    }
                });
            });
    }

    fn visible_printers(&self) -> Vec<usize> {
        self.printers
            .iter()
            .enumerate()
            .filter(|(_, printer)| {
                self.selected_vendor == 0
                    || printer.vendor == self.vendors[self.selected_vendor - 1]
            })
            .map(|(index, _)| index)
            .collect()
    }

    fn about(&mut self, ui: &mut egui::Ui) {
        if !self.show_about {
            return;
        }
        egui::Window::new("Lumislice")
            .open(&mut self.show_about)
            .resizable(false)
            .collapsible(false)
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    if let Some(texture) = &self.splash_texture {
                        ui.add(
                            egui::Image::new(texture).fit_to_exact_size(egui::vec2(480.0, 270.0)),
                        );
                    }
                    ui.label(RichText::new("Lumislice").size(32.0).color(theme::GOLD));
                    ui.label(RichText::new(env!("CARGO_PKG_VERSION")).size(20.0));
                });
            });
    }
}

impl eframe::App for LumisliceApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll_worker();
        if self.splash_started.elapsed() < self.splash_duration {
            self.splash(ui);
            return;
        }
        self.toolbar(ui);
        self.controls(ui);
        egui::Panel::bottom("status").show(ui, |ui| {
            let color = if self.status_is_error {
                egui::Color32::from_rgb(255, 135, 125)
            } else {
                theme::TEXT
            };
            ui.label(RichText::new(&self.status).color(color));
        });
        egui::CentralPanel::default().show(ui, |ui| {
            let plate = [self.printer().display_mm_x, self.printer().display_mm_y];
            let viewport_hint = self.t(Text::ViewportHint);
            viewport::show(
                ui,
                self.model.as_ref(),
                plate,
                &mut self.orbit,
                viewport_hint,
            );
        });
        self.about(ui);
    }
}
