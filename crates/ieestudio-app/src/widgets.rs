//! Piezas de interfaz que comparten todos los paneles.

use eframe::egui::{self, Align, Color32, Layout, RichText, Sense, Stroke, Vec2};
use egui_phosphor::regular as icon;
use ieestudio_core::{CircuitKind, ConduitType, Insulation, Material, MotorType, System};
use ieestudio_project::verdict::{Calculation, Compliance, Verdict};
use ieestudio_project::{hp_label, LoadKind, Phase, Status, Step};

use crate::theme::{semibold, Palette};

pub const SYSTEMS: [(&str, System); 6] = [
    ("1F-2H 127 V", System::SINGLE_127),
    ("1F-3H 240/120 V", System::SPLIT_240_120),
    ("3F-4H 220Y/127 V", System::WYE_220_127),
    ("3F-4H 208Y/120 V", System::WYE_208_120),
    ("3F-4H 480Y/277 V", System::WYE_480_277),
    ("3F-3H 440 V", System::DELTA_440),
];

/// Carga mayormente no lineal (310-15(b)(5)(3), decisión 0030): tres estados.
pub const NONLINEAR: [(&str, Option<bool>); 3] = [
    ("Sin capturar", None),
    ("Sí, mayormente no lineal", Some(true)),
    ("No, lineal", Some(false)),
];

/// Terminales de un tramo (decisión 0039).
pub const TERMINALS: [(&str, Option<bool>); 3] = [
    ("Las del proyecto", None),
    ("Regla de 110-14(c)", Some(false)),
    ("Marcadas para 75 °C", Some(true)),
];

pub const TERMINALS_HELP: &str = "Con 100 A o menos, 110-14(c)(1) pide la columna de 60 °C salvo que el interruptor y el equipo de los dos extremos estén marcados para conductores de 75 °C. Declara 75 °C solo si lo verificaste en su placa.";

pub const NONLINEAR_HELP: &str = "En un circuito de tres fases con neutro de un sistema en estrella, con carga mayormente no lineal el neutro cuenta como conductor portador (310-15(b)(5)(3)). Sin capturar, ese conductor no se evalúa.";

/// Topología de un sistema que no es de la lista (de un archivo anterior o
/// importado): se declara aquí y dice por qué no se puede usar si es el caso
/// (decisión 0030). Los sistemas de la lista ya la traen y no muestran nada.
pub fn topology_row(
    ui: &mut egui::Ui,
    p: &Palette,
    id: impl std::hash::Hash + std::fmt::Debug,
    system: &mut System,
    tolerance: f64,
) -> bool {
    if System::OFFERED.contains(system) {
        return false;
    }
    let mut changed = false;
    let mut options: Vec<(&'static str, Option<ieestudio_core::Topology>)> =
        vec![("Sin declarar", None)];
    options.extend(
        system
            .candidate_topologies()
            .into_iter()
            .map(|t| (t.label(), Some(t))),
    );
    property(ui, p, "Topología", |ui| {
        changed |= combo(ui, id, &mut system.topology, &options);
    })
    .on_hover_text(
        "Fases, hilos y conexión del sistema. No se deduce de las tensiones: sin declararla, lo que dependa de ella queda sin evaluar.",
    );
    if let Err(issue) = system.check(tolerance) {
        ui.add(
            egui::Label::new(
                RichText::new(format!(
                    "{} {}",
                    icon::WARNING,
                    sentence_case(&issue.reason)
                ))
                .color(if issue.invalid { p.bad } else { p.warn })
                .size(crate::theme::SECONDARY),
            )
            .wrap(),
        );
    }
    changed
}

fn sentence_case(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

pub const KINDS: [(&str, CircuitKind); 3] = [
    ("1 fase", CircuitKind::LineToNeutral),
    ("2 fases", CircuitKind::LineToLine),
    ("3 fases", CircuitKind::ThreePhase),
];

pub const MATERIALS: [(&str, Material); 2] = [
    ("Cobre", Material::Copper),
    ("Aluminio", Material::Aluminum),
];

pub const INSULATIONS: [(&str, Insulation); 12] = [
    ("TW", Insulation::Tw),
    ("THW", Insulation::Thw),
    ("THHW", Insulation::Thhw),
    ("THW-2", Insulation::Thw2),
    ("THHN", Insulation::Thhn),
    ("THWN", Insulation::Thwn),
    ("THWN-2", Insulation::Thwn2),
    ("XHHW", Insulation::Xhhw),
    ("XHHW-2", Insulation::Xhhw2),
    ("RHH", Insulation::Rhh),
    ("RHW", Insulation::Rhw),
    ("RHW-2", Insulation::Rhw2),
];

pub const CONDUITS: [(&str, ConduitType); 5] = [
    ("EMT", ConduitType::Emt),
    ("IMC", ConduitType::Imc),
    ("RMC", ConduitType::Rmc),
    ("PVC cédula 40", ConduitType::Pvc40),
    ("PVC cédula 80", ConduitType::Pvc80),
];

pub const LOAD_KINDS: [(&str, LoadKind); 7] = [
    ("General", LoadKind::General),
    ("Alumbrado", LoadKind::Lighting),
    ("Contactos", LoadKind::Receptacles),
    ("Aparato fijo", LoadKind::Appliance),
    ("Equipo de cocina", LoadKind::KitchenEquipment),
    ("Motor", LoadKind::Motor),
    ("Aire acondicionado", LoadKind::AirConditioning),
];

/// Qué hace cada tipo de carga en el alimentador, para la ayuda emergente.
pub fn load_kind_hint(kind: LoadKind) -> &'static str {
    match kind {
        LoadKind::General => "Otras cargas: van al 100 % en el alimentador.",
        LoadKind::Lighting => {
            "Alumbrado general: carga mínima por m² (Tabla 220-12) y factores de la Tabla 220-42."
        }
        LoadKind::Receptacles => {
            "Contactos de uso general: 180 VA por salida (220-14(i)) y Tabla 220-44. En vivienda van con el alumbrado."
        }
        LoadKind::Appliance => {
            "Aparato fijo (calentador de agua, lavavajillas…), no estufa, secadora, calefacción ni aire acondicionado: en vivienda, 75 % con cuatro o más (220-53)."
        }
        LoadKind::KitchenEquipment => {
            "Equipo de cocina comercial: factores de la Tabla 220-56, sin bajar de los dos equipos mayores."
        }
        LoadKind::Motor => "Motor: corriente de las tablas 430-248 y 430-250.",
        LoadKind::AirConditioning => "Aire acondicionado o refrigeración: datos de placa (artículo 440).",
    }
}

pub fn label_of<T: PartialEq + Copy>(options: &[(&'static str, T)], value: T) -> &'static str {
    options
        .iter()
        .find(|(_, v)| *v == value)
        .map_or("?", |(l, _)| l)
}

/// Lista desplegable sobre un conjunto fijo de opciones. Devuelve `true` si cambió.
pub fn combo<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    value: &mut T,
    options: &[(&'static str, T)],
) -> bool {
    let mut changed = false;
    egui::ComboBox::from_id_salt(id)
        .selected_text(label_of(options, *value))
        .show_ui(ui, |ui| {
            for (label, option) in options {
                changed |= ui.selectable_value(value, *option, *label).changed();
            }
        });
    changed
}

/// Lista desplegable con «del proyecto» como primera opción. El valor
/// heredado se ve en gris; uno propio lleva al lado un botón para volver al
/// del proyecto.
pub fn combo_override<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    value: &mut Option<T>,
    options: &[(&'static str, T)],
    inherited: &str,
) -> bool {
    let mut changed = false;
    let weak = ui.visuals().weak_text_color();
    let text: egui::WidgetText = match value {
        Some(v) => RichText::new(label_of(options, *v)).into(),
        None => RichText::new(format!("{inherited} · del proyecto"))
            .color(weak)
            .into(),
    };
    egui::ComboBox::from_id_salt(id)
        .selected_text(text)
        .show_ui(ui, |ui| {
            changed |= ui
                .selectable_value(value, None, format!("{inherited} · del proyecto"))
                .changed();
            for (label, option) in options {
                changed |= ui.selectable_value(value, Some(*option), *label).changed();
            }
        });
    if value.is_some() {
        changed |= reset_button(ui, &format!("Volver al del proyecto: {inherited}"), || {
            *value = None
        });
    }
    changed
}

/// Botón pequeño para deshacer una decisión propia y volver a lo heredado
/// o a lo que propone IEEStudio.
pub fn reset_button(ui: &mut egui::Ui, tip: &str, reset: impl FnOnce()) -> bool {
    let clicked = ui
        .add(
            egui::Button::new(
                RichText::new(icon::ARROW_COUNTER_CLOCKWISE).size(crate::theme::ICON),
            )
            .small(),
        )
        .on_hover_text(tip)
        .clicked();
    if clicked {
        reset();
    }
    clicked
}

/// Texto de una decisión que aún toma IEEStudio: en gris, para que se
/// distinga de lo que fijó el usuario.
pub fn proposed_text(ui: &egui::Ui) -> egui::WidgetText {
    RichText::new("Lo propone IEEStudio")
        .color(ui.visuals().weak_text_color())
        .into()
}

pub fn number(
    ui: &mut egui::Ui,
    value: &mut f64,
    speed: f64,
    min: f64,
    max: f64,
    suffix: &str,
) -> bool {
    ui.add(
        egui::DragValue::new(value)
            .speed(speed)
            .range(min..=max)
            .suffix(suffix),
    )
    .changed()
}

/// Dato opcional que empieza vacío y se escribe directo; nunca se propone un
/// valor.
pub fn optional_number(ui: &mut egui::Ui, value: &mut Option<f64>, suffix: &str) -> bool {
    let id = ui.next_auto_id();
    blank_number_at(ui, id, value, suffix, false)
}

/// Dato de placa que empieza vacío: nunca se propone un valor. Mientras no
/// se escriba queda `None` y el cálculo dice que falta. Acepta coma decimal.
pub fn blank_number(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    value: &mut Option<f64>,
    suffix: &str,
) -> bool {
    blank_number_at(
        ui,
        egui::Id::new(("dato-de-placa", id)),
        value,
        suffix,
        false,
    )
}

/// Como [`blank_number`], pero acepta cero: una potencia de 0 W es un dato,
/// no una falta (pendiente 19).
pub fn blank_number_or_zero(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    value: &mut Option<f64>,
    suffix: &str,
) -> bool {
    blank_number_at(
        ui,
        egui::Id::new(("dato-de-placa", id)),
        value,
        suffix,
        true,
    )
}

fn blank_number_at(
    ui: &mut egui::Ui,
    id: egui::Id,
    value: &mut Option<f64>,
    suffix: &str,
    zero: bool,
) -> bool {
    let parse = |text: &str| parse_number(text, zero);
    let rejected = |text: &str| rejected_number(text, zero);
    let shown = |v: &Option<f64>| v.map_or(String::new(), |x| format!("{x}"));
    let mut text = ui
        .data_mut(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| shown(value));
    let mut changed = false;
    ui.horizontal(|ui| {
        // Lo escrito que no se puede guardar se marca y se explica; nunca
        // se ignora en silencio (H-17).
        let rejection = rejected(&text);
        let mut edit = egui::TextEdit::singleline(&mut text)
            .desired_width(80.0)
            .hint_text("Sin dato");
        if rejection.is_some() {
            edit = edit.text_color(ui.visuals().error_fg_color);
        }
        let response = ui.add(edit);
        ui.label(suffix.trim());
        if response.changed() {
            if let Some(new) = parse(&text) {
                if new != *value {
                    *value = new;
                    changed = true;
                }
            }
        }
        if let Some(why) = rejected(&text) {
            ui.label(
                RichText::new(format!(
                    "{} {why}; se conserva {}",
                    icon::WARNING,
                    match value {
                        Some(v) => format!("{v}{suffix}"),
                        None => "sin dato".to_string(),
                    }
                ))
                .color(ui.visuals().error_fg_color)
                .size(crate::theme::SECONDARY),
            );
        }
        if response.has_focus() || rejected(&text).is_some() {
            // Mientras se edita, o si lo escrito no se pudo guardar, se
            // conserva el texto para que se vea qué se rechazó.
            ui.data_mut(|d| d.insert_temp(id, text.clone()));
        } else {
            // Fuera de edición se muestra el dato guardado, también tras
            // deshacer o abrir otro proyecto.
            ui.data_mut(|d| d.remove::<String>(id));
        }
    });
    changed
}

/// Lo escrito como número mayor que cero, o mayor o igual si `zero`:
/// `Some(None)` si está vacío, `None` si no se puede guardar. Acepta coma
/// decimal.
fn parse_number(text: &str, zero: bool) -> Option<Option<f64>> {
    let trimmed = text.trim().replace(',', ".");
    if trimmed.is_empty() {
        return Some(None);
    }
    trimmed
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite() && (*x > 0.0 || (zero && *x == 0.0)))
        .map(Some)
}

/// Por qué no se guarda lo escrito, o `None` si se puede guardar.
fn rejected_number(text: &str, zero: bool) -> Option<&'static str> {
    if parse_number(text, zero).is_some() {
        return None;
    }
    let trimmed = text.trim().replace(',', ".");
    Some(match trimmed.parse::<f64>() {
        Ok(x) if x.is_finite() && zero => "no puede ser negativo",
        Ok(x) if x.is_finite() => "debe ser mayor que cero",
        _ => "no es un número",
    })
}

/// Potencia de un motor, de las que trae su tabla (430-248 o 430-250).
pub fn motor_hp_combo(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    hp: &mut String,
    three_phase: bool,
) -> bool {
    let profile = ieestudio_rules::Profile::nom_001_sede_2012();
    let rows = if three_phase {
        &profile.three_phase_motors
    } else {
        &profile.single_phase_motors
    };
    let mut changed = false;
    let text = if hp.trim().is_empty() {
        "Elige la potencia".to_string()
    } else if rows.iter().any(|r| &r.hp == hp) {
        format!("{} hp", hp_label(hp))
    } else {
        format!("{} hp · fuera de tabla", hp_label(hp))
    };
    egui::ComboBox::from_id_salt(id)
        .selected_text(text)
        .height(320.0)
        .show_ui(ui, |ui| {
            for r in rows {
                let label = format!("{} hp · {} kW", hp_label(&r.hp), r.kw);
                if ui.selectable_label(hp == &r.hp, label).clicked() {
                    *hp = r.hp.clone();
                    changed = true;
                }
            }
        });
    changed
}

pub const MOTOR_TYPES: [(&str, MotorType); 4] = [
    ("Jaula de ardilla", MotorType::SquirrelCage),
    (
        "Diseño B de alta eficiencia",
        MotorType::DesignBEnergyEfficient,
    ),
    ("Rotor devanado", MotorType::WoundRotor),
    ("Síncrono", MotorType::Synchronous),
];

pub fn status_color(p: &Palette, status: Status) -> Color32 {
    match status {
        Status::Complies => p.ok,
        Status::Fails => p.bad,
        Status::NotEvaluated => p.warn,
    }
}

pub fn status_icon(status: Status) -> &'static str {
    match status {
        Status::Complies => icon::CHECK_CIRCLE,
        Status::Fails => icon::X_CIRCLE,
        Status::NotEvaluated => icon::CIRCLE_DASHED,
    }
}

/// Estado con ícono y texto: nunca solo color.
pub fn status_text(p: &Palette, status: Status) -> RichText {
    let label = match status {
        Status::Complies => "Cumple",
        Status::Fails => "No cumple",
        Status::NotEvaluated => "Sin evaluar",
    };
    RichText::new(format!("{} {label}", status_icon(status))).color(status_color(p, status))
}

/// Solo el ícono de estado, para columnas angostas y árboles.
pub fn status_glyph(p: &Palette, status: Status) -> RichText {
    RichText::new(status_icon(status)).color(status_color(p, status))
}

/// Color de relleno y borde de un estado: el rojo de texto es más claro en el
/// tema oscuro, así que los rellenos usan el rojo propio.
fn status_fill(p: &Palette, status: Status) -> Color32 {
    match status {
        Status::Fails => p.bad_fill,
        _ => status_color(p, status),
    }
}

/// Píldora de 20 px de alto con texto, fondo tenue y borde del mismo color.
/// Se pinta a mano para que su alto no dependa del renglón donde cae.
fn pill(ui: &mut egui::Ui, text: RichText, tint: Color32) -> egui::Response {
    let galley = egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Body,
    );
    let size = galley.size() + egui::vec2(12.0, 4.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        // Cápsula, como en la maqueta de R4.5.
        let radius = u8::MAX;
        ui.painter()
            .rect_filled(rect, radius, tint.gamma_multiply(0.12));
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, tint.gamma_multiply(0.4)),
            egui::StrokeKind::Inside,
        );
        ui.painter()
            .galley(rect.min + egui::vec2(6.0, 2.0), galley, tint);
    }
    response
}

/// Control segmentado: opciones de las que siempre hay una elegida, como el
/// juego de columnas o el filtro del cuadro. Devuelve `true` si cambió.
pub fn segmented<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    p: &Palette,
    value: &mut T,
    options: &[(T, &str, &str)],
) -> bool {
    let mut changed = false;
    egui::Frame::new()
        .fill(p.selected)
        .stroke(Stroke::new(1.0, p.line))
        .corner_radius(u8::MAX)
        .inner_margin(egui::Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (option, label, tip) in options {
                    let on = *value == *option;
                    let text = RichText::new(*label).color(if on { p.ink } else { p.ink2 });
                    let button = egui::Button::new(if on { text.family(semibold()) } else { text })
                        .fill(if on { p.raise } else { Color32::TRANSPARENT })
                        .stroke(Stroke::NONE)
                        .corner_radius(u8::MAX)
                        .min_size(egui::vec2(0.0, crate::theme::CONTROL_H - 2.0));
                    let response = ui.add(button);
                    let response = if tip.is_empty() {
                        response
                    } else {
                        response.on_hover_text(*tip)
                    };
                    if response.clicked() && !on {
                        *value = *option;
                        changed = true;
                    }
                }
            });
        });
    changed
}

/// Número pequeño en una píldora tenue, como los pendientes de Revisar.
pub fn count_badge(ui: &mut egui::Ui, color: Color32, n: usize) {
    let galley = ui.painter().layout_no_wrap(
        n.to_string(),
        egui::FontId::new(crate::theme::FOOT, semibold()),
        color,
    );
    let size = Vec2::new((galley.size().x + crate::theme::SP2).max(16.0), 16.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter()
        .rect_filled(rect, 8.0, color.gamma_multiply(0.16));
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, color);
}

/// Botón de la acción principal de una vista: el único amarillo.
pub fn primary_button(ui: &mut egui::Ui, p: &Palette, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(p.on_accent).family(semibold()))
            .fill(p.accent)
            .stroke(Stroke::NONE),
    )
}

/// Botón de la acción principal en una barra: el alto de las barras (28 px).
pub fn primary_bar_button(ui: &mut egui::Ui, p: &Palette, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(p.on_accent).family(semibold()))
            .fill(p.accent)
            .stroke(Stroke::NONE)
            .min_size(Vec2::new(0.0, crate::theme::BAR_CONTROL_H)),
    )
}

/// Etiqueta de estado: ícono, texto y color sobre un fondo tenue con borde.
/// Es la forma de mostrar un estado en tablas y tarjetas (R2).
pub fn status_chip(ui: &mut egui::Ui, p: &Palette, status: Status) -> egui::Response {
    pill(
        ui,
        status_text(p, status).size(crate::theme::SECONDARY),
        status_fill(p, status),
    )
}

/// Etiqueta de categoría o de elemento complementario, en lavanda: «Calibre
/// fijo», tipo de carga.
pub fn tag(ui: &mut egui::Ui, p: &Palette, text: &str) -> egui::Response {
    pill(
        ui,
        RichText::new(text)
            .size(crate::theme::SECONDARY)
            .color(p.lav_text),
        p.lav,
    )
}

/// El peor estado de una lista: no cumple > sin evaluar > cumple.
pub fn worst(statuses: impl IntoIterator<Item = Status>) -> Status {
    statuses
        .into_iter()
        .fold(Status::Complies, |acc, s| match (acc, s) {
            (Status::Fails, _) | (_, Status::Fails) => Status::Fails,
            (Status::NotEvaluated, _) | (_, Status::NotEvaluated) => Status::NotEvaluated,
            _ => Status::Complies,
        })
}

pub fn muted(p: &Palette, text: impl Into<String>) -> RichText {
    RichText::new(text).color(p.ink2)
}

pub fn strong(text: impl Into<String>) -> RichText {
    RichText::new(text).family(semibold())
}

/// Encabezado de sección dentro de un panel.
/// Encabezado de un grupo de campos: tipo oración, en secundario. Los
/// renglones de [`property`] que siguen forman un grupo compacto sobre la
/// superficie elevada, con divisores discretos entre renglones.
pub fn section(ui: &mut egui::Ui, p: &Palette, title: &str) {
    ui.add_space(crate::theme::SP3);
    ui.label(
        RichText::new(title)
            .size(crate::theme::SECONDARY)
            .color(p.ink2)
            .family(semibold()),
    );
    ui.add_space(crate::theme::SP1);
    let rect = ui.max_rect();
    let group = OpenGroup {
        shape: ui.painter().add(egui::Shape::Noop),
        top: ui.cursor().top(),
        left: rect.left(),
        right: rect.right(),
        rows: 0,
        pass: ui.ctx().cumulative_pass_nr(),
    };
    ui.ctx().data_mut(|d| d.insert_temp(group_key(ui), group));
}

/// Termina el grupo de campos abierto: lo que sigue ya no se agrupa.
pub fn end_group(ui: &mut egui::Ui) {
    let key = group_key(ui);
    ui.ctx().data_mut(|d| d.remove::<OpenGroup>(key));
}

/// Grupo de campos abierto en una capa de la ventana.
#[derive(Debug, Clone, Copy)]
struct OpenGroup {
    /// Lugar reservado para el fondo, detrás de los renglones.
    shape: egui::layers::ShapeIdx,
    top: f32,
    left: f32,
    right: f32,
    rows: u32,
    /// Cuadro en que se abrió: un grupo no pasa de un cuadro al siguiente.
    pass: u64,
}

fn group_key(ui: &egui::Ui) -> egui::Id {
    egui::Id::new("grupo-de-campos").with(ui.layer_id())
}

/// El grupo abierto, si este renglón le pertenece: abierto en este cuadro y
/// dibujado en su misma columna.
fn open_group(ui: &egui::Ui) -> Option<OpenGroup> {
    let group: OpenGroup = ui.ctx().data(|d| d.get_temp(group_key(ui)))?;
    let left = ui.max_rect().left();
    (group.pass == ui.ctx().cumulative_pass_nr() && (left - group.left).abs() < 1.0)
        .then_some(group)
}

/// Procedencia de un valor en el panel de propiedades.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Lo calculó IEEStudio.
    Calculated,
    /// IEEStudio lo propone; el usuario puede fijar otro.
    Proposed,
    /// Lo fijó el usuario; IEEStudio lo verifica y no lo cambia.
    Fixed,
}

pub fn source_badge(ui: &mut egui::Ui, p: &Palette, source: Source) {
    let (text, color, tip) = match source {
        Source::Calculated => (
            "calculado",
            p.ink3,
            "Resultado de IEEStudio con los datos y las tablas del perfil.",
        ),
        Source::Proposed => (
            "propuesto",
            p.info,
            "El menor valor que cumple. Es una propuesta: puedes fijar otro y se verificará.",
        ),
        Source::Fixed => (
            "fijado por ti",
            p.lav_text,
            "Lo decidiste tú. IEEStudio lo verifica, nunca lo cambia.",
        ),
    };
    egui::Frame::new()
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.6)))
        .corner_radius(crate::theme::RADIUS_CONTROL)
        .inner_margin(egui::Margin::symmetric(4, 0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(crate::theme::FOOT).color(color));
        })
        .response
        .on_hover_text(tip);
}

/// Fila de propiedad: etiqueta a la izquierda, valor o control a la derecha.
pub fn property(
    ui: &mut egui::Ui,
    p: &Palette,
    label: &str,
    add: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let Some(mut group) = open_group(ui) else {
        return ui
            .horizontal(|ui| {
                ui.set_min_height(crate::theme::row_height(ui.ctx()));
                fixed_label(ui, p, label);
                add(ui);
            })
            .response;
    };
    let pad = crate::theme::SP3;
    let top = ui.cursor().top();
    if group.rows > 0 {
        ui.painter().hline(
            (group.left + pad)..=group.right,
            top,
            Stroke::new(1.0, p.hair),
        );
    }
    let response = ui
        .horizontal(|ui| {
            ui.set_max_width(layout_remaining(ui.available_width(), pad));
            ui.set_min_height(crate::theme::row_height(ui.ctx()));
            ui.add_space(pad);
            fixed_label(ui, p, label);
            add(ui);
        })
        .response;
    // El fondo crece con cada renglón; el último fija su tamaño.
    group.rows += 1;
    let bottom = response.rect.bottom() + 2.0;
    let rect = egui::Rect::from_min_max(
        egui::pos2(group.left, group.top - 2.0),
        egui::pos2(group.right, bottom),
    );
    ui.painter().set(
        group.shape,
        egui::epaint::RectShape::new(
            rect,
            crate::theme::RADIUS_CARD,
            p.raise,
            Stroke::new(1.0, p.line),
            egui::StrokeKind::Inside,
        ),
    );
    ui.ctx().data_mut(|d| d.insert_temp(group_key(ui), group));
    response
}

fn layout_remaining(available: f32, used: f32) -> f32 {
    crate::layout::remaining(available, used)
}

/// Etiqueta de ancho fijo, alineada a la izquierda, para formar columnas.
pub fn fixed_label(ui: &mut egui::Ui, p: &Palette, label: &str) {
    ui.allocate_ui_with_layout(
        egui::vec2(124.0, 20.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_width(124.0);
            ui.add(egui::Label::new(muted(p, label)).truncate());
        },
    );
}

/// Grupo del procedimiento al que pertenece un paso.
fn step_group(title: &str) -> &'static str {
    if title.starts_with("Carga") {
        "Carga (artículo 220)"
    } else if title.starts_with("Corriente") {
        "Corriente"
    } else if title.starts_with("Interruptor") || title.starts_with("Relevador") {
        "Protección"
    } else if matches!(
        title,
        "Ampacidad del conductor" | "Verificación del conductor" | "Puesta a tierra de equipos"
    ) {
        "Conductor y puesta a tierra"
    } else if title.starts_with("Tubería") {
        "Tubería"
    } else {
        "Caída de tensión"
    }
}

/// Procedimiento agrupado en secciones contraíbles. Cada paso muestra la
/// fórmula, los valores sustituidos, la nota y su referencia normativa.
pub fn steps_ui(
    ui: &mut egui::Ui,
    p: &Palette,
    id: impl std::hash::Hash + std::fmt::Debug + Copy,
    steps: &[Step],
    open: Option<bool>,
) {
    let mut groups: Vec<(&str, Vec<(usize, &Step)>)> = Vec::new();
    for (i, step) in steps.iter().enumerate() {
        let g = step_group(&step.title);
        match groups.iter_mut().find(|(name, _)| *name == g) {
            Some((_, list)) => list.push((i, step)),
            None => groups.push((g, vec![(i, step)])),
        }
    }
    for (name, list) in groups {
        let header = egui::CollapsingHeader::new(strong(name))
            .id_salt((id, name))
            .default_open(true)
            .open(open);
        header.show(ui, |ui| {
            for (i, step) in list {
                ui.horizontal_top(|ui| {
                    ui.add_sized(
                        [22.0, 18.0],
                        egui::Label::new(
                            RichText::new(format!("{}", i + 1))
                                .family(semibold())
                                .color(p.accent_text),
                        ),
                    );
                    ui.vertical(|ui| {
                        ui.label(strong(&step.title));
                        if let Some(formula) = &step.formula {
                            ui.label(RichText::new(formula).monospace().color(p.ink2));
                        }
                        ui.label(RichText::new(&step.substitution).monospace());
                        if let Some(note) = &step.note {
                            ui.label(muted(p, note));
                        }
                        if let Some(cite) = ieestudio_rules::cite_all(&step.references) {
                            ui.label(
                                RichText::new(format!("{} {cite}", icon::BOOK_OPEN))
                                    .size(crate::theme::ICON)
                                    .color(p.info),
                            );
                        }
                    });
                });
                ui.add_space(crate::theme::SP2);
            }
        });
    }
}

/// Mensaje centrado para un panel sin contenido.
pub fn empty_state(ui: &mut egui::Ui, p: &Palette, glyph: &str, title: &str, hint: &str) {
    ui.with_layout(Layout::top_down(Align::Center), |ui| {
        ui.add_space(ui.available_height() * 0.3);
        ui.label(
            RichText::new(glyph)
                .size(crate::theme::ICON_BAR)
                .color(p.ink3),
        );
        ui.label(strong(title).color(p.ink2));
        ui.label(muted(p, hint));
    });
}

/// Los tres niveles del veredicto, con su explicación al pasar el cursor.
/// Marca de un nivel del veredicto: punto relleno del color de su estado, o
/// anillo vacío para la aprobación profesional (`None`).
fn status_dot(ui: &mut egui::Ui, p: &Palette, color: Option<Color32>) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
    match color {
        Some(c) => {
            ui.painter().circle_filled(rect.center(), 3.5, c);
        }
        None => {
            ui.painter()
                .circle_stroke(rect.center(), 3.0, Stroke::new(1.5, p.ink3));
        }
    }
}

pub fn verdict_chips(ui: &mut egui::Ui, p: &Palette, verdict: &Verdict) {
    let lines = verdict.lines("NOM-001-SEDE-2012");
    let short = [
        match verdict.calculation {
            Calculation::Complete => "Cálculo completo",
            Calculation::Incomplete => "Cálculo incompleto",
        },
        match verdict.compliance {
            // Siempre «en lo evaluado» (decisión 0029, D-6).
            Compliance::Conforms => "Conforme en lo evaluado",
            Compliance::DoesNotConform => "No conforme en lo evaluado",
            Compliance::InvalidData => "Datos inválidos",
            Compliance::Incomplete => "Evaluación incompleta",
        },
        "Aprobación profesional pendiente",
    ];
    // Se lee siempre cálculo · verificación · aprobación: en un renglón de
    // derecha a izquierda se agregan al revés.
    let right_to_left = ui.layout().main_dir() == egui::Direction::RightToLeft;
    let order: Vec<usize> = if right_to_left {
        vec![2, 1, 0]
    } else {
        vec![0, 1, 2]
    };
    for i in order {
        let (level, status, detail) = &lines[i];
        if !right_to_left && i > 0 {
            ui.add_space(crate::theme::SP2);
        }
        // Discreta pero sin perder el significado: cálculo y cumplimiento
        // llevan un punto del color de su estado; la aprobación profesional,
        // un anillo vacío, porque la da el ingeniero y nunca el programa.
        let text = RichText::new(short[i])
            .size(crate::theme::SECONDARY)
            .color(p.ink2);
        let mark = if i == 2 {
            None
        } else {
            Some(status_color(p, *status))
        };
        // La marca y su texto van juntos: nunca se parten en dos renglones.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = crate::theme::SP1;
            if right_to_left {
                ui.label(text);
                status_dot(ui, p, mark);
            } else {
                status_dot(ui, p, mark);
                ui.label(text);
            }
        })
        .response
        .on_hover_text(format!("{level}: {detail}"));
        if right_to_left && i > 0 {
            ui.add_space(crate::theme::SP2);
        }
    }
}

/// Primera letra en mayúscula.
pub fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Tensión de una conexión en un sistema, si la tiene.
pub fn connection_voltage(kind: CircuitKind, system: System) -> Option<f64> {
    match kind {
        CircuitKind::LineToNeutral => system.line_to_neutral_v,
        CircuitKind::LineToLine | CircuitKind::ThreePhase => system.line_to_line_v,
    }
}

/// Conexión con su tensión: `1F · 127 V`, `2F · 220 V`, `3F · 220 V`.
pub fn connection_label(kind: CircuitKind, system: System) -> String {
    match connection_voltage(kind, system) {
        Some(v) => format!("{}F · {v:.0} V", kind.poles()),
        None => format!("{}F", kind.poles()),
    }
}

/// Elige la conexión de un tramo entre las que su sistema y su tablero
/// tienen. Si solo hay una, se muestra y no se pregunta. Una conexión
/// guardada que ya no existe se ve marcada hasta que se elige otra.
pub fn connection_picker(
    ui: &mut egui::Ui,
    p: &Palette,
    kind: &mut CircuitKind,
    system: System,
    allowed: &[CircuitKind],
) -> bool {
    if allowed == [*kind] {
        ui.label(connection_label(*kind, system))
            .on_hover_text("Es la única conexión que hay aquí.");
        return false;
    }
    // Donde los botones no caben (un panel angosto), la misma elección
    // como lista.
    if ui.available_width() < 78.0 * allowed.len() as f32 && allowed.contains(kind) {
        return connection_combo(ui, "conexion-angosta", kind, system, allowed);
    }
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for &option in allowed {
            let on = *kind == option;
            let button = egui::Button::selectable(on, connection_label(option, system));
            if ui.add(button).clicked() && !on {
                *kind = option;
                changed = true;
            }
        }
        if !allowed.contains(kind) {
            ui.add_space(crate::theme::SP2);
            ui.label(
                RichText::new(format!(
                    "{} {}",
                    icon::WARNING,
                    label_of(&KINDS, *kind)
                ))
                .color(p.bad),
            )
            .on_hover_text(
                "Esta conexión no existe en el sistema o en el tablero que alimenta este tramo. Elige una de las disponibles.",
            );
        }
    });
    changed
}

/// La misma elección que [`connection_picker`], como lista, para donde no
/// caben los botones.
pub fn connection_combo(
    ui: &mut egui::Ui,
    id: &str,
    kind: &mut CircuitKind,
    system: System,
    allowed: &[CircuitKind],
) -> bool {
    if allowed == [*kind] {
        ui.label(connection_label(*kind, system))
            .on_hover_text("Es la única conexión que tiene este sistema.");
        return false;
    }
    let mut changed = false;
    egui::ComboBox::from_id_salt(id)
        .selected_text(connection_label(*kind, system))
        .show_ui(ui, |ui| {
            for &option in allowed {
                changed |= ui
                    .selectable_value(kind, option, connection_label(option, system))
                    .changed();
            }
        });
    changed
}

/// Letras de las fases de un circuito: `A`, `AB`, `ABC`.
pub fn phase_letters(phases: &[Phase]) -> String {
    phases
        .iter()
        .map(|phase| match phase {
            Phase::A => 'A',
            Phase::B => 'B',
            Phase::C => 'C',
        })
        .collect()
}

/// Elige a qué fases del tablero se conecta un circuito. Solo pregunta
/// cuando hay más de una forma válida; si la conexión ocupa todas las fases
/// del tablero, las muestra y deja el dato correcto.
pub fn phase_picker(
    ui: &mut egui::Ui,
    phases: &mut Vec<Phase>,
    panel: CircuitKind,
    circuit: CircuitKind,
) -> bool {
    let choices = ieestudio_project::connection::phase_choices(panel, circuit);
    let same = |a: &[Phase], b: &[Phase]| a.len() == b.len() && a.iter().all(|x| b.contains(x));
    match choices.as_slice() {
        [] => {
            ui.label("—");
            false
        }
        [only] => {
            ui.label(phase_letters(only))
                .on_hover_text("Ocupa todas las fases del tablero.");
            if same(phases, only) {
                false
            } else {
                *phases = only.clone();
                true
            }
        }
        _ => {
            let mut changed = false;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for choice in &choices {
                    let on = same(phases, choice);
                    let button = egui::Button::selectable(on, phase_letters(choice));
                    if ui.add(button).clicked() && !on {
                        *phases = choice.clone();
                        changed = true;
                    }
                }
            });
            changed
        }
    }
}

/// Cómo se obtuvo un resultado: datos, hipótesis, lo que contribuye, lo que
/// falta y los problemas, plegado. El mismo formato en todas las pantallas.
pub fn trace_ui(
    ui: &mut egui::Ui,
    p: &crate::theme::Palette,
    salt: impl std::hash::Hash + std::fmt::Debug,
    trace: &ieestudio_project::evaluation::Trace,
) {
    use egui::RichText;
    egui::CollapsingHeader::new(
        RichText::new(format!("Cómo se obtuvo · {}", trace.evaluation.label()))
            .size(crate::theme::SECONDARY)
            .color(p.ink2),
    )
    .id_salt(("traza", salt))
    .show(ui, |ui| {
        for (title, items) in trace.sections() {
            let color = match title {
                "Falta" => p.warn,
                "Problemas" => p.bad,
                _ => p.ink2,
            };
            ui.label(
                RichText::new(title)
                    .size(crate::theme::SECONDARY)
                    .strong()
                    .color(color),
            );
            for item in items {
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("• {item}")).size(crate::theme::SECONDARY),
                    )
                    .wrap(),
                );
            }
            ui.add_space(2.0);
        }
    });
}

/// Primera verificación que impide que el tramo cumpla: la que no cumple, o
/// si no hay, la que quedó sin evaluar.
pub fn main_problem(item: &ieestudio_project::RunResult) -> Option<&ieestudio_project::Check> {
    item.checks
        .iter()
        .find(|c| c.status == Status::Fails)
        .or_else(|| {
            item.checks
                .iter()
                .find(|c| c.status == Status::NotEvaluated)
        })
}

/// El calibre que propone IEEStudio cuando el usuario fijó otro.
pub fn proposed_instead(item: &ieestudio_project::RunResult) -> Option<ieestudio_core::Size> {
    let run = item.run.as_ref()?;
    match &run.recommended_size {
        Some(rec) if run.forced && rec != &run.size => Some(rec.clone()),
        _ => None,
    }
}

/// El calibre propuesto como arreglo de un problema del tramo. Una tubería
/// compartida sin evaluar no se arregla cambiando el calibre (decisión 0035):
/// para ella no se ofrece.
pub fn proposed_fix(
    item: &ieestudio_project::RunResult,
    problem: &ieestudio_project::Check,
) -> Option<ieestudio_core::Size> {
    if problem.is_shared_raceway() {
        None
    } else {
        proposed_instead(item)
    }
}

/// Un texto como oración: con mayúscula inicial y punto final.
pub fn sentence(text: &str) -> String {
    capitalize(text.trim_end_matches('.')) + "."
}

pub fn page_title(ui: &mut egui::Ui, p: &Palette, title: &str, subtitle: &str) {
    ui.label(strong(title).size(crate::theme::TITLE));
    ui.add_space(2.0);
    ui.label(muted(p, subtitle));
    ui.add_space(crate::theme::SP4);
}

pub fn label_caps(ui: &mut egui::Ui, p: &Palette, text: &str) {
    ui.label(
        RichText::new(text)
            .size(crate::theme::FOOT)
            .color(p.ink2)
            .family(semibold()),
    );
}

/// Tarjeta seleccionable: título y una línea debajo.
pub fn choice(
    ui: &mut egui::Ui,
    p: &Palette,
    on: bool,
    title: &str,
    sub: &str,
    width: f32,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 62.0), Sense::click());
    let hovered = response.hovered();
    ui.painter().rect(
        rect,
        7.0,
        if on || hovered { p.raise } else { p.panel },
        egui::Stroke::new(
            if on { 1.5 } else { 1.0 },
            if on {
                p.accent
            } else if hovered {
                p.ink3
            } else {
                p.line
            },
        ),
        egui::StrokeKind::Inside,
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(14.0, 11.0)))
            .layout(Layout::top_down(Align::Min)),
    );
    child.label(strong(title));
    child.label(muted(p, sub).size(crate::theme::SECONDARY));
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// Columna centrada de ancho máximo, para formularios.
pub fn centered(ui: &mut egui::Ui, max_width: f32, add: impl FnOnce(&mut egui::Ui)) {
    let width = ui.available_width().min(max_width).max(0.0);
    let left = ((ui.available_width() - width) / 2.0).max(0.0);
    ui.horizontal_top(|ui| {
        ui.add_space(left);
        ui.vertical(|ui| {
            ui.set_width(width);
            add(ui);
        });
    });
}

pub fn text_field(
    ui: &mut egui::Ui,
    p: &Palette,
    label: &str,
    value: &mut String,
    hint: &str,
) -> bool {
    let mut changed = false;
    ui.vertical(|ui| {
        label_caps(ui, p, label);
        changed = ui
            .add(
                egui::TextEdit::singleline(value)
                    .hint_text(hint)
                    .desired_width(f32::INFINITY)
                    .margin(egui::Margin::symmetric(8, 8)),
            )
            .changed();
    });
    changed
}

/// `1,800`: miles con coma, sin decimales.
pub fn thousands(value: f64) -> String {
    let digits = format!("{:.0}", value.abs());
    let mut out = String::new();
    for (k, ch) in digits.chars().enumerate() {
        if k > 0 && (digits.len() - k) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if value < 0.0 {
        format!("-{out}")
    } else {
        out
    }
}

/// Interruptor de encendido y apagado, para opciones de alcance. Responde
/// al clic; quien lo usa decide qué pasa.
pub fn switch(ui: &mut egui::Ui, p: &Palette, on: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(34.0, 18.0), Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, 9.0, if on { p.accent } else { p.line });
    let x = if on {
        rect.right() - 9.0
    } else {
        rect.left() + 9.0
    };
    painter.circle_filled(
        egui::pos2(x, rect.center().y),
        6.5,
        if on { p.on_accent } else { p.ink2 },
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_positive(text: &str) -> Option<Option<f64>> {
        parse_number(text, false)
    }

    fn rejected(text: &str) -> Option<&'static str> {
        rejected_number(text, false)
    }

    fn first_problem(
        result: &ieestudio_project::ProjectResult,
        id: &str,
    ) -> ieestudio_project::RunResult {
        result
            .panels
            .iter()
            .flat_map(|p| p.circuits.iter())
            .find(|c| c.id == id)
            .cloned()
            .unwrap_or_else(|| panic!("no está {id}"))
    }

    /// Fase 0.1: con la tubería compartida sin evaluar no se ofrece el
    /// calibre propuesto como arreglo; en los demás casos, sí.
    #[test]
    fn a_shared_raceway_is_not_fixed_with_the_proposed_size() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/fase-0/c1-tuberia-compartida.iees");
        let project =
            ieestudio_project::Project::from_json(&std::fs::read_to_string(path).unwrap()).unwrap();
        let result = ieestudio_project::calculate(&project).unwrap();
        let a1 = first_problem(&result, "A-1");
        let problem = main_problem(&a1).unwrap();
        assert!(problem.is_shared_raceway(), "{problem:?}");
        // El tramo sí tiene un calibre propuesto, pero no es el arreglo.
        assert!(proposed_instead(&a1).is_some());
        assert_eq!(proposed_fix(&a1, problem), None);

        // La casa de ejemplo: C-04 no cumple y se le ofrece el propuesto.
        let house = ieestudio_project::example::house();
        let result = ieestudio_project::calculate(&house).unwrap();
        let c04 = first_problem(&result, "C-04");
        let problem = main_problem(&c04).unwrap();
        assert!(!problem.is_shared_raceway());
        assert!(proposed_fix(&c04, problem).is_some());
    }

    /// H-17: lo que no se guarda dice por qué.
    #[test]
    fn rejected_values_say_why() {
        assert_eq!(rejected(""), None);
        assert_eq!(rejected("2,5"), None);
        assert_eq!(rejected("0"), Some("debe ser mayor que cero"));
        assert_eq!(rejected("-3"), Some("debe ser mayor que cero"));
        assert_eq!(rejected("tres"), Some("no es un número"));
        assert_eq!(parse_positive("2,5"), Some(Some(2.5)));
        assert_eq!(parse_positive(" "), Some(None));
        assert_eq!(parse_positive("0"), None);
    }

    #[test]
    fn a_power_can_be_zero_but_not_negative() {
        assert_eq!(parse_number("0", true), Some(Some(0.0)));
        assert_eq!(parse_number("", true), Some(None));
        assert_eq!(rejected_number("0", true), None);
        assert_eq!(rejected_number("-5", true), Some("no puede ser negativo"));
        assert_eq!(rejected_number("0", false), Some("debe ser mayor que cero"));
    }
}
