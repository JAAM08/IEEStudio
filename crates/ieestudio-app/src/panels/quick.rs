//! Cálculo rápido de un solo circuito: corriente, protección, conductor y
//! caída de tensión, con su procedimiento y alternativas cuando no cumple.

use eframe::egui::{self, Align, Layout, RichText};
use ieestudio_core::Size;
use ieestudio_project::quick::{quick_circuit, QuickInput, QuickResult};
use ieestudio_project::{size_label, Status};

use crate::theme::{self, Palette};
use crate::widgets::{
    combo, motor_hp_combo, number, optional_number, steps_ui, CONDUITS, INSULATIONS, KINDS,
    MATERIALS, MOTOR_TYPES, SYSTEMS,
};
use ieestudio_rules::Profile;

pub struct QuickView {
    input: QuickInput,
    result: Result<QuickResult, String>,
    /// El usuario pidió pasar el circuito al proyecto abierto.
    send: bool,
    /// Aviso de que la conexión cambió sola porque el sistema nuevo no
    /// tenía la anterior.
    moved: Option<String>,
}

impl Default for QuickView {
    fn default() -> Self {
        let input = QuickInput::default();
        let result = quick_circuit(Profile::nom_001_sede_2012(), &input);
        QuickView {
            input,
            result,
            send: false,
            moved: None,
        }
    }
}

fn caption(p: &Palette, text: &str) -> RichText {
    RichText::new(text).small().color(p.ink2)
}

fn card(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.panel)
        .stroke(egui::Stroke::new(1.0, p.line))
        .corner_radius(crate::theme::RADIUS_CARD)
        .inner_margin(14)
}

impl QuickView {
    /// Hoja del cálculo en PDF.
    pub fn pdf(&self) -> Result<Vec<u8>, String> {
        let result = self.result.as_ref().map_err(Clone::clone)?;
        ieestudio_reports::quick_pdf(&self.input, result)
    }

    /// Datos del circuito, si el usuario pidió pasarlo al proyecto. Una sola vez.
    pub fn take_request(&mut self) -> Option<QuickInput> {
        std::mem::take(&mut self.send).then(|| self.input.clone())
    }

    /// Veredicto del cálculo actual, si se pudo calcular.
    pub fn verdict(&self) -> Option<ieestudio_project::verdict::Verdict> {
        self.result.as_ref().ok().map(|r| r.verdict())
    }

    /// Texto de la barra inferior.
    pub fn summary(&self) -> String {
        let adjust = match self.input.resistance_temperature_c {
            Some(t) => format!("a {t:.0} °C"),
            None => "apagado".to_string(),
        };
        format!("Perfil NOM-001-SEDE-2012 · Ajuste de resistencia por temperatura: {adjust}")
    }

    /// Dibuja el cálculo rápido. `standalone` es la experiencia propia, sin
    /// proyecto: en lugar de «Agregar al proyecto» ofrece exportar la hoja.
    /// Devuelve `true` si se pidió la hoja en PDF.
    pub fn ui(&mut self, ui: &mut egui::Ui, p: &Palette, standalone: bool) -> bool {
        let mut export = false;
        egui::Panel::top("rapido-aviso")
            .frame(egui::Frame::new().fill(p.raise).inner_margin(egui::Margin::symmetric(8, 4)))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if standalone {
                        if crate::widgets::primary_button(
                            ui,
                            p,
                            &format!("{}  Exportar hoja PDF", egui_phosphor::regular::EXPORT),
                        )
                        .on_hover_text("La hoja del cálculo con su procedimiento")
                        .clicked()
                        {
                            export = true;
                        }
                        ui.label(
                            RichText::new("Un circuito suelto, sin proyecto.").color(p.ink2),
                        );
                        return;
                    }
                    ui.label(
                        RichText::new(format!(
                            "{} Herramienta fuera del proyecto: no cambia el proyecto abierto, salvo que agregues el circuito con el botón.",
                            egui_phosphor::regular::INFO
                        ))
                        .color(p.ink2),
                    );
                    if ui
                        .button(format!(
                            "{}  Agregar al proyecto",
                            egui_phosphor::regular::ARROW_SQUARE_IN
                        ))
                        .on_hover_text(
                            "Agrega este circuito al tablero seleccionado, con el calibre que verificaste aquí como fijado.",
                        )
                        .clicked()
                    {
                        self.send = true;
                    }
                });
            });
        egui::Panel::bottom("rapido-estado")
            .frame(
                egui::Frame::new()
                    .fill(p.raise)
                    .inner_margin(egui::Margin::symmetric(8, 4)),
            )
            .show(ui, |ui| {
                // En ventanas angostas el veredicto se acomoda en renglones y
                // el perfil queda debajo.
                if ui.available_width() < crate::layout::WIDE {
                    ui.horizontal_wrapped(|ui| {
                        if let Some(v) = self.verdict() {
                            crate::widgets::verdict_chips(ui, p, &v);
                        }
                    });
                    ui.add(
                        egui::Label::new(
                            RichText::new(self.summary())
                                .color(p.ink2)
                                .size(crate::theme::SECONDARY),
                        )
                        .wrap(),
                    );
                    return;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(v) = self.verdict() {
                        crate::widgets::verdict_chips(ui, p, &v);
                    }
                    ui.add(
                        egui::Label::new(RichText::new(self.summary()).color(p.ink2)).truncate(),
                    );
                });
            });
        let side = egui::Frame::new().fill(p.panel).inner_margin(14);
        let mut changed = false;
        // En ventanas angostas todo va en una columna: datos, resultado,
        // recomendaciones y procedimiento.
        let narrow = ui.available_width() < 720.0;
        if !narrow {
            egui::Panel::left("rapido-datos")
                .frame(side)
                .default_size(290.0)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| changed |= self.inputs(ui, p));
                });
        }
        // Con espacio, las recomendaciones van en su columna; si no, debajo
        // del resultado.
        let wide = ui.available_width() >= 1040.0;
        if wide {
            egui::Panel::right("rapido-recomendaciones")
                .frame(side)
                .default_size(320.0)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .show(ui, |ui| changed |= self.recommendations(ui, p));
                });
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg).inner_margin(12))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        if narrow {
                            changed |= self.inputs(ui, p);
                            ui.add_space(crate::theme::SP4);
                        }
                        self.procedure(ui, p);
                        if !wide {
                            ui.add_space(crate::theme::SP3);
                            changed |= self.recommendations(ui, p);
                        }
                        self.steps(ui, p);
                    });
            });
        if changed {
            self.result = quick_circuit(Profile::nom_001_sede_2012(), &self.input);
        }
        export
    }

    fn inputs(&mut self, ui: &mut egui::Ui, p: &Palette) -> bool {
        let muted = |t: &str| RichText::new(t).color(p.ink2);
        let input = &mut self.input;
        let moved = &mut self.moved;
        let mut changed = false;
        ui.label(caption(p, "Cálculo rápido"));
        ui.label(
            RichText::new("Circuito")
                .family(theme::semibold())
                .size(crate::theme::TITLE),
        );
        ui.label(muted(
            "Corriente, protección y caída de tensión de un solo circuito, sin proyecto.",
        ));
        ui.add_space(crate::theme::SP3);

        egui::Grid::new("rapido-grid")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label(muted("Sistema"));
                changed |= combo(ui, "rapido-sistema", &mut input.system, &SYSTEMS);
                ui.end_row();

                // El sistema ya dice qué conexiones hay: solo se ofrecen esas,
                // y si la elegida deja de existir se pasa a la más cercana.
                let allowed = input.system.kinds();
                if !allowed.contains(&input.kind) {
                    if let Some(kind) =
                        ieestudio_project::connection::nearest_kind(&allowed, input.kind)
                    {
                        *moved = Some(format!(
                            "{} no tiene {}; la conexión pasó a {}.",
                            crate::widgets::label_of(&SYSTEMS, input.system),
                            crate::widgets::label_of(&KINDS, input.kind),
                            crate::widgets::connection_label(kind, input.system)
                        ));
                        input.kind = kind;
                        changed = true;
                    }
                }
                ui.label(muted("Conexión"));
                let picked = crate::widgets::connection_combo(
                    ui,
                    "rapido-conexion",
                    &mut input.kind,
                    input.system,
                    &allowed,
                );
                if picked {
                    *moved = None;
                }
                changed |= picked;
                ui.end_row();
                if let Some(text) = moved.as_deref() {
                    ui.label("");
                    ui.add(egui::Label::new(RichText::new(text).color(p.warn).size(crate::theme::SECONDARY)).wrap());
                    ui.end_row();
                }
                if input.system.line_to_neutral_v.is_none() && input.has_neutral {
                    input.has_neutral = false;
                    changed = true;
                }

                ui.label(muted("Carga en"));
                // 0: watts, 1: amperes, 2: motor por su potencia en hp.
                let mut mode = match (&input.motor, input.load_in_amperes) {
                    (Some(_), _) => 2,
                    (None, true) => 1,
                    (None, false) => 0,
                };
                ui.horizontal(|ui| {
                    let mut picked = false;
                    picked |= ui.radio_value(&mut mode, 0, "watts").changed();
                    picked |= ui.radio_value(&mut mode, 1, "amperes").changed();
                    picked |= ui
                        .radio_value(&mut mode, 2, "motor")
                        .on_hover_text("La corriente sale de las tablas 430-248 y 430-250")
                        .changed();
                    if picked {
                        changed = true;
                        input.load_in_amperes = mode == 1;
                        input.motor = (mode == 2).then(|| {
                            input.motor.clone().unwrap_or(ieestudio_project::MotorLoad {
                                hp: "1".to_string(),
                                motor_type: Default::default(),
                                nameplate_a: None,
                                service_factor_marked: false,
                                running_a: None,
                                running_source: String::new(),
                                running_w: None,
                            })
                        });
                    }
                });
                ui.end_row();

                let three_phase = input.kind == ieestudio_core::CircuitKind::ThreePhase;
                if let Some(motor) = input.motor.as_mut() {
                    ui.label(muted("Potencia"));
                    changed |= motor_hp_combo(ui, "rapido-hp", &mut motor.hp, three_phase);
                    ui.end_row();
                    if three_phase {
                        ui.label(muted("Tipo de motor"));
                        changed |= combo(ui, "rapido-tipo-motor", &mut motor.motor_type, &MOTOR_TYPES);
                        ui.end_row();
                    }
                    ui.label(muted("Corriente de placa"));
                    changed |= optional_number(ui, &mut motor.nameplate_a, " A");
                    ui.end_row();
                    ui.label(muted("Factor de servicio"));
                    changed |= ui
                        .checkbox(&mut motor.service_factor_marked, "1.15 o más, o 40 °C")
                        .on_hover_text("El relevador de sobrecarga puede ajustarse al 125 % en lugar del 115 %.")
                        .changed();
                    ui.end_row();
                } else if input.load_in_amperes {
                    ui.label(muted("Corriente"));
                    changed |= number(ui, &mut input.current_a, 0.5, 0.0, 10_000.0, " A");
                    ui.end_row();
                } else {
                    ui.label(muted("Carga"));
                    changed |= number(ui, &mut input.power_w, 50.0, 0.0, 10_000_000.0, " W");
                    ui.end_row();
                }

                ui.label(muted("Factor de potencia"));
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut input.power_factor)
                            .speed(0.005)
                            .range(0.1..=1.0)
                            .fixed_decimals(2),
                    )
                    .changed();
                ui.end_row();

                if input.motor.is_none() {
                    ui.label(muted("Tipo de carga"));
                    changed |= ui
                        .checkbox(&mut input.continuous, "Continua (3 h o más)")
                        .changed();
                    ui.end_row();
                }

                ui.label(muted("Longitud"));
                changed |= number(ui, &mut input.length_m, 0.5, 0.0, 100_000.0, " m");
                ui.end_row();

                ui.label(muted("Conductor"));
                changed |= combo(ui, "rapido-material", &mut input.material, &MATERIALS);
                ui.end_row();

                ui.label(muted("Aislamiento"));
                changed |= combo(
                    ui,
                    "rapido-aislamiento",
                    &mut input.insulation,
                    &INSULATIONS,
                );
                ui.end_row();

                ui.label(muted("Calibre"));
                let profile = Profile::nom_001_sede_2012();
                let raceway = input.conduit.raceway_material();
                egui::ComboBox::from_id_salt("rapido-calibre")
                    .selected_text(size_label(&input.size))
                    .width(150.0)
                    .show_ui(ui, |ui| {
                        for c in profile.sizes.iter().skip_while(|c| c.size != "14") {
                            let size = Size::new(&c.size);
                            // Solo los calibres que la Tabla 9 cubre.
                            if profile.impedance(&size, input.material, raceway).is_err() {
                                continue;
                            }
                            let label = size_label(&size);
                            changed |= ui.selectable_value(&mut input.size, size, label).changed();
                        }
                    });
                ui.end_row();

                ui.label(muted("Conductores por fase"));
                changed |= ui
                    .add(egui::DragValue::new(&mut input.conductors_per_phase).range(1..=12))
                    .changed();
                ui.end_row();

                ui.label(muted("Canalización"));
                changed |= combo(ui, "rapido-tubo", &mut input.conduit, &CONDUITS);
                ui.end_row();

                if input.kind != ieestudio_core::CircuitKind::LineToNeutral
                    && input.system.line_to_neutral_v.is_some()
                {
                    ui.label(muted("Neutro"));
                    changed |= ui
                        .checkbox(&mut input.has_neutral, "Lleva neutro")
                        .changed();
                    ui.end_row();
                }

                // 310-15(b)(5)(3): solo decide en tres fases con neutro en
                // estrella (decisión 0030).
                if input.kind == ieestudio_core::CircuitKind::ThreePhase
                    && input.has_neutral
                    && input.system.is_wye()
                {
                    ui.label(muted("Carga no lineal"))
                        .on_hover_text(crate::widgets::NONLINEAR_HELP);
                    changed |= combo(
                        ui,
                        "rapido-nolineal",
                        &mut input.nonlinear,
                        &crate::widgets::NONLINEAR,
                    );
                    ui.end_row();
                }

                ui.label(muted("Temp. ambiente"));
                changed |= number(ui, &mut input.ambient_c, 0.5, -10.0, 80.0, " °C");
                ui.end_row();

                ui.label(muted("Terminales"))
                    .on_hover_text(crate::widgets::TERMINALS_HELP);
                changed |= ui
                    .checkbox(&mut input.terminals_75c, "Marcadas para 75 °C")
                    .on_hover_text(crate::widgets::TERMINALS_HELP)
                    .changed();
                ui.end_row();

                ui.label(muted("Límite de caída"));
                changed |= number(ui, &mut input.limit_percent, 0.05, 0.1, 20.0, " %");
                ui.end_row();
            });

        ui.add_space(crate::theme::SP2);
        let mut adjust = input.resistance_temperature_c.is_some();
        if ui
            .checkbox(&mut adjust, "Ajustar resistencia por temperatura")
            .changed()
        {
            input.resistance_temperature_c = adjust.then_some(60.0);
            changed = true;
        }
        if let Some(t) = &mut input.resistance_temperature_c {
            ui.horizontal(|ui| {
                ui.label(muted("Temperatura del conductor"));
                changed |= number(ui, t, 0.5, 0.0, 90.0, " °C");
            });
        }
        changed
    }

    fn procedure(&self, ui: &mut egui::Ui, p: &Palette) {
        let muted = |t: String| RichText::new(t).color(p.ink2);
        let r = match &self.result {
            Ok(r) => r,
            Err(message) => {
                card(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("— Sin evaluar")
                            .color(p.warn)
                            .family(theme::semibold())
                            .size(crate::theme::TITLE),
                    );
                    ui.label(muted(format!("No se pudo calcular: {message}.")));
                });
                return;
            }
        };
        let limit = self.input.limit_percent;
        let (drop_color, drop_verdict) = match r.status {
            Status::Complies => (p.ok, format!("✔ Cumple el límite de {limit:.2} %")),
            _ => (p.bad, format!("✖ Excede el límite de {limit:.2} %")),
        };
        let size = size_label(&self.input.size);
        let big = |t: String| {
            RichText::new(t)
                .family(theme::semibold())
                .size(crate::theme::VIEW_TITLE)
        };

        let card0 = |ui: &mut egui::Ui| {
            ui.vertical(|ui| {
                card(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(118.0);
                    ui.label(caption(p, "Corriente"));
                    ui.label(big(format!("{:.2} A", r.current_a)));
                    match &r.protection {
                        Ok(pr) => {
                            ui.label(
                                RichText::new(format!("De diseño: {:.2} A", pr.design_a))
                                    .monospace(),
                            );
                            ui.label(muted(if self.input.motor.is_some() {
                                "Motor: 125 % de la corriente de tabla".to_string()
                            } else if self.input.continuous {
                                "Carga continua: 125 %".to_string()
                            } else {
                                "Carga no continua".to_string()
                            }));
                        }
                        Err(_) => {
                            ui.label(muted("Corriente nominal de la carga".to_string()));
                        }
                    }
                });
            });
        };
        let card1 = |ui: &mut egui::Ui| {
            ui.vertical(|ui| {
                card(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(118.0);
                    ui.label(caption(p, "Protección"));
                    match &r.protection {
                        Ok(pr) => {
                            let ok = pr.status == Status::Complies;
                            let color = if ok { p.ok } else { p.bad };
                            ui.label(
                                big(format!("{}P-{:.0} A", pr.poles, pr.breaker_a)).color(color),
                            );
                            let verdict = if ok {
                                format!(
                                    "✔ {size} cumple: {:.0} A permitidos",
                                    pr.allowable_ampacity_a
                                )
                            } else {
                                match &pr.minimum_size {
                                    Some(min) => format!(
                                        "✖ {size} no cumple: {:.0} A permitidos; mínimo {}",
                                        pr.allowable_ampacity_a,
                                        size_label(min)
                                    ),
                                    None => format!(
                                        "✖ {size} no cumple: {:.0} A permitidos",
                                        pr.allowable_ampacity_a
                                    ),
                                }
                            };
                            ui.label(RichText::new(verdict).color(color));
                            if let Some(ground) = &pr.grounding_size {
                                ui.label(muted(format!("Puesta a tierra: {}", size_label(ground))));
                            }
                            if let Some(why) = &pr.grounding_error {
                                ui.label(
                                    RichText::new(format!("Puesta a tierra: sin evaluar — {why}"))
                                        .color(p.warn),
                                );
                            }
                            if let Some(conduit) = &pr.conduit {
                                ui.label(muted(format!("Tubería: {conduit}")));
                            }
                            if let Some(why) = &pr.conduit_error {
                                ui.label(
                                    RichText::new(format!("Tubería: sin evaluar — {why}"))
                                        .color(p.warn),
                                );
                            }
                        }
                        Err(message) => {
                            ui.label(big("—".to_string()).color(p.warn));
                            ui.label(RichText::new("Sin evaluar").color(p.warn));
                            ui.label(muted(format!("{message}.")));
                        }
                    }
                });
            });
        };
        let card2 = |ui: &mut egui::Ui| {
            ui.vertical(|ui| {
                card(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(118.0);
                    ui.label(caption(p, "Caída de tensión"));
                    ui.label(big(format!("{:.2} %", r.drop.drop_percent)).color(drop_color));
                    ui.label(RichText::new(drop_verdict).color(drop_color));
                    ui.label(
                        RichText::new(format!(
                            "{:.2} V de {:.0} V",
                            r.drop.drop_v, r.drop.reference_voltage_v
                        ))
                        .monospace(),
                    );
                });
            });
        };
        // Tres columnas si caben; si el panel es angosto, una debajo de otra.
        if ui.available_width() >= 620.0 {
            ui.columns(3, |cols| {
                card0(&mut cols[0]);
                card1(&mut cols[1]);
                card2(&mut cols[2]);
            });
        } else {
            card0(ui);
            ui.add_space(crate::theme::SP2);
            card1(ui);
            ui.add_space(crate::theme::SP2);
            card2(ui);
        }

        for warning in &r.warnings {
            ui.add_space(crate::theme::SP2);
            ui.label(RichText::new(format!("Aviso · {warning}")).color(p.warn));
        }
    }

    fn steps(&self, ui: &mut egui::Ui, p: &Palette) {
        let Ok(r) = &self.result else {
            return;
        };
        ui.add_space(crate::theme::SP4);
        ui.label(caption(p, "Procedimiento"));
        ui.add_space(2.0);
        steps_ui(ui, p, "rapido", &r.steps, None);
    }

    fn recommendations(&mut self, ui: &mut egui::Ui, p: &Palette) -> bool {
        let muted = |t: &str| RichText::new(t).color(p.ink2);
        let mut apply = None;
        let (title, intro) = result_heading(&self.result);
        ui.label(caption(p, title));
        ui.label(muted(&intro));
        ui.add_space(crate::theme::SP2);

        if let Ok(r) = &self.result {
            for rec in &r.recommendations {
                egui::Frame::new()
                    .fill(p.raise)
                    .stroke(egui::Stroke::new(1.0, p.line))
                    .corner_radius(crate::theme::RADIUS_CARD)
                    .inner_margin(12)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&rec.title).family(theme::semibold()));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(RichText::new(&rec.value).monospace().color(p.ok));
                            });
                        });
                        ui.label(muted(&rec.detail));
                        if let Some(choice) = &rec.apply {
                            ui.add_space(crate::theme::SP1);
                            if ui.button("Aplicar").clicked() {
                                apply = Some(choice.clone());
                            }
                        }
                    });
                ui.add_space(crate::theme::SP2);
            }
        }

        ui.add_space(crate::theme::SP2);
        ui.label(muted(
            "Este cálculo revisa corriente, interruptor, ampacidad con sus factores, \
             puesta a tierra, tubería y caída de tensión. Supone lugar seco, carga \
             lineal, tierra desnuda y, con conductores en paralelo, un juego por tubo.",
        ));

        match apply {
            Some((size, count)) => {
                self.input.size = size;
                self.input.conductors_per_phase = count;
                true
            }
            None => false,
        }
    }
}

/// Título y texto con que abre la sección de resultado o recomendaciones.
/// Sin conductor de puesta a tierra el circuito no se puede dar por bueno
/// (fase 0.1, C-2); el texto nunca afirma que algo cumple sin comprobar su
/// estado.
fn result_heading(result: &Result<QuickResult, String>) -> (&'static str, String) {
    match result {
        Ok(r) if matches!(&r.protection, Ok(pr) if pr.grounding_error.is_some()) => {
            let phase = match &r.protection {
                Ok(pr) => pr.status,
                Err(_) => Status::NotEvaluated,
            };
            let mut text = String::from(
                "La puesta a tierra no pudo evaluarse: el dictamen del circuito queda incompleto.",
            );
            if phase == Status::Complies && r.status == Status::Complies {
                text.push_str(" El conductor de fase y la caída de tensión cumplen.");
                ("Resultado", text)
            } else {
                text.push_str(" Abajo están las alternativas ya calculadas.");
                ("Recomendaciones", text)
            }
        }
        Ok(r)
            if r.status == Status::Complies
                && !matches!(&r.protection, Ok(pr) if pr.status == Status::Fails) =>
        {
            (
                "Resultado",
                "La selección actual cumple; no hace falta cambiarla.".to_string(),
            )
        }
        _ => (
            "Recomendaciones",
            "Alternativas ya calculadas. Ninguna se aplica sin que la elijas.".to_string(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ieestudio_core::Material;
    use ieestudio_rules::Profile;

    fn aluminum(size: &str, power_w: f64, length_m: f64) -> QuickResult {
        quick_circuit(
            Profile::nom_001_sede_2012(),
            &QuickInput {
                material: Material::Aluminum,
                size: Size::new(size),
                power_w,
                length_m,
                ..QuickInput::default()
            },
        )
        .expect("el cálculo rápido corre")
    }

    fn heading(r: QuickResult) -> (&'static str, String) {
        assert!(
            matches!(&r.protection, Ok(p) if p.grounding_error.is_some()),
            "el caso debe quedar sin tierra"
        );
        result_heading(&Ok(r))
    }

    /// Sin tierra, con conductor de fase y caída conformes: puede decirlo.
    #[test]
    fn without_ground_and_everything_else_complying() {
        let r = aluminum("4", 12_000.0, 20.0);
        assert_eq!(r.status, Status::Complies);
        assert!(matches!(&r.protection, Ok(p) if p.status == Status::Complies));
        let (title, text) = heading(r);
        assert_eq!(title, "Resultado");
        assert!(text.contains("no pudo evaluarse"), "{text}");
        assert!(text.contains("incompleto"), "{text}");
        assert!(text.contains("conductor de fase y la caída de tensión cumplen"));
    }

    /// Sin tierra y con el conductor de fase que no cumple: no afirma que cumple.
    #[test]
    fn without_ground_and_failing_phase_conductor() {
        let r = aluminum("6", 20_000.0, 20.0);
        assert!(matches!(&r.protection, Ok(p) if p.status == Status::Fails));
        let (title, text) = heading(r);
        assert_eq!(title, "Recomendaciones");
        assert!(text.contains("no pudo evaluarse"), "{text}");
        assert!(!text.contains("cumplen"), "{text}");
    }

    /// Sin tierra y con la caída de tensión que no cumple: no afirma que cumple.
    #[test]
    fn without_ground_and_failing_voltage_drop() {
        let r = aluminum("4", 12_000.0, 400.0);
        assert_eq!(r.status, Status::Fails);
        let (title, text) = heading(r);
        assert_eq!(title, "Recomendaciones");
        assert!(text.contains("no pudo evaluarse"), "{text}");
        assert!(!text.contains("cumplen"), "{text}");
    }
}
