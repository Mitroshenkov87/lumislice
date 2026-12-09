use crate::i18n::{Language, Text};
use crate::scene::{ModelId, Scene, SceneModel};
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum SliceScope {
    Active,
    #[default]
    All,
}

enum WorkerResult {
    Mesh {
        operation: Operation,
        id: ModelId,
        mesh: Mesh,
    },
    Sliced {
        job: PrintJob,
        revision: u64,
    },
    Exported {
        bytes: usize,
        path: PathBuf,
    },
    Failed {
        error: String,
    },
}

pub struct LumisliceApp {
    language: Language,
    printers: Vec<Printer>,
    vendors: Vec<String>,
    selected_printer: usize,
    selected_vendor: usize,
    scene: Scene,
    slice_scope: SliceScope,
    transform_edit_active: bool,
    wall_thickness: f32,
    drain: bool,
    drain_diameter: f32,
    support_level: SupportLevel,
    layer_height: f32,
    job: Option<PrintJob>,
    revision: u64,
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
            scene: Scene::default(),
            slice_scope: SliceScope::default(),
            transform_edit_active: false,
            wall_thickness: 2.0,
            drain: true,
            drain_diameter: 5.0,
            support_level: SupportLevel::Medium,
            layer_height,
            job: None,
            revision: 0,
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
        self.revision = self.revision.wrapping_add(1);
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
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Model".into());
        let plate = [self.printer().display_mm_x, self.printer().display_mm_y];
        self.scene
            .add_model(name, Some(path), Arc::new(mesh), plate);
        self.invalidate_job();
        self.status = self.t(Text::ModelLoaded).to_owned();
        self.status_is_error = false;
        Ok(())
    }

    fn set_error(&mut self, error: String) {
        self.status = format!("{}: {error}", self.t(Text::OperationFailed));
        self.status_is_error = true;
    }

    fn select_model(&mut self, id: ModelId) {
        if self.scene.select(id) && self.slice_scope == SliceScope::Active {
            self.invalidate_job();
        }
    }

    fn models_for_slicing(&self) -> Vec<SceneModel> {
        match self.slice_scope {
            SliceScope::Active => self.scene.selected_model().cloned().into_iter().collect(),
            SliceScope::All => self.scene.models().to_vec(),
        }
    }

    fn undo(&mut self) {
        if self.scene.undo() {
            self.invalidate_job();
            self.transform_edit_active = false;
            self.status = self.t(Text::Ready).to_owned();
            self.status_is_error = false;
        }
    }

    fn redo(&mut self) {
        if self.scene.redo() {
            self.invalidate_job();
            self.transform_edit_active = false;
            self.status = self.t(Text::Ready).to_owned();
            self.status_is_error = false;
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.busy.is_some() {
            return;
        }
        let redo = ctx.input_mut(|input| {
            input.consume_key(
                egui::Modifiers {
                    ctrl: true,
                    shift: true,
                    ..Default::default()
                },
                egui::Key::Z,
            ) || input.consume_key(egui::Modifiers::CTRL, egui::Key::Y)
        });
        if redo {
            self.redo();
        } else if ctx.input_mut(|input| input.consume_key(egui::Modifiers::CTRL, egui::Key::Z)) {
            self.undo();
        }
    }

    fn start_mesh_operation(&mut self, operation: Operation, ctx: &egui::Context) {
        let Some(model) = self.scene.selected_model() else {
            return;
        };
        let id = model.id;
        let mesh = model.mesh.as_ref().clone();
        let (sender, receiver) = std::sync::mpsc::channel();
        let wall_thickness = self.wall_thickness;
        let drain = self.drain;
        let drain_diameter = self.drain_diameter;
        let support_level = self.support_level;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result =
                match operation {
                    Operation::Hollow => lumislice_mesh_ops::hollow(&mesh, wall_thickness)
                        .and_then(|mesh| {
                            if drain {
                                lumislice_mesh_ops::drain_holes(&mesh, drain_diameter, &[])
                            } else {
                                Ok(mesh)
                            }
                        })
                        .map(|mesh| WorkerResult::Mesh {
                            operation,
                            id,
                            mesh,
                        }),
                    Operation::Supports => lumislice_supports::add_supports(&mesh, support_level)
                        .map(|mesh| WorkerResult::Mesh {
                            operation,
                            id,
                            mesh,
                        }),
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
        let models = self.models_for_slicing();
        if models.is_empty() {
            return;
        }
        let printer = self.printer().clone();
        let layer_height = self.layer_height;
        let revision = self.revision;
        let (sender, receiver) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = match engine::slice_models(&models, &printer, layer_height) {
                Ok(job) => WorkerResult::Sliced { job, revision },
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
        let printer = self.printer().clone();
        let format = engine::OutputFormat::native(&printer);
        if !format.is_supported() {
            self.set_error(format!(
                "The native .{} writer is not implemented",
                format.extension()
            ));
            return;
        }
        let path = rfd::FileDialog::new()
            .set_file_name(format!("lumislice.{}", format.extension()))
            .add_filter(
                format.extension().to_ascii_uppercase(),
                &[format.extension()],
            )
            .save_file();
        let Some(path) = path else {
            return;
        };
        let path = if path.extension().is_none() {
            path.with_extension(format.extension())
        } else {
            path
        };
        let (sender, receiver) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = match engine::export_native(&job, &printer, &path) {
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
            WorkerResult::Mesh {
                operation,
                id,
                mesh,
            } => {
                if self.scene.replace_mesh(id, Arc::new(mesh)) {
                    self.invalidate_job();
                    self.status = self
                        .t(if operation == Operation::Hollow {
                            Text::HollowDone
                        } else {
                            Text::SupportsDone
                        })
                        .to_owned();
                    self.status_is_error = false;
                }
            }
            WorkerResult::Sliced { job, revision } => {
                if revision == self.revision {
                    self.status = format!("{}: {}", self.t(Text::SliceDone), job.layers.len());
                    self.status_is_error = false;
                    self.job = Some(job);
                } else {
                    self.status = self.t(Text::Ready).to_owned();
                    self.status_is_error = false;
                }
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
                ui.add_space(((ui.available_height() - image_height) * 0.5).max(20.0));
                ui.vertical_centered(|ui| {
                    if let Some(texture) = &self.splash_texture {
                        ui.add(
                            egui::Image::new(texture)
                                .fit_to_exact_size(egui::vec2(image_width, image_height)),
                        );
                    }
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
                if theme::secondary_button(
                    ui,
                    self.t(Text::Undo),
                    self.busy.is_none() && self.scene.can_undo(),
                    None,
                )
                .on_hover_text(self.t(Text::UndoHint))
                .clicked()
                {
                    self.undo();
                }
                if theme::secondary_button(
                    ui,
                    self.t(Text::Redo),
                    self.busy.is_none() && self.scene.can_redo(),
                    None,
                )
                .on_hover_text(self.t(Text::RedoHint))
                .clicked()
                {
                    self.redo();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button(self.t(Text::About))
                        .on_hover_text(self.t(Text::AboutHint))
                        .clicked()
                    {
                        self.show_about = true;
                    }
                    let previous_language = self.language;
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
                    if previous_language != self.language {
                        self.status = self.t(Text::Ready).to_owned();
                        self.status_is_error = false;
                    }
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
            .default_size(360.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.scene_controls(ui);
                    ui.add_space(12.0);
                    self.printer_controls(ui);
                    ui.add_space(12.0);
                    self.process_controls(ui, &ctx);
                });
            });
    }

    fn scene_controls(&mut self, ui: &mut egui::Ui) {
        if theme::secondary_button(
            ui,
            self.t(Text::OpenModel),
            self.busy.is_none(),
            Some(egui::vec2(ui.available_width(), 36.0)),
        )
        .on_hover_text(self.t(Text::OpenModelHint))
        .clicked()
        {
            self.open_model();
        }
        ui.add_space(8.0);
        ui.label(
            RichText::new(self.t(Text::Models))
                .color(theme::GOLD)
                .strong(),
        );
        if self.scene.models().is_empty() {
            ui.label(RichText::new(self.t(Text::NoModel)).color(theme::MUTED));
        } else {
            let models: Vec<_> = self
                .scene
                .models()
                .iter()
                .map(|model| (model.id, model.name.clone()))
                .collect();
            egui::ScrollArea::vertical()
                .id_salt("scene-models")
                .max_height(130.0)
                .show(ui, |ui| {
                    for (id, name) in models {
                        if ui
                            .selectable_label(
                                self.scene.selected() == Some(id),
                                RichText::new(name).color(theme::TEXT),
                            )
                            .on_hover_text(self.t(Text::ModelListHint))
                            .clicked()
                        {
                            self.select_model(id);
                        }
                    }
                });
        }
        if let Some(model) = self.scene.selected_model() {
            let (lo, hi) = model.world_bounds();
            ui.label(format!("{}: {}", self.t(Text::Model), model.name));
            if let Some(source) = &model.source {
                ui.label(RichText::new(source.display().to_string()).color(theme::MUTED));
            }
            ui.label(format!(
                "{}: {}",
                self.t(Text::Triangles),
                model.mesh.tris.len()
            ));
            ui.label(format!(
                "{}: {:.1} × {:.1} × {:.1}",
                self.t(Text::Dimensions),
                hi[0] - lo[0],
                hi[1] - lo[1],
                hi[2] - lo[2]
            ));
        }
        let has_active = self.scene.selected_model().is_some();
        let can_edit = has_active && self.busy.is_none();
        ui.horizontal(|ui| {
            if theme::secondary_button(ui, self.t(Text::Duplicate), can_edit, None)
                .on_hover_text(self.t(Text::DuplicateHint))
                .clicked()
                && self.scene.duplicate_selected().is_some()
            {
                self.invalidate_job();
            }
            if theme::secondary_button(ui, self.t(Text::Delete), can_edit, None)
                .on_hover_text(self.t(Text::DeleteHint))
                .clicked()
                && self.scene.remove_selected()
            {
                self.invalidate_job();
            }
        });
        if theme::secondary_button(
            ui,
            self.t(Text::DropOnPlate),
            can_edit,
            Some(egui::vec2(ui.available_width(), 30.0)),
        )
        .on_hover_text(self.t(Text::DropOnPlateHint))
        .clicked()
        {
            match self.scene.drop_selected_on_plate() {
                Ok(true) => self.invalidate_job(),
                Ok(false) => {}
                Err(error) => self.set_error(error),
            }
        }
        if theme::secondary_button(
            ui,
            self.t(Text::AutoArrange),
            !self.scene.models().is_empty() && self.busy.is_none(),
            Some(egui::vec2(ui.available_width(), 30.0)),
        )
        .on_hover_text(self.t(Text::AutoArrangeHint))
        .clicked()
        {
            let plate = [self.printer().display_mm_x, self.printer().display_mm_y];
            match self.scene.auto_arrange(plate) {
                Ok(()) => self.invalidate_job(),
                Err(error) => self.set_error(error),
            }
        }
        ui.add_space(8.0);
        self.transform_controls(ui, can_edit);
    }

    fn transform_controls(&mut self, ui: &mut egui::Ui, enabled: bool) {
        // TODO: Add interactive translate, rotate, and scale gizmos to the 3D viewport.
        let Some(model) = self.scene.selected_model() else {
            return;
        };
        let id = model.id;
        let original = model.transform;
        let mut transform = original;
        let mut changed = false;
        ui.label(
            RichText::new(self.t(Text::Transform))
                .color(theme::GOLD)
                .strong(),
        );
        ui.add_enabled_ui(enabled, |ui| {
            ui.label(self.t(Text::Position));
            changed |= vector_fields(
                ui,
                &mut transform.position,
                -10000.0..=10000.0,
                0.1,
                self.t(Text::PositionHint),
            );
            ui.horizontal_wrapped(|ui| {
                for (axis, delta, label) in [
                    (0, -1.0, "X−"),
                    (0, 1.0, "X+"),
                    (1, -1.0, "Y−"),
                    (1, 1.0, "Y+"),
                    (2, -1.0, "Z−"),
                    (2, 1.0, "Z+"),
                ] {
                    if ui
                        .small_button(label)
                        .on_hover_text(self.t(Text::MoveHint))
                        .clicked()
                    {
                        transform.position[axis] += delta;
                        changed = true;
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label(self.t(Text::Rotation));
                if ui
                    .small_button(self.t(Text::ResetRotation))
                    .on_hover_text(self.t(Text::ResetRotationHint))
                    .clicked()
                {
                    transform.rotation_deg = [0.0; 3];
                    changed = true;
                }
            });
            changed |= vector_fields(
                ui,
                &mut transform.rotation_deg,
                -36000.0..=36000.0,
                1.0,
                self.t(Text::RotationHint),
            );
            ui.horizontal_wrapped(|ui| {
                ui.label(self.t(Text::Scale));
                if ui
                    .small_button("−10%")
                    .on_hover_text(self.t(Text::ScaleDownHint))
                    .clicked()
                {
                    for scale in &mut transform.scale_percent {
                        *scale = (*scale - 10.0).max(1.0);
                    }
                    changed = true;
                }
                if ui
                    .small_button("+10%")
                    .on_hover_text(self.t(Text::ScaleUpHint))
                    .clicked()
                {
                    for scale in &mut transform.scale_percent {
                        *scale += 10.0;
                    }
                    changed = true;
                }
                if ui
                    .small_button(self.t(Text::ResetScale))
                    .on_hover_text(self.t(Text::ResetScaleHint))
                    .clicked()
                {
                    transform.scale_percent = [100.0; 3];
                    changed = true;
                }
            });
            changed |= vector_fields(
                ui,
                &mut transform.scale_percent,
                1.0..=10000.0,
                1.0,
                self.t(Text::ScaleHint),
            );
        });
        if changed && transform != original {
            let result = if self.transform_edit_active {
                self.scene.set_transform_coalesced(id, transform)
            } else {
                self.scene.set_transform(id, transform)
            };
            if let Err(error) = result {
                self.set_error(error);
            } else {
                self.invalidate_job();
            }
            self.transform_edit_active = true;
        } else {
            self.transform_edit_active = false;
        }
    }

    fn printer_controls(&mut self, ui: &mut egui::Ui) {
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
                        RichText::new(self.printers[index].full_name()).color(theme::TEXT),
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
        ui.separator();
    }

    fn process_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let has_active = self.scene.selected_model().is_some();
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
        if theme::secondary_button(
            ui,
            self.t(Text::Hollow),
            has_active && self.busy.is_none(),
            None,
        )
        .on_hover_text(self.t(Text::HollowHint))
        .clicked()
        {
            self.start_mesh_operation(Operation::Hollow, ctx);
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
        if theme::secondary_button(
            ui,
            self.t(Text::Supports),
            has_active && self.busy.is_none(),
            None,
        )
        .on_hover_text(self.t(Text::SupportsHint))
        .clicked()
        {
            self.start_mesh_operation(Operation::Supports, ctx);
        }
        ui.add_space(12.0);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(self.t(Text::SliceScope));
            let previous_scope = self.slice_scope;
            let active_label = self.t(Text::ActiveModel);
            let all_label = self.t(Text::AllModels);
            let scope_hint = self.t(Text::SliceScopeHint);
            egui::ComboBox::from_id_salt("slice-scope")
                .selected_text(match self.slice_scope {
                    SliceScope::Active => active_label,
                    SliceScope::All => all_label,
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.slice_scope,
                        SliceScope::Active,
                        RichText::new(active_label).color(theme::TEXT),
                    )
                    .on_hover_text(scope_hint);
                    ui.selectable_value(
                        &mut self.slice_scope,
                        SliceScope::All,
                        RichText::new(all_label).color(theme::TEXT),
                    )
                    .on_hover_text(scope_hint);
                })
                .response
                .on_hover_text(self.t(Text::SliceScopeHint));
            if previous_scope != self.slice_scope {
                self.invalidate_job();
            }
        });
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
        let can_slice = !self.models_for_slicing().is_empty() && self.busy.is_none();
        if theme::primary_button(
            ui,
            self.t(Text::Slice),
            can_slice,
            Some(egui::vec2(ui.available_width(), 36.0)),
        )
        .on_hover_text(self.t(Text::SliceHint))
        .clicked()
            && can_slice
        {
            self.start_slicing(ctx);
        }
        let format = engine::OutputFormat::native(self.printer());
        let export_label = format!(
            "{} .{}",
            self.t(Text::Export),
            format.extension().to_ascii_uppercase()
        );
        let export_hint = if format.is_supported() {
            self.t(Text::ExportHint).to_owned()
        } else {
            format!(
                "{}: .{}",
                self.t(Text::UnsupportedExportHint),
                format.extension()
            )
        };
        if theme::secondary_button(
            ui,
            &export_label,
            self.job.is_some() && self.busy.is_none() && format.is_supported(),
            None,
        )
        .on_hover_text(export_hint)
        .clicked()
        {
            self.start_export(ctx);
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
        self.handle_shortcuts(ui.ctx());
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
            if let Some(id) = viewport::show(ui, &self.scene, plate, &mut self.orbit, viewport_hint)
            {
                self.select_model(id);
            }
        });
        self.about(ui);
    }
}

fn vector_fields(
    ui: &mut egui::Ui,
    values: &mut [f32; 3],
    range: std::ops::RangeInclusive<f32>,
    speed: f32,
    hint: &str,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        for (axis, label) in ["X", "Y", "Z"].into_iter().enumerate() {
            changed |= ui
                .add(
                    egui::DragValue::new(&mut values[axis])
                        .prefix(format!("{label} "))
                        .range(range.clone())
                        .speed(speed)
                        .fixed_decimals(2),
                )
                .on_hover_text(hint)
                .changed();
        }
    });
    changed
}
