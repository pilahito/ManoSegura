use std::time::Duration;

use eframe::egui::{self, Align, Color32, RichText, Vec2};

#[derive(Clone, Copy, PartialEq, Eq)]
enum HandAction {
    Ready,
    Point,
    Click,
    Type,
    Scroll,
}

impl HandAction {
    fn label(self) -> &'static str {
        match self {
            Self::Ready => "En espera",
            Self::Point => "Señalar",
            Self::Click => "Clic",
            Self::Type => "Escritura",
            Self::Scroll => "Desplazamiento",
        }
    }

    fn glyph(self) -> &'static str {
        match self {
            Self::Ready => "🖐️",
            Self::Point => "☝️",
            Self::Click => "👆",
            Self::Type => "✍️",
            Self::Scroll => "👇",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Ready => "La mano está quieta. No se está compartiendo la pantalla.",
            Self::Point => "Vista previa del gesto de señalar.",
            Self::Click => "Vista previa del gesto de clic.",
            Self::Type => "Vista previa del gesto de escritura.",
            Self::Scroll => "Vista previa del gesto de desplazamiento.",
        }
    }
}

struct ManoSeguraApp {
    action: HandAction,
    selected_tab: &'static str,
    consent_required: bool,
}

impl Default for ManoSeguraApp {
    fn default() -> Self {
        Self {
            action: HandAction::Ready,
            selected_tab: "Panel",
            consent_required: true,
        }
    }
}

impl eframe::App for ManoSeguraApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.set_visuals(egui::Visuals::dark());
        ctx.request_repaint_after(Duration::from_millis(250));

        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading(RichText::new("🖐 ManoSegura").strong().size(22.0));
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new("● PROTOTIPO · SIN CONTROL ACTIVO").color(Color32::LIGHT_BLUE));
                });
            });
        });

        egui::SidePanel::left("navigation")
            .resizable(false)
            .default_width(170.0)
            .show(ctx, |ui| {
                ui.add_space(12.0);
                for tab in ["Panel", "Ventana", "Privacidad", "Registro"] {
                    if ui.selectable_label(self.selected_tab == tab, tab).clicked() {
                        self.selected_tab = tab;
                    }
                }
                ui.add_space(20.0);
                ui.separator();
                ui.label("Estado de seguridad");
                ui.label(RichText::new("● Protegido").color(Color32::LIGHT_GREEN));
                ui.small("Las acciones reales todavía no están conectadas a esta interfaz.");
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(8.0);
            ui.heading(self.selected_tab);
            ui.label("Una mano visible para cada tipo de acción.");
            ui.add_space(16.0);

            ui.columns(2, |columns| {
                let left = &mut columns[0];
                left.group(|ui| {
                    ui.set_min_height(240.0);
                    ui.heading("Vista previa de la mano");
                    ui.add_space(14.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(self.action.glyph()).size(88.0));
                        ui.label(RichText::new(self.action.label()).strong().size(20.0));
                        ui.label(self.action.hint());
                    });
                    ui.add_space(8.0);
                    ui.small("La vista previa no reemplaza ni oculta el puntero del sistema.");
                });

                columns[1].group(|ui| {
                    ui.set_min_height(240.0);
                    ui.heading("Gesto por acción");
                    ui.add_space(10.0);
                    for action in [HandAction::Point, HandAction::Click, HandAction::Type, HandAction::Scroll] {
                        let text = format!("{}  {}", action.glyph(), action.label());
                        if ui.selectable_label(self.action == action, text).clicked() {
                            self.action = action;
                        }
                    }
                    if ui.button("🖐  Volver a espera").clicked() {
                        self.action = HandAction::Ready;
                    }
                });
            });

            ui.add_space(14.0);
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Permiso por acción").strong());
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        ui.checkbox(&mut self.consent_required, "Requerir confirmación");
                    });
                });
                ui.label("La integración futura debe conservar el consentimiento explícito, el límite de una ventana y el botón de pánico.");
                if !self.consent_required {
                    ui.colored_label(Color32::YELLOW, "Aviso: este prototipo no ejecuta acciones. No se recomienda quitar confirmaciones en una integración real.");
                }
            });

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Pantalla: no compartida").color(Color32::LIGHT_BLUE));
                ui.separator();
                ui.label("Captura: solo con solicitud y permiso explícitos");
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    let _ = ui.add_sized(Vec2::new(120.0, 34.0), egui::Button::new("PANIC  Esc"));
                });
            });
        });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([980.0, 680.0])
            .with_min_inner_size([760.0, 540.0]),
        ..Default::default()
    };

    eframe::run_native(
        "ManoSegura · Interfaz",
        options,
        Box::new(|_creation_context| Ok(Box::<ManoSeguraApp>::default())),
    )
}
