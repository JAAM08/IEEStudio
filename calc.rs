//! Cálculo del proyecto completo: cada circuito, cada alimentador y el
//! cuadro de cargas de cada tablero.

use std::collections::HashMap;

use ieestudio_core::{CircuitKind, Error, Size, System};
use ieestudio_electrical::conduit::{size_conduit, ConductorGroup, ConduitInput, Covering};
use ieestudio_electrical::current::{design_current, nominal_current};
use ieestudio_electrical::sizing::{
    check_conductor, equipment_grounding, select_conductor, standard_rating_at_least, Governing,
    SizingInput, VoltageDropLimit,
};
use ieestudio_electrical::voltage_drop::{voltage_drop, VoltageDropInput};
use serde::Serialize;

use crate::demand::{feeder_demand, outlet_check, AreaMinimum, DemandLine, Groups};
use crate::model::{MinimumLighting, Overrides, Panel, Phase, Project, Settings};
use crate::motors::{motor_circuit, MotorCircuit};
use crate::procedure::{
    conductor_steps, conduit_step, cumulative_step, current_step, drop_steps, ConductorData, Step,
};
use crate::verdict::{Outcome, Verdict};
use ieestudio_rules::{Profile, Rule, RuleReference};

/// Resultado de una comprobación o de un elemento completo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Status {
    /// Se evaluó con todos los datos y está dentro del límite.
    Complies,
    /// Se evaluó y no cumple.
    Fails,
    /// Falta un dato o la regla aún no está implementada.
    NotEvaluated,
}

impl Status {
    /// Etiqueta en español para mostrar al usuario.
    pub fn label(self) -> &'static str {
        match self {
            Status::Complies => "Cumple",
            Status::Fails => "No cumple",
            Status::NotEvaluated => "Sin evaluar",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Check {
    pub name: String,
    pub status: Status,
    pub detail: String,
    /// Dónde lo establece la norma.
    pub references: Vec<RuleReference>,
}

/// Inicio del detalle de la verificación «Tubería» de una tubería compartida
/// (decisión 0035).
const SHARED_RACEWAY: &str = "la tubería es compartida";

impl Check {
    /// Se completa en obra con la placa del equipo instalado (decisión
    /// 0044): sigue pendiente, pero no es un dato que se olvidó capturar.
    pub fn is_on_site(&self) -> bool {
        self.status == Status::NotEvaluated && self.detail.starts_with(crate::motors::ON_SITE)
    }

    /// La ocupación quedó sin evaluar porque la tubería es compartida con
    /// conductores de otros circuitos (decisión 0035). Cambiar el calibre del
    /// tramo no la resuelve.
    pub fn is_shared_raceway(&self) -> bool {
        self.name == "Tubería"
            && self.status == Status::NotEvaluated
            && self.detail.starts_with(SHARED_RACEWAY)
    }

    /// Agrega las referencias normativas de las reglas que verifica.
    fn cite(mut self, profile: &Profile, rules: &[Rule]) -> Self {
        self.references = rules.iter().map(|&r| profile.reference(r)).collect();
        self
    }
}

pub(crate) fn check(name: &str, passes: bool, detail: String) -> Check {
    let status = if passes {
        Status::Complies
    } else {
        Status::Fails
    };
    Check {
        name: name.to_string(),
        status,
        detail,
        references: vec![],
    }
}

fn overall(checks: &[Check]) -> Status {
    if checks.iter().any(|c| c.status == Status::Fails) {
        Status::Fails
    } else if checks.iter().any(|c| c.status == Status::NotEvaluated) {
        Status::NotEvaluated
    } else {
        Status::Complies
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConduitChoice {
    /// Número de tubos iguales: uno por juego de conductores en paralelo.
    pub count: u32,
    pub conduit_type: String,
    pub metric_designator: u32,
    pub trade_size: String,
    pub fill_percent: f64,
    pub conductor_area_mm2: f64,
}

impl ConduitChoice {
    /// Tamaño para tablas angostas: `16 mm`, o `2×78 mm` con varios tubos.
    pub fn short_label(&self) -> String {
        if self.count > 1 {
            format!("{}×{} mm", self.count, self.metric_designator)
        } else {
            format!("{} mm", self.metric_designator)
        }
    }

    /// Tipo y tamaño: `EMT 16 mm`, o `2 × EMT 78 mm` con varios tubos.
    pub fn label(&self) -> String {
        if self.count > 1 {
            format!(
                "{} × {} {} mm",
                self.count, self.conduit_type, self.metric_designator
            )
        } else {
            format!("{} {} mm", self.conduit_type, self.metric_designator)
        }
    }
}

/// Valores calculados de un tramo: circuito derivado o alimentador.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Run {
    pub nominal_a: f64,
    pub design_a: f64,
    pub breaker_a: f64,
    /// El interruptor lo fijó el usuario.
    pub breaker_forced: bool,
    pub poles: u32,
    pub length_m: f64,
    pub size: Size,
    /// El calibre lo fijó el usuario.
    pub forced: bool,
    /// Calibre que propone el programa. `None` si ninguno cumple.
    pub recommended_size: Option<Size>,
    /// Criterio que determinó el calibre propuesto.
    pub governing: Option<String>,
    pub conductors_per_phase: u32,
    /// Material del conductor y de la canalización: con el calibre y la
    /// longitud dan su impedancia (Tabla 9) para la falla de cada tablero
    /// (decisión 0031).
    pub material: ieestudio_core::Material,
    pub raceway: ieestudio_core::RacewayMaterial,
    /// Conductores de fase y neutro en el tramo, sin el de puesta a tierra.
    pub conductor_count: u32,
    /// Los conductores en paralelo los propuso el programa.
    pub parallel_auto: bool,
    pub current_carrying_conductors: u32,
    pub allowable_ampacity_a: f64,
    /// Factor de corrección de la ampacidad: temperatura ambiente por
    /// agrupamiento (310-15(b)(2)(a) y 310-15(b)(3)(a)).
    pub correction_factor: f64,
    /// Temperatura de la columna de terminales, en °C (110-14(c)).
    pub terminal_c: f64,
    pub grounding_size: Size,
    pub conduit: Option<ConduitChoice>,
    pub drop_v: f64,
    pub drop_percent: f64,
    /// Caída acumulada desde la fuente hasta el final de este tramo.
    pub cumulative_drop_percent: f64,
    /// Procedimiento paso a paso de este tramo.
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RunResult {
    pub id: String,
    pub name: String,
    /// Estado del cálculo propio del tramo: carga, conductor, protección,
    /// caída, tierra y tubería. La capacidad interruptiva de su interruptor
    /// no entra aquí: es una verificación del tablero donde está instalado.
    pub status: Status,
    /// Carga del tramo, en watts. `None` si no se conoce: falta o es inválida
    /// la potencia de alguna carga (pendiente 19). Nunca se muestra un cero.
    pub load_w: Option<f64>,
    pub run: Option<Run>,
    pub checks: Vec<Check>,
    /// Capacidad interruptiva del interruptor contra la falla de las barras
    /// de donde sale. `None` sin datos de la fuente (fuera de alcance) o si
    /// el tramo no se calculó. Se resume por tablero en
    /// [`crate::fault::FaultStudy::groups`].
    pub interrupting: Option<Check>,
    /// No se calculó porque un dato es inválido (no porque falte): cuenta
    /// como «dato inválido» en el dictamen (decisión 0029, D-6).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub invalid_data: bool,
}

impl RunResult {
    /// Todas las verificaciones del tramo, incluida la de capacidad
    /// interruptiva.
    pub fn all_checks(&self) -> impl Iterator<Item = &Check> {
        self.checks.iter().chain(self.interrupting.as_ref())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PanelResult {
    pub id: String,
    pub name: String,
    /// Carga conectada, incluidos los tableros que alimenta.
    pub connected_w: f64,
    /// Por qué no se conoce la carga del tablero: falta o es inválida la
    /// potencia de algún circuito suyo o de los tableros que alimenta
    /// (pendiente 19). Con ella, `connected_w`, `demanded_w`, `demanded_va`
    /// y `demand` son sumas parciales que no se muestran como la carga.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub load_unknown: Option<String>,
    /// Factor de demanda resultante: carga calculada entre conectada.
    pub demand_factor: f64,
    pub demanded_w: f64,
    /// Carga calculada del alimentador, en VA (artículo 220).
    pub demanded_va: f64,
    /// Renglones de la carga calculada: grupo, conectada, factor y calculada.
    pub demand: Vec<DemandLine>,
    pub power_factor: f64,
    /// Carga conectada por fase, en VA: A, B y C.
    pub phase_va: [f64; 3],
    /// Desbalance entre fases, en porciento. `None` si no se asignaron fases.
    pub imbalance_percent: Option<f64>,
    /// Alimentador; con transformador, su primario.
    pub feeder: RunResult,
    /// Datos del transformador, si el tablero se alimenta de uno.
    pub transformer: Option<TransformerResult>,
    /// Conductores del secundario del transformador al tablero.
    pub secondary: Option<RunResult>,
    pub circuits: Vec<RunResult>,
    /// Corriente de falla estimada en sus barras (decisiones 0023, 0026 y 0028).
    /// `None` si no se pudo estimar: la causa está en `fault_issue`.
    pub fault: Option<crate::fault::BusFault>,
    /// Por qué no hay corriente de falla en sus barras.
    pub fault_issue: Option<crate::fault::FaultIssue>,
    /// Cómo se obtuvo la falla de sus barras, o qué falta. `None` si está
    /// fuera de alcance.
    pub fault_trace: Option<crate::evaluation::Trace>,
}

impl PanelResult {
    /// Alimentador, secundario y circuitos, en orden.
    pub fn runs(&self) -> impl Iterator<Item = &RunResult> {
        std::iter::once(&self.feeder)
            .chain(self.secondary.as_ref())
            .chain(&self.circuits)
    }
}

/// Corrientes nominales y carga de un transformador.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TransformerResult {
    /// `None` mientras no se capture su potencia.
    pub kva: Option<f64>,
    pub primary_a: Option<f64>,
    pub secondary_a: Option<f64>,
    /// Carga calculada en porciento de su capacidad. `None` sin potencia o
    /// sin la carga del tablero.
    pub load_percent: Option<f64>,
}

/// Conductor al electrodo de puesta a tierra, según el mayor conductor de la
/// acometida (Tabla 250-66).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ElectrodeConductor {
    /// De cobre.
    pub size: Size,
    /// La alternativa de aluminio.
    pub aluminum_size: Size,
    /// El conductor de acometida del que sale: `2 × 300 kcmil de cobre`.
    pub service: String,
    pub step: Step,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProjectResult {
    pub project: String,
    pub profile: String,
    pub panels: Vec<PanelResult>,
    pub complies: usize,
    pub fails: usize,
    pub not_evaluated: usize,
    /// Avisos que no cambian el estado de ningún elemento.
    pub warnings: Vec<String>,
    /// Conductor al electrodo de puesta a tierra de la acometida (250-66).
    pub grounding_electrode: Option<ElectrodeConductor>,
    /// Cálculo, verificación normativa y aprobación profesional, por separado.
    pub verdict: Verdict,
    /// Corriente de falla estimada y aportación de motores. `None` si nada
    /// se puede evaluar: la capacidad interruptiva queda fuera de alcance.
    pub fault: Option<crate::fault::FaultStudy>,
    /// Circuitos de «Otra carga» cuyo nombre parece de un motor o de un aire
    /// acondicionado.
    pub kind_hints: Vec<crate::review::KindHint>,
    /// Circuitos con nombre de motor que el usuario confirmó como otra
    /// carga: no aportan a la falla.
    pub confirmed_general: Vec<String>,
    /// Transformadores intermedios que pueden ser el de la acometida
    /// capturado otra vez.
    pub duplicate_flags: Vec<crate::review::DuplicateFlag>,
}

/// Corriente de un tramo que ya resolvió quien llama: circuitos de motor o de
/// compresor y alimentadores con motores.
pub(crate) struct Given {
    pub nominal_a: f64,
    pub design_a: f64,
    /// Interruptor propuesto. `None` toma el normalizado igual o inmediato
    /// superior a la corriente de diseño.
    pub breaker_a: Option<f64>,
    /// Circuito derivado de motor: el conductor se protege según el artículo 430.
    pub motor_protection: bool,
    /// Pasos de corriente, diseño e interruptor.
    pub steps: Vec<Step>,
    pub ampacity_rules: Vec<Rule>,
    /// Alimentador con motores: interruptor máximo según 430-62.
    pub feeder_motor_limit_a: Option<f64>,
}

struct RunSpec<'a> {
    kind: CircuitKind,
    power_w: f64,
    power_factor: f64,
    continuous_fraction: f64,
    length_m: f64,
    has_neutral: bool,
    overrides: &'a Overrides,
    drop_limit_percent: f64,
    /// Regla del límite de caída: derivado o alimentador.
    drop_rule: Rule,
    upstream_drop_percent: f64,
    given: Option<Given>,
    /// Caída de tensión con otra corriente que la de dimensionamiento
    /// (decisión 0037): la de la carga capturada, sin la mínima de 220-12.
    /// `None` usa la corriente nominal del tramo.
    drop_current: Option<DropCurrent>,
    /// Corriente de la fase más cargada de un alimentador desbalanceado
    /// (decisión 0038). `None` si está balanceado o no aplica.
    phase_factor: Option<PhaseFactor>,
    /// Las corrientes de `given` ya traen la fase más cargada (el secundario
    /// de un transformador): no se vuelven a escalar.
    phase_in_given: bool,
    /// Acometida aguas arriba del tablero principal (decisión 0045): lleva
    /// la misma corriente que su alimentador y su caída se suma a la
    /// acumulada.
    service: Option<&'a crate::model::ServiceConductor>,
}

/// Un alimentador de dos o tres fases con carga desigual: cada conductor de
/// fase lleva la corriente de su fase, y el más cargado manda (decisión 0038).
#[derive(Debug, Clone, Copy)]
pub(crate) struct PhaseFactor {
    /// Factor que se aplica: `1 + (k_fases − 1) · r`, mayor que 1.
    pub(crate) k: f64,
    /// `n · S_máx / ΣS` de la carga conectada.
    phase_k: f64,
    /// Parte de la carga calculada que es carga capturada (`r`): la mínima
    /// por área de 220-12 no está en ninguna fase y se reparte por igual.
    captured: f64,
    /// Carga conectada de la fase más cargada, en VA.
    max_va: f64,
    /// Carga conectada de todas las fases, en VA.
    total_va: f64,
    /// Fases del alimentador.
    phases: u32,
    /// Letra de la fase más cargada.
    phase: char,
}

/// Factor de la fase más cargada de un alimentador. `None` si tiene una sola
/// fase, si no hay carga o si las fases están balanceadas.
pub(crate) fn phase_factor(
    kind: CircuitKind,
    phase_va: &[f64; 3],
    captured: f64,
) -> Option<PhaseFactor> {
    let phases = poles(kind);
    if phases < 2 {
        return None;
    }
    let total_va: f64 = phase_va.iter().sum();
    let (slot, max_va) = phase_va
        .iter()
        .copied()
        .enumerate()
        .fold(
            (0, 0.0),
            |best, (i, va)| if va > best.1 { (i, va) } else { best },
        );
    if total_va.is_nan() || total_va <= 0.0 {
        return None;
    }
    let phase_k = phases as f64 * max_va / total_va;
    let captured = captured.clamp(0.0, 1.0);
    let k = 1.0 + (phase_k - 1.0) * captured;
    (k > 1.0 + 1e-9).then_some(PhaseFactor {
        k,
        phase_k,
        captured,
        max_va,
        total_va,
        phases,
        phase: ['A', 'B', 'C'][slot],
    })
}

/// Capacidad de las barras contra el interruptor que protege el tablero
/// (408-36, decisión 0040). `None` sin el dato de las barras: no es
/// obligatorio capturarlo, y sin él no se afirma nada.
fn bus_check(profile: &Profile, panel: &Panel, breaker_a: f64) -> Option<Check> {
    let bus_a = panel.board.bus_a?;
    let plain = crate::procedure::plain;
    let complies = breaker_a <= bus_a + 1e-9;
    Some(Check {
        name: "Capacidad de barras".into(),
        status: if complies {
            Status::Complies
        } else {
            Status::Fails
        },
        detail: if complies {
            format!(
                "el interruptor de {} A que protege el tablero no excede sus barras de {} A",
                plain(breaker_a),
                plain(bus_a)
            )
        } else {
            format!(
                "el interruptor de {} A que protege el tablero excede sus barras de {} A: usa barras de {} A o más, o un interruptor de {} A o menos (regla general; si el tablero es equipo de acometida con varios medios de desconexión, revisa la excepción aparte)",
                plain(breaker_a),
                plain(bus_a),
                plain(breaker_a),
                plain(bus_a)
            )
        },
        references: vec![profile.reference(Rule::PanelboardProtection)],
    })
}

/// Paso del procedimiento de la fase más cargada (decisión 0038).
pub(crate) fn phase_step(
    profile: &Profile,
    f: &PhaseFactor,
    balanced_a: f64,
    nominal_a: f64,
) -> Step {
    Step {
            title: "Fase más cargada".into(),
            formula: Some(if f.captured < 1.0 {
                "k = 1 + (n · S_máx / ΣS − 1) · r;  I = I_balanceada · k".into()
            } else {
                "k = n · S_máx / ΣS;  I = I_balanceada · k".into()
            }),
            substitution: if f.captured < 1.0 {
                format!(
                    "n · S_máx / ΣS = {} × {} VA / {} VA = {:.4};  k = 1 + {:.4} × {:.4} = {:.4};  I = {:.2} A × {:.4} = {:.2} A",
                    f.phases,
                    crate::procedure::plain(f.max_va.round()),
                    crate::procedure::plain(f.total_va.round()),
                    f.phase_k,
                    f.phase_k - 1.0,
                    f.captured,
                    f.k,
                    balanced_a,
                    f.k,
                    nominal_a
                )
            } else {
                format!(
                    "k = {} × {} VA / {} VA = {:.4};  I = {:.2} A × {:.4} = {:.2} A",
                    f.phases,
                    crate::procedure::plain(f.max_va.round()),
                    crate::procedure::plain(f.total_va.round()),
                    f.k,
                    balanced_a,
                    f.k,
                    nominal_a
                )
            },
            note: Some(format!(
                "Las fases llevan carga distinta: cada conductor de fase se dimensiona con la corriente de su fase, y manda la fase {}. La carga por fase es la conectada; el desbalance se aplica a la carga calculada{}.",
                f.phase,
                if f.captured < 1.0 {
                    " que viene de la conectada (r); lo que agrega la mínima por área de 220-12 no está en ninguna fase y se reparte por igual"
                } else {
                    ""
                }
            )),
            references: vec![profile.reference(Rule::DesignCurrent)],
    }
}

/// Corriente para la caída de tensión distinta de la de dimensionamiento:
/// sin la mínima de 220-12 (decisión 0037) o con la corriente de operación
/// de los motores (decisión 0044).
#[derive(Debug, Clone)]
struct DropCurrent {
    /// Fracción de la corriente nominal con que se calcula la caída.
    ratio: f64,
    /// Sin la mínima por área de 220-12 (decisión 0037): la carga calculada
    /// sin ella y con ella, en VA.
    area: Option<(f64, f64)>,
    /// Motores con corriente de operación (decisión 0044): lo que se
    /// descuenta de la carga calculada, en VA, o la nota del circuito.
    running: Option<RunningDrop>,
}

#[derive(Debug, Clone)]
enum RunningDrop {
    /// Un alimentador: VA que se descuentan y la carga calculada.
    Feeder { less_va: f64, demanded_va: f64 },
    /// El circuito del motor: corriente de operación, la de tabla y de
    /// dónde sale.
    Circuit {
        running_a: f64,
        table_a: f64,
        note: String,
    },
}

pub(crate) fn poles(kind: CircuitKind) -> u32 {
    match kind {
        CircuitKind::LineToNeutral => 1,
        CircuitKind::LineToLine => 2,
        CircuitKind::ThreePhase => 3,
    }
}

/// Avisos de los sistemas que no se pueden usar tal como están declarados
/// (decisión 0030): el de suministro y el de cada secundario. Salen aunque
/// la falla no los use, para que Revisar, la memoria y la línea de comandos
/// digan lo mismo.
fn system_warnings(profile: &Profile, project: &Project) -> Vec<String> {
    let tolerance = profile.parameters.system_voltage_ratio_tolerance;
    let mut systems = vec![("Sistema de suministro".to_string(), project.source.system)];
    for panel in &project.panels {
        if let Some(t) = &panel.transformer {
            systems.push((
                format!("{}, secundario del transformador", panel.name),
                t.secondary,
            ));
        }
    }
    systems
        .into_iter()
        .filter_map(|(place, system)| {
            let issue = system.check(tolerance).err()?;
            Some(if issue.invalid {
                format!(
                    "{place}: {}. Lo que depende de esa relación no se concluye hasta corregir las tensiones o la topología",
                    issue.reason
                )
            } else {
                format!(
                    "{place}: {}; lo que dependa de ella queda sin evaluar",
                    issue.reason
                )
            })
        })
        .collect()
}

/// Inicio del motivo cuando falta la carga no lineal: la interfaz lo usa
/// para ofrecer las dos respuestas (decisión 0030, T-6).
pub const MISSING_NONLINEAR: &str = "falta indicar si la carga es mayormente no lineal";

/// Si el neutro cuenta como conductor portador de corriente, 310-15(b)(5),
/// con la topología declarada y la carga no lineal capturada (decisión 0030,
/// T-5). Sin uno de los dos datos que hacen falta, el tramo no se evalúa.
pub(crate) fn neutral_counts(
    system: &System,
    kind: CircuitKind,
    has_neutral: bool,
    nonlinear: Option<bool>,
) -> Result<bool, Error> {
    if !has_neutral {
        return Ok(false);
    }
    match kind {
        // Ida y vuelta de la misma corriente.
        CircuitKind::LineToNeutral => Ok(true),
        // (2): dos fases y neutro de un 3F-4H en estrella; (1): de un 1F-3H
        // solo lleva el desequilibrio.
        CircuitKind::LineToLine => match system.topology {
            Some(t) => Ok(t == ieestudio_core::Topology::ThreePhaseWye),
            None => Err(Error::MissingData(
                "falta declarar la topología del sistema para saber si el neutro de un circuito de dos fases cuenta como conductor portador (310-15(b)(5))".into(),
            )),
        },
        // (3): en estrella con carga mayormente no lineal; (1) con lineal.
        CircuitKind::ThreePhase if system.is_wye() => nonlinear.ok_or_else(|| {
            Error::MissingData(format!(
                "{MISSING_NONLINEAR} para saber si el neutro cuenta como conductor portador (310-15(b)(5)(3))"
            ))
        }),
        CircuitKind::ThreePhase => Ok(false),
    }
}

/// √3 en tres fases; 1 en una o dos fases.
pub(crate) fn phase_multiplier(kind: CircuitKind) -> f64 {
    match kind {
        CircuitKind::ThreePhase => ieestudio_core::units::SQRT_3,
        CircuitKind::LineToNeutral | CircuitKind::LineToLine => 1.0,
    }
}

/// Alimentador con motores (430-24, 440-33): 125 % de la carga continua que
/// no es motor, más el resto, más el 25 % del motor mayor. Su interruptor
/// puede llegar al del motor mayor más el resto de la carga (430-62, 430-63).
fn feeder_with_motors(
    profile: &Profile,
    system: &System,
    kind: CircuitKind,
    demanded_w: f64,
    power_factor: f64,
    continuous_fraction: f64,
    largest: &LargestMotor,
) -> Result<Given, Error> {
    let p = &profile.parameters;
    let nominal_a = nominal_current(demanded_w, power_factor, kind, system)?;
    let volts = kind.reference_voltage(system)?;
    let k = phase_multiplier(kind);
    let continuous_a = nominal_a * continuous_fraction;
    let noncontinuous_a = nominal_a - continuous_a;
    let motor_a = largest.va / (k * volts);
    let extra = p.motor_largest_factor - 1.0;
    let design_a = p.continuous_load_factor * continuous_a + noncontinuous_a + extra * motor_a;
    let limit_a = nominal_a + (largest.breaker_va - largest.va) / (k * volts);
    let r = |rules: &[Rule]| rules.iter().map(|&x| profile.reference(x)).collect();
    let steps = vec![
        current_step(kind, Some(demanded_w), power_factor, volts, nominal_a),
        Step {
            title: "Corriente de diseño".into(),
            formula: Some("Id = 1.25 · I continua + I no continua + 0.25 · I motor mayor".into()),
            substitution: format!(
                "Id = {} · {:.2} + {:.2} + {} · {:.2} = {:.2} A",
                crate::procedure::plain(p.continuous_load_factor),
                continuous_a,
                noncontinuous_a,
                crate::procedure::plain(extra),
                motor_a,
                design_a
            ),
            note: Some(format!(
                "Motor mayor: {}{}. Su corriente se lleva a la tensión del alimentador por su potencia aparente. Los motores cuentan al 100 % en la carga y el mayor suma otro 25 %.",
                largest.label,
                if largest.panel.is_empty() { String::new() } else { format!(", tablero {}", largest.panel) }
            )),
            references: r(&[Rule::MotorFeederConductor, Rule::CompressorConductor, Rule::DesignCurrent]),
        },
    ];
    Ok(Given {
        nominal_a,
        design_a,
        breaker_a: None,
        motor_protection: false,
        steps,
        ampacity_rules: vec![Rule::MotorFeederConductor, Rule::DesignCurrent],
        feeder_motor_limit_a: Some(limit_a),
    })
}

fn governing_label(g: Governing) -> &'static str {
    match g {
        Governing::Ampacity => "ampacidad",
        Governing::Protection => "protección",
        Governing::VoltageDrop => "caída de tensión",
        Governing::UserMinimum => "mínimo del proyecto",
    }
}

/// Conductores por fase que se prueban al buscar paralelos.
const MAX_PARALLEL: u32 = 8;

/// Dimensiona un tramo y, si su tubería es compartida, deja su ocupación sin
/// evaluar (decisión 0035).
fn size_run(
    profile: &Profile,
    settings: &Settings,
    system: &System,
    spec: &RunSpec,
) -> Result<(Run, Vec<Check>), Error> {
    choose_run(profile, settings, system, spec).map(|sized| shared_raceway(spec, sized))
}

/// Tubería compartida con conductores de otros circuitos (decisión 0035).
///
/// El número de portadores de otros circuitos sirve para el factor de
/// agrupamiento, que ya se aplicó y no cambia. La ocupación necesita el
/// calibre y el aislamiento de **todos** los conductores de la tubería,
/// incluidos neutros y conductores de puesta a tierra, y el programa no los
/// tiene: la verificación queda sin evaluar y no se publica ninguna tubería.
/// Si los conductores del propio circuito ya no caben, el «No cumple» se
/// conserva. Se aplica después de elegir los conductores por fase, para que
/// la tubería compartida no haga proponer paralelos.
fn shared_raceway(spec: &RunSpec, (mut run, mut checks): (Run, Vec<Check>)) -> (Run, Vec<Check>) {
    let others = spec.overrides.other_current_carrying_conductors;
    if others == 0 {
        return (run, checks);
    }
    let Some(own) = run.conduit.take() else {
        return (run, checks);
    };
    let conductors = if others == 1 {
        "1 conductor portador".to_string()
    } else {
        format!("{others} conductores portadores")
    };
    if let Some(check) = checks
        .iter_mut()
        .find(|c| c.name == "Tubería" && c.status == Status::Complies)
    {
        check.status = Status::NotEvaluated;
        check.detail = format!(
            "{SHARED_RACEWAY} con {conductors} de otros circuitos. Su ocupación se calcula con el calibre y el aislamiento de todos los conductores que lleva, incluidos neutros y conductores de puesta a tierra, y el programa no los tiene. Para los conductores de este circuito solos bastaría {}, que no es la tubería a instalar",
            own.label()
        );
    }
    if let Some(step) = run.steps.iter_mut().find(|s| s.title == "Tubería conduit") {
        let note = format!(
            "Solo los conductores de este circuito: es un mínimo, no es la tubería a instalar. La tubería es compartida con {conductors} de otros circuitos y su ocupación queda sin evaluar."
        );
        step.note = Some(match step.note.take() {
            Some(previous) => format!("{previous} {note}"),
            None => note,
        });
    }
    (run, checks)
}

/// Elige los conductores de un tramo. Si el usuario no fijó el calibre ni los
/// conductores por fase y un solo conductor no sirve (ninguno cumple, no cabe
/// en ningún tubo o rebasa el calibre máximo de los criterios), propone el
/// menor número de conductores en paralelo que sí.
fn choose_run(
    profile: &Profile,
    settings: &Settings,
    system: &System,
    spec: &RunSpec,
) -> Result<(Run, Vec<Check>), Error> {
    // La conexión debe existir en el sistema antes de calcular nada, y debe
    // saberse si el neutro es portador: sin eso no hay ampacidad.
    spec.kind.reference_voltage(system)?;
    let ov = spec.overrides;
    let has_neutral = spec.kind == CircuitKind::LineToNeutral
        || (spec.has_neutral && system.line_to_neutral_v.is_some());
    neutral_counts(system, spec.kind, has_neutral, ov.nonlinear)?;
    if ov.conductors_per_phase.is_some() || ov.size.is_some() {
        let n = ov.conductors_per_phase.unwrap_or(1);
        return size_run_n(profile, settings, system, spec, n, None);
    }
    let limit = profile.size_rank(&settings.largest_single_size).ok();
    let too_big =
        |run: &Run| limit.is_some_and(|l| profile.size_rank(&run.size).is_ok_and(|r| r > l));
    let single = size_run_n(profile, settings, system, spec, 1, None);
    let reason = match &single {
        Ok((run, _)) if run.recommended_size.is_none() => {
            "ningún calibre cumple con un conductor por fase".to_string()
        }
        Ok((run, _)) if too_big(run) => format!(
            "un solo conductor sería de {}, mayor que el máximo de {} de los criterios del proyecto",
            crate::procedure::size_label(&run.size),
            crate::procedure::size_label(&settings.largest_single_size)
        ),
        Ok((run, _)) if run.conduit.is_none() => {
            "con un conductor por fase no cabe en ningún tubo".to_string()
        }
        Ok(_) => return single,
        Err(_) => "ningún calibre cumple con un conductor por fase".to_string(),
    };
    for n in 2..=MAX_PARALLEL {
        if let Ok((run, checks)) = size_run_n(profile, settings, system, spec, n, Some(&reason)) {
            if run.recommended_size.is_some() && run.conduit.is_some() && !too_big(&run) {
                return Ok((run, checks));
            }
        }
    }
    single
}

/// Dimensiona un tramo con `n` conductores por fase. `parallel_reason` explica
/// por qué el programa propuso los paralelos.
fn size_run_n(
    profile: &Profile,
    settings: &Settings,
    system: &System,
    spec: &RunSpec,
    n: u32,
    parallel_reason: Option<&str>,
) -> Result<(Run, Vec<Check>), Error> {
    let ov = spec.overrides;
    let given = spec.given.as_ref();
    let (nominal_a, continuous_a, noncontinuous_a, design_a) = match given {
        Some(g) => (g.nominal_a, 0.0, g.nominal_a, g.design_a),
        None => {
            let nominal = nominal_current(spec.power_w, spec.power_factor, spec.kind, system)?;
            let continuous = nominal * spec.continuous_fraction;
            let noncontinuous = nominal - continuous;
            (
                nominal,
                continuous,
                noncontinuous,
                design_current(profile, continuous, noncontinuous),
            )
        }
    };
    // Fase más cargada (decisión 0038): todas las corrientes del tramo se
    // escalan por el mismo factor; la nominal balanceada queda en su paso.
    let k = spec.phase_factor.map_or(1.0, |f| f.k);
    let scale = if spec.phase_in_given { 1.0 } else { k };
    let (nominal_a, continuous_a, noncontinuous_a, design_a) = (
        nominal_a * scale,
        continuous_a * scale,
        noncontinuous_a * scale,
        design_a * scale,
    );
    let balanced_a = nominal_a / k;
    let motor_protection = given.is_some_and(|g| g.motor_protection);
    // Terminales marcadas para 75 °C: del tramo o del proyecto (decisión 0039).
    let terminals_75c = ov.terminals_75c.unwrap_or(settings.terminals_75c);
    // Con paralelos, un juego completo por tubo salvo que el usuario diga
    // lo contrario: el agrupamiento y la tubería se calculan por tubo.
    let raceways = if n > 1 && !ov.single_raceway { n } else { 1 };
    let sets_per_raceway = n / raceways;
    let material = ov.material.unwrap_or(settings.material);
    let insulation = ov.insulation.unwrap_or(settings.insulation);
    let conduit_type = ov.conduit.unwrap_or(settings.conduit);

    // Neutro como conductor portador de corriente, 310-15(b)(5).
    // Un sistema sin neutro no lo lleva, diga lo que diga el dato guardado.
    let has_neutral = spec.kind == CircuitKind::LineToNeutral
        || (spec.has_neutral && system.line_to_neutral_v.is_some());
    let neutral_counts = neutral_counts(system, spec.kind, has_neutral, ov.nonlinear)?;
    let phase_conductors = poles(spec.kind) * sets_per_raceway;
    let neutral_conductors = if has_neutral { sets_per_raceway } else { 0 };
    let current_carrying_conductors = phase_conductors
        + if neutral_counts {
            neutral_conductors
        } else {
            0
        }
        + ov.other_current_carrying_conductors;

    // Con la carga capturada (decisión 0037), la caída usa esa carga con
    // todo su desbalance: la mínima por área no está en ninguna fase.
    // En 1F-3H con neutro y fases desiguales, el neutro lleva I_A − I_B y la
    // caída de la fase más cargada al neutro es (2·I_A − I_B)·Z·L / 120
    // (decisión 0040): con I_A = I·k e I_B = I·(2 − k), la corriente
    // equivalente es I·(3k − 2).
    let split_neutral = system.topology == Some(ieestudio_core::Topology::SinglePhaseThreeWire)
        && spec.kind == CircuitKind::LineToLine
        && has_neutral;
    let loop_factor = |k: f64| if split_neutral { 3.0 * k - 2.0 } else { k };
    let drop_current_a = match (&spec.drop_current, spec.phase_factor) {
        (Some(d), f) => balanced_a * d.ratio * loop_factor(f.map_or(1.0, |f| f.phase_k)),
        (None, Some(f)) => balanced_a * loop_factor(f.k),
        (None, None) => nominal_a,
    };
    let neutral_note = match spec.phase_factor {
        Some(_) if split_neutral => Some(format!(
            "Con fases desiguales en 1F-3H, el neutro lleva I_A − I_B y su caída se suma a la de la fase más cargada: I_eq = 2·I_A − I_B = {:.2} A.",
            drop_current_a
        )),
        _ => None,
    };
    let breaker_a = match ov.breaker_a.or(given.and_then(|g| g.breaker_a)) {
        Some(b) => b,
        None => standard_rating_at_least(profile, design_a, settings.include_iec_ratings)?,
    };
    // La resistencia, a la temperatura de las terminales del tramo si así
    // se pidió (decisión 0045): el mismo criterio de 110-14(c) con que se
    // elige la columna de ampacidad.
    let terminal_c = |breaker_a: f64| -> f64 {
        let basis = if motor_protection {
            design_a
        } else {
            breaker_a
        };
        let rating = if terminals_75c || basis > profile.parameters.terminal_60c_limit_a {
            ieestudio_core::TempRating::C75
        } else {
            ieestudio_core::TempRating::C60
        };
        insulation
            .rating(settings.wet_location)
            .map_or(rating, |r| rating.min(r))
            .celsius()
    };
    let resistance_c = if settings.resistance_at_terminals {
        Some(terminal_c(breaker_a))
    } else {
        settings.resistance_temperature_c
    };
    let drop_input = VoltageDropInput {
        kind: spec.kind,
        system: *system,
        current_a: drop_current_a,
        length_m: spec.length_m,
        power_factor: spec.power_factor,
        size: Size::new("14"),
        material,
        raceway: conduit_type.raceway_material(),
        conductors_per_phase: n,
        conductor_temperature_c: resistance_c,
    };
    // La acometida lleva la corriente de su alimentador; su caída se suma a
    // la que viene de aguas arriba (decisión 0045). Sus terminales son las
    // del interruptor principal.
    let service = match spec.service {
        Some(sc) => {
            ieestudio_core::validation::non_negative("la longitud de la acometida", sc.length_m)?;
            let input = VoltageDropInput {
                size: sc.size.clone(),
                length_m: sc.length_m,
                conductors_per_phase: sc.conductors_per_phase.max(1),
                material: settings.material,
                raceway: settings.conduit.raceway_material(),
                ..drop_input.clone()
            };
            let drop = voltage_drop(profile, &input)?;
            Some((sc, input, drop))
        }
        None => None,
    };
    let upstream_drop_percent =
        spec.upstream_drop_percent + service.as_ref().map_or(0.0, |(_, _, d)| d.drop_percent);
    let sizing = SizingInput {
        continuous_a,
        noncontinuous_a,
        material,
        grounding_material: settings.material,
        insulation,
        wet_location: settings.wet_location,
        ambient_c: settings.ambient_c,
        current_carrying_conductors,
        nipple: ov.nipple,
        conductors_per_phase: n,
        terminal_rating: terminals_75c.then_some(ieestudio_core::TempRating::C75),
        include_iec_ratings: settings.include_iec_ratings,
        minimum_size: None,
        voltage_drop: Some(VoltageDropLimit {
            input: drop_input.clone(),
            limit_percent: spec.drop_limit_percent,
        }),
        design_a: given.map(|_| design_a),
        breaker_a: None,
        motor_protection,
    };

    let sizing = SizingInput {
        breaker_a: Some(breaker_a),
        ..sizing
    };
    let recommended = select_conductor(profile, &sizing);
    let (conductor, grounding_size) = match (&ov.size, &recommended) {
        (Some(forced), _) => {
            let conductor = check_conductor(profile, &sizing, forced, breaker_a)?;
            // Base de 250-122(b): el menor calibre que cumple ampacidad y
            // protección, aunque ninguno cumpla la caída (BT-05).
            let base = ieestudio_electrical::sizing::grounding_base(profile, &sizing, breaker_a)
                .unwrap_or_else(|| forced.clone());
            let grounding = equipment_grounding(
                profile,
                breaker_a,
                settings.material,
                settings.material == material,
                &base,
                forced,
            )?;
            (conductor, grounding.size)
        }
        (None, Ok(r)) => (r.conductor.clone(), r.grounding.size.clone()),
        (None, Err(e)) => return Err(e.clone()),
    };

    let final_drop_input = VoltageDropInput {
        size: conductor.size.clone(),
        ..drop_input
    };
    let drop = voltage_drop(profile, &final_drop_input)?;
    let cumulative_drop_percent = upstream_drop_percent + drop.drop_percent;

    let mut steps = match given {
        Some(g) => g.steps.clone(),
        None => vec![current_step(
            spec.kind,
            Some(spec.power_w),
            spec.power_factor,
            drop.reference_voltage_v,
            balanced_a,
        )],
    };
    if let Some(f) = spec.phase_factor.filter(|_| !spec.phase_in_given) {
        steps.push(phase_step(profile, &f, balanced_a, nominal_a));
    }
    if let Some(reason) = parallel_reason {
        steps.push(Step {
            title: "Conductores en paralelo".into(),
            formula: None,
            substitution: format!("{n} conductores por fase"),
            note: Some(format!(
                "Se usan conductores en paralelo: {reason}. Se permiten desde {} AWG; un juego completo por tubo.",
                profile.parameters.smallest_parallel_size
            )),
            references: vec![profile.reference(Rule::Parallel)],
        });
    }
    steps.extend(conductor_steps(&ConductorData {
        profile,
        continuous_a,
        noncontinuous_a,
        design_a,
        breaker_a,
        breaker_forced: ov.breaker_a.is_some(),
        given_design: given.is_some(),
        motor_protection,
        poles: poles(spec.kind),
        material,
        insulation,
        ambient_c: settings.ambient_c,
        current_carrying_conductors,
        check: &conductor,
        minimum_size: recommended.as_ref().ok().map(|r| &r.ampacity_size),
        grounding: Some((&grounding_size, settings.material)),
        terminals_75c,
    }));

    let mut ampacity_rules = given.map_or(vec![Rule::DesignCurrent], |g| g.ampacity_rules.clone());
    ampacity_rules.extend([
        Rule::Ampacity,
        Rule::TemperatureCorrection,
        Rule::Bundling,
        Rule::Terminals,
    ]);
    let mut checks = vec![check(
        "Ampacidad",
        conductor.meets_ampacity(),
        format!(
            "{:.2} A permitidos para {:.2} A de carga y {:.2} A de diseño",
            conductor.allowable_ampacity_a, nominal_a, design_a
        ),
    )
    .cite(profile, &ampacity_rules)];
    // En un circuito de motor la protección la verifica su propia regla.
    if !motor_protection {
        let motor_limit = given.and_then(|g| g.feeder_motor_limit_a);
        let by_430_62 = motor_limit.is_some_and(|max| breaker_a <= max + 1e-9);
        let covers_design = breaker_a >= design_a - 1e-9;
        let protected = conductor.protected || by_430_62;
        let detail = if !covers_design {
            format!("el interruptor de {breaker_a:.0} A es menor que la corriente de diseño de {design_a:.2} A")
        } else if conductor.protected {
            format!(
                "interruptor de {breaker_a:.0} A con conductor de {:.2} A",
                conductor.allowable_ampacity_a
            )
        } else if by_430_62 {
            format!(
                "interruptor de {breaker_a:.0} A: mayor que la ampacidad, dentro de los {:.0} A que permite 430-62 para alimentadores de motores",
                motor_limit.unwrap_or_default()
            )
        } else {
            format!(
                "interruptor de {breaker_a:.0} A con conductor de {:.2} A",
                conductor.allowable_ampacity_a
            )
        };
        let mut rules = vec![Rule::ConductorProtection, Rule::SmallConductors];
        if ov.breaker_a.is_some() {
            rules.push(Rule::BreakerRating);
        }
        if motor_limit.is_some() {
            rules.push(Rule::MotorFeederProtection);
        }
        checks.push(check("Protección", protected && covers_design, detail).cite(profile, &rules));
    }
    checks.extend([
        check(
            "Caída de tensión",
            drop.drop_percent <= spec.drop_limit_percent,
            format!(
                "{:.2} % de {:.2} % permitido",
                drop.drop_percent, spec.drop_limit_percent
            ),
        )
        .cite(profile, &[spec.drop_rule]),
        check(
            "Caída acumulada",
            cumulative_drop_percent <= settings.total_drop_limit_percent,
            format!(
                "{cumulative_drop_percent:.2} % de {:.2} % permitido",
                settings.total_drop_limit_percent
            ),
        )
        .cite(profile, &[Rule::BranchDrop, Rule::FeederDrop]),
    ]);
    if n > 1 && !conductor.parallel_allowed {
        checks.push(
            check(
                "Conductores en paralelo",
                false,
                format!(
                    "solo se permiten desde {}",
                    profile.parameters.smallest_parallel_size
                ),
            )
            .cite(profile, &[Rule::Parallel]),
        );
    }

    let dims = insulation.dimension_group();
    let mut groups = vec![ConductorGroup {
        count: phase_conductors + neutral_conductors,
        size: conductor.size.clone(),
        covering: Covering::Insulated(dims),
    }];
    groups.push(ConductorGroup {
        count: 1,
        size: grounding_size.clone(),
        covering: if settings.bare_grounding {
            Covering::Bare
        } else {
            Covering::Insulated(dims)
        },
    });
    let conduit = match size_conduit(
        profile,
        &ConduitInput {
            groups,
            conduit: conduit_type,
            nipple: ov.nipple,
        },
    ) {
        Ok(c) => {
            let mut step = conduit_step(profile, &c, conduit_type, ov.nipple);
            if raceways > 1 {
                step.substitution = format!("{raceways} tubos: {}", step.substitution);
                if let Some(note) = &mut step.note {
                    note.push_str(&format!(
                        " Un juego completo por tubo, con su propio conductor de puesta a tierra (250-122(f)): {raceways} tubos iguales."
                    ));
                }
            }
            steps.push(step);
            checks.push(
                check(
                    "Tubería",
                    true,
                    format!(
                        "{}{conduit_type} de {} mm, ocupación de {:.1} %",
                        if raceways > 1 {
                            format!("{raceways} × ")
                        } else {
                            String::new()
                        },
                        c.conduit.metric_designator,
                        c.fill_percent
                    ),
                )
                .cite(profile, &[Rule::ConduitFill, Rule::ConduitDimensions]),
            );
            Some(ConduitChoice {
                count: raceways,
                conduit_type: conduit_type.to_string(),
                metric_designator: c.conduit.metric_designator,
                trade_size: c.conduit.trade_size.clone(),
                fill_percent: c.fill_percent,
                conductor_area_mm2: c.conductor_area_mm2,
            })
        }
        Err(e @ Error::NoConduitFits { .. }) => {
            checks.push(check("Tubería", false, e.to_string()));
            None
        }
        Err(e) => {
            checks.push(Check {
                name: "Tubería".to_string(),
                status: Status::NotEvaluated,
                detail: e.to_string(),
                references: vec![],
            });
            None
        }
    };

    let mut drop_procedure = drop_steps(
        profile,
        &final_drop_input,
        &drop,
        spec.drop_limit_percent,
        Some(spec.drop_rule),
    );
    if let Some(note) = &neutral_note {
        if let Some(step) = drop_procedure
            .iter_mut()
            .find(|s| s.title == "Caída de tensión")
        {
            step.note = Some(match step.note.take() {
                Some(previous) => format!("{previous} {note}"),
                None => note.clone(),
            });
        }
    }
    if let Some(d) = &spec.drop_current {
        if let Some(step) = drop_procedure
            .iter_mut()
            .find(|s| s.title == "Caída de tensión")
        {
            let multiplier = drop_current_a / (balanced_a * d.ratio);
            let phase = if (multiplier - 1.0).abs() > 1e-9 {
                format!(
                    " × {multiplier:.4} ({})",
                    if split_neutral {
                        "fase más cargada y neutro, 3k − 2"
                    } else {
                        "fase más cargada"
                    }
                )
            } else {
                String::new()
            };
            let plain = |v: f64| crate::procedure::plain(v.round());
            let note = match (&d.area, &d.running) {
                (
                    _,
                    Some(RunningDrop::Circuit {
                        running_a,
                        table_a,
                        note,
                    }),
                ) => {
                    step.references
                        .push(profile.reference(Rule::MotorFullLoadCurrent));
                    format!(
                        "I = {:.2} A: corriente de operación del motor, {note}. El conductor y la protección se dimensionan con los {:.2} A de la tabla ({}).",
                        running_a,
                        table_a,
                        profile.clause(Rule::MotorFullLoadCurrent)
                    )
                }
                (area, running) => {
                    let base = area.map_or(
                        match running {
                            Some(RunningDrop::Feeder { demanded_va, .. }) => *demanded_va,
                            _ => 0.0,
                        },
                        |(installed, _)| installed,
                    );
                    let demanded = area.map_or(
                        match running {
                            Some(RunningDrop::Feeder { demanded_va, .. }) => *demanded_va,
                            _ => 0.0,
                        },
                        |(_, demanded)| demanded,
                    );
                    let less = match running {
                        Some(RunningDrop::Feeder { less_va, .. }) => *less_va,
                        _ => 0.0,
                    };
                    let numerator = if less.abs() > 1e-9 {
                        format!("({} − {}) VA", plain(base), plain(less))
                    } else {
                        format!("{} VA", plain(base))
                    };
                    let mut why = Vec::new();
                    if area.is_some() {
                        step.references.push(profile.reference(Rule::LightingLoad));
                        why.push("sin lo que agrega la mínima por área de 220-12; la mínima sí dimensiona el conductor y la protección (criterio del proyecto)".to_string());
                    }
                    if less.abs() > 1e-9 {
                        step.references
                            .push(profile.reference(Rule::MotorFullLoadCurrent));
                        why.push(format!(
                            "los motores con dato de operación cuentan con su corriente de operación y no con la de tabla ({} VA menos); su conductor y su protección siguen con la de tabla",
                            plain(less)
                        ));
                    }
                    format!(
                        "I = {:.2} A × {numerator} / {} VA{phase} = {:.2} A: {}.",
                        balanced_a,
                        plain(demanded),
                        drop_current_a,
                        why.join("; ")
                    )
                }
            };
            step.note = Some(match step.note.take() {
                Some(previous) => format!("{previous} {note}"),
                None => note,
            });
        }
    }
    if settings.resistance_at_terminals {
        if let Some(step) = drop_procedure
            .iter_mut()
            .find(|s| s.title == "Ajuste de la resistencia por temperatura")
        {
            let note = format!(
                "T2 = {} °C: la temperatura de las terminales del tramo.",
                crate::procedure::plain(resistance_c.unwrap_or(75.0))
            );
            step.note = Some(match step.note.take() {
                Some(previous) => format!("{previous} {note}"),
                None => note,
            });
            step.references.push(profile.reference(Rule::Terminals));
        }
    }
    steps.extend(drop_procedure);
    if let Some((sc, input, d)) = &service {
        steps.push(Step {
            title: "Caída de la acometida".into(),
            formula: Some("ΔV = k · I · L · (R · cos θ + X · sen θ) / n".into()),
            substitution: format!(
                "ΔV = {} · {:.2} · {:.4} · ({:.4} · {:.2} + {} · {:.3}) / {} = {:.2} V → {:.2} %",
                crate::procedure::plain(spec.kind.drop_factor()),
                input.current_a,
                sc.length_m / 1000.0,
                d.resistance_ohm_km,
                input.power_factor,
                crate::procedure::plain(d.reactance_ohm_km),
                (1.0 - input.power_factor * input.power_factor).sqrt(),
                input.conductors_per_phase,
                d.drop_v,
                d.drop_percent
            ),
            note: Some(format!(
                "Acometida de {}{} en {} m, con la corriente del alimentador. Su caída se suma a la acumulada.",
                if input.conductors_per_phase > 1 {
                    format!("{}×", input.conductors_per_phase)
                } else {
                    String::new()
                },
                crate::size_label(&sc.size),
                crate::procedure::plain(sc.length_m)
            )),
            references: vec![
                profile.reference(Rule::Impedance),
                profile.reference(Rule::FeederDrop),
            ],
        });
    }
    steps.push(cumulative_step(
        profile,
        upstream_drop_percent,
        drop.drop_percent,
        settings.total_drop_limit_percent,
    ));

    let run = Run {
        nominal_a,
        design_a,
        breaker_a,
        breaker_forced: ov.breaker_a.is_some(),
        poles: poles(spec.kind),
        length_m: spec.length_m,
        size: conductor.size.clone(),
        forced: ov.size.is_some(),
        recommended_size: recommended.as_ref().ok().map(|r| r.conductor.size.clone()),
        governing: recommended
            .as_ref()
            .ok()
            .map(|r| governing_label(r.governing).to_string()),
        conductors_per_phase: n,
        material,
        raceway: conduit_type.raceway_material(),
        conductor_count: (phase_conductors + neutral_conductors) * raceways,
        parallel_auto: parallel_reason.is_some(),
        current_carrying_conductors,
        allowable_ampacity_a: conductor.allowable_ampacity_a,
        correction_factor: conductor.temperature_factor * conductor.bundling_factor,
        terminal_c: conductor.terminal_rating.celsius(),
        grounding_size,
        conduit,
        drop_v: drop.drop_v,
        drop_percent: drop.drop_percent,
        cumulative_drop_percent,
        steps,
    };
    Ok((run, checks))
}

/// Longitud de un tramo (pendiente 19, decisión 0033). Sin capturar falta;
/// cero o negativa es un dato inválido. Nunca se supone una longitud: el
/// equipo en el mismo gabinete, si hace falta, será una casilla explícita.
pub(crate) fn run_length(length_m: Option<f64>, what: &str) -> Result<f64, Error> {
    match length_m {
        None => Err(Error::MissingData(format!("falta la longitud {what}"))),
        Some(l) if l.is_finite() && l > 0.0 => Ok(l),
        Some(l) => Err(Error::InvalidInput(format!(
            "la longitud {what} debe ser mayor que cero; tiene {} m",
            crate::procedure::plain(l)
        ))),
    }
}

/// Potencia capturada de una carga (pendiente 19). Sin capturar falta;
/// negativa es un dato inválido. Nunca se supone una potencia.
pub(crate) fn load_power(power_w: Option<f64>) -> Result<f64, Error> {
    match power_w {
        None => Err(Error::MissingData("falta la potencia de la carga".into())),
        Some(p) if p.is_finite() && p >= 0.0 => Ok(p),
        Some(p) => Err(Error::InvalidInput(format!(
            "la potencia de la carga no puede ser negativa; tiene {} W",
            crate::procedure::plain(p)
        ))),
    }
}

/// Junta dos datos que hacen falta para un cálculo. Un dato inválido manda;
/// si faltan los dos, el mensaje dice los dos.
fn both<A, B>(a: Result<A, Error>, b: Result<B, Error>) -> Result<(A, B), Error> {
    match (a, b) {
        (Ok(a), Ok(b)) => Ok((a, b)),
        (Err(e @ Error::InvalidInput(_)), _) | (_, Err(e @ Error::InvalidInput(_))) => Err(e),
        (Err(Error::MissingData(a)), Err(Error::MissingData(b))) => {
            Err(Error::MissingData(format!("{a}; {b}")))
        }
        (Err(e), _) | (_, Err(e)) => Err(e),
    }
}

fn run_result(
    id: &str,
    name: &str,
    load_w: Option<f64>,
    outcome: Result<(Run, Vec<Check>), Error>,
    extra: Vec<Check>,
) -> RunResult {
    let invalid_data = matches!(outcome, Err(Error::InvalidInput(_)));
    let (run, mut checks) = match outcome {
        Ok((run, checks)) => (Some(run), checks),
        Err(e) => (
            None,
            vec![Check {
                name: "Cálculo".to_string(),
                status: Status::NotEvaluated,
                detail: e.to_string(),
                references: vec![],
            }],
        ),
    };
    checks.extend(extra);
    RunResult {
        id: id.to_string(),
        name: name.to_string(),
        status: overall(&checks),
        load_w,
        run,
        checks,
        interrupting: None,
        invalid_data,
    }
}

/// Motor o compresor de mayor potencia aguas abajo de un tablero.
#[derive(Debug, Clone, Default)]
struct LargestMotor {
    va: f64,
    /// Potencia equivalente a su interruptor máximo, para 430-62.
    breaker_va: f64,
    label: String,
    panel: String,
}

/// Carga agregada de un tablero, incluidos sus subtableros.
#[derive(Debug, Clone, Default)]
struct PanelLoad {
    connected_w: f64,
    apparent_va: f64,
    /// Carga por grupo del artículo 220, en VA.
    groups: Groups,
    phase_va: [f64; 3],
    phases_assigned: bool,
    largest_motor: Option<LargestMotor>,
    /// Lo que bajan la carga los motores con corriente de operación, en VA:
    /// la caída del alimentador se calcula sin ello (decisión 0044).
    running_less_va: f64,
    /// Circuitos cuya carga no se conoce, de este tablero y de los que
    /// alimenta: sin ellos la suma no es la carga del tablero (pendiente 19).
    unknown: Vec<String>,
    /// Alguno de `unknown` tiene una potencia inválida, no solo faltante.
    unknown_invalid: Vec<String>,
    /// Circuitos con factor de potencia inválido (no finito, cero o
    /// negativo, o mayor que 1): su carga no se suma (BT-01).
    invalid_power_factor: Vec<String>,
    /// Circuitos capturados en este tablero y en los que alimenta, con o sin
    /// potencia. Cero es un tablero vacío: le faltan sus circuitos.
    circuits: usize,
}

impl PanelLoad {
    /// Un tablero sin carga no tiene alimentador que dimensionar. Si ni él ni
    /// sus subtableros tienen circuitos, falta capturarlos (dato que falta,
    /// decisión 0027); si los tiene y todos suman 0 W, se conserva el dato
    /// inválido de siempre (decisión D-3 de la fase 0.1).
    fn no_load(&self, panel: &str) -> Error {
        if self.circuits == 0 {
            Error::MissingData(format!(
                "falta capturar los circuitos del tablero {panel}: ni él ni sus subtableros tienen circuitos"
            ))
        } else {
            Error::InvalidInput("el tablero no tiene carga".into())
        }
    }

    /// Qué potencia falta o es inválida: «falta la potencia del circuito C-07
    /// de TG-1». `None` si se conoce la carga de todos los circuitos.
    fn unknown_reason(&self) -> Option<String> {
        let circuits = |list: &[String]| match list {
            [one] => format!("del circuito {one}"),
            many => format!("de los circuitos {}", crate::verdict::join_list(many)),
        };
        if !self.invalid_power_factor.is_empty() {
            Some(format!(
                "el factor de potencia {} no es válido: debe ser mayor que 0 y no mayor que 1",
                circuits(&self.invalid_power_factor)
            ))
        } else if !self.unknown_invalid.is_empty() {
            Some(format!(
                "la potencia {} no es válida",
                circuits(&self.unknown_invalid)
            ))
        } else if !self.unknown.is_empty() {
            Some(format!("falta la potencia {}", circuits(&self.unknown)))
        } else {
            None
        }
    }

    /// La carga del tablero no se puede sumar: falta o es inválida la de
    /// algún circuito. Nunca se calcula un alimentador con una carga parcial.
    fn problem(&self) -> Option<Error> {
        let reason = self.unknown_reason()?;
        let msg = format!("{reason}; sin ella no se conoce la carga del tablero");
        Some(if self.unknown_invalid.is_empty() {
            Error::MissingData(msg)
        } else {
            Error::InvalidInput(msg)
        })
    }
}

/// Potencia de un circuito: la de sus datos de motor o compresor si los
/// tiene, si no la capturada.
struct CircuitLoad {
    power_w: f64,
    va: f64,
}

struct Context<'a> {
    project: &'a Project,
    profile: &'a Profile,
    children: HashMap<&'a str, Vec<usize>>,
    /// Datos de motor o compresor de cada circuito, por tablero.
    motors: Vec<Vec<Option<Result<MotorCircuit, Error>>>>,
    loads: Vec<PanelLoad>,
    results: Vec<Option<PanelResult>>,
    warnings: Vec<String>,
    /// Sistema de las barras de cada tablero: el de la fuente o el del
    /// secundario del transformador más cercano aguas arriba.
    systems: Vec<System>,
    /// Subtableros sin área cuya mínima de 220-12 se verificó en el
    /// alimentador general (decisión 0037).
    deferred_minimum: Vec<String>,
}

/// Sistema de las barras de cada tablero, deducido por el modelo de
/// conexiones. El proyecto ya se validó: no hay ciclos ni padres que no
/// existan.
fn bus_systems(project: &Project) -> Vec<System> {
    (0..project.panels.len())
        .map(|i| crate::connection::bus_system(project, i))
        .collect()
}

fn validate(project: &Project) -> Result<(), String> {
    let mut seen = HashMap::new();
    for (i, p) in project.panels.iter().enumerate() {
        if seen.insert(p.id.as_str(), i).is_some() {
            return Err(format!("hay dos tableros con el identificador «{}»", p.id));
        }
        let mut ids = std::collections::HashSet::new();
        for c in &p.circuits {
            if !ids.insert(c.id.as_str()) {
                return Err(format!(
                    "el tablero «{}» repite el circuito «{}»",
                    p.id, c.id
                ));
            }
        }
    }
    for p in &project.panels {
        if let Some(parent) = &p.parent {
            if !seen.contains_key(parent.as_str()) {
                return Err(format!(
                    "el tablero «{}» se alimenta de «{parent}», que no existe",
                    p.id
                ));
            }
        }
        // Subir por la cadena de alimentación no debe regresar al mismo tablero.
        let mut at = p;
        for _ in 0..=project.panels.len() {
            match &at.parent {
                None => break,
                Some(parent) if parent == &p.id => {
                    return Err(format!("el tablero «{}» se alimenta de sí mismo", p.id));
                }
                Some(parent) => at = &project.panels[seen[parent.as_str()]],
            }
        }
    }
    Ok(())
}

impl<'a> Context<'a> {
    /// Un motor o un compresor con datos incompletos y sin potencia
    /// capturada da el error de sus propios datos.
    fn circuit_load(&self, panel: usize, circuit: usize) -> Result<CircuitLoad, Error> {
        let c = &self.project.panels[panel].circuits[circuit];
        let pf = c.load.power_factor;
        // BT-01: un factor de potencia inválido no convierte la carga en
        // 0 VA; el circuito queda con un dato inválido y el alimentador no se
        // calcula con una carga parcial.
        ieestudio_core::validation::power_factor(pf).map_err(|_| {
            Error::InvalidInput(format!(
                "el factor de potencia del circuito {} debe ser mayor que 0 y no mayor que 1; tiene {pf}",
                c.id
            ))
        })?;
        match &self.motors[panel][circuit] {
            Some(Ok(m)) => Ok(CircuitLoad {
                power_w: m.va * pf,
                va: m.va,
            }),
            Some(Err(e)) if c.load.power_w.is_none() => Err(e.clone()),
            _ => load_power(c.load.power_w).map(|power_w| CircuitLoad {
                power_w,
                va: power_w / pf,
            }),
        }
    }

    fn aggregate(&mut self, index: usize) -> PanelLoad {
        let panel = &self.project.panels[index];
        let mut load = PanelLoad {
            phases_assigned: true,
            ..PanelLoad::default()
        };
        load.groups.areas = panel.areas.clone();
        load.circuits = panel.circuits.len();
        for (k, c) in panel.circuits.iter().enumerate() {
            let CircuitLoad { power_w, va } = match self.circuit_load(index, k) {
                Ok(l) => l,
                Err(e) => {
                    let label = format!("{} de {}", c.id, panel.id);
                    if ieestudio_core::validation::power_factor(c.load.power_factor).is_err() {
                        load.invalid_power_factor.push(label.clone());
                    }
                    if matches!(e, Error::InvalidInput(_)) {
                        load.unknown_invalid.push(label.clone());
                    }
                    load.unknown.push(label);
                    continue;
                }
            };
            load.connected_w += power_w;
            load.apparent_va += va;
            let is_motor = matches!(self.motors[index][k], Some(Ok(_)));
            load.groups
                .add(c.load.kind, is_motor, va, c.load.continuous);
            if let Some(Ok(m)) = &self.motors[index][k] {
                let candidate = LargestMotor {
                    va: m.va,
                    breaker_va: m.va * m.breaker_max_a / m.current_a,
                    label: format!("{} ({})", m.label, c.id),
                    panel: panel.id.clone(),
                };
                if load
                    .largest_motor
                    .as_ref()
                    .map_or(true, |l| candidate.va > l.va)
                {
                    load.largest_motor = Some(candidate);
                }
                if let Some(running) = &m.running {
                    if m.current_a > 0.0 {
                        load.running_less_va += m.va * (1.0 - running.current_a / m.current_a);
                    }
                }
            }
            let expected = poles(c.kind) as usize;
            if c.phases.len() == expected {
                for phase in &c.phases {
                    let slot = match phase {
                        Phase::A => 0,
                        Phase::B => 1,
                        Phase::C => 2,
                    };
                    load.phase_va[slot] += va / expected as f64;
                }
            } else {
                load.phases_assigned = false;
            }
        }
        for child in self
            .children
            .get(panel.id.as_str())
            .cloned()
            .unwrap_or_default()
        {
            let sub = self.aggregate(child);
            load.connected_w += sub.connected_w;
            load.apparent_va += sub.apparent_va;
            load.groups.merge(&sub.groups);
            for i in 0..3 {
                load.phase_va[i] += sub.phase_va[i];
            }
            load.phases_assigned &= sub.phases_assigned;
            load.running_less_va += sub.running_less_va;
            load.unknown.extend(sub.unknown);
            load.unknown_invalid.extend(sub.unknown_invalid);
            load.invalid_power_factor.extend(sub.invalid_power_factor);
            load.circuits += sub.circuits;
            if let Some(m) = sub.largest_motor {
                if load.largest_motor.as_ref().map_or(true, |l| m.va > l.va) {
                    load.largest_motor = Some(m);
                }
            }
        }
        self.loads[index] = load.clone();
        load
    }

    fn compute(&mut self, index: usize, upstream_drop_percent: f64, feeder_system: System) {
        let project = self.project;
        let panel: &Panel = &project.panels[index];
        let settings = &project.settings;
        let system = &feeder_system;
        let bus_system = self.systems[index];
        let load = self.loads[index].clone();
        let transformer = panel.transformer.as_ref();

        let power_factor = if load.apparent_va > 0.0 {
            load.connected_w / load.apparent_va
        } else {
            1.0
        };
        // Carga mínima de alumbrado por área (decisión 0037). Con el área
        // total en el general, el alimentador que sale de la fuente la aplica
        // con todas las áreas de su rama, como siempre, y un subtablero sin
        // área usa su carga capturada.
        let at_source = settings.minimum_lighting == MinimumLighting::TotalAtSource;
        let groups = &load.groups;
        let area_minimum = if groups.areas.is_empty() && panel.no_floor_area {
            AreaMinimum::NotApplicable
        } else if !at_source || panel.parent.is_none() {
            AreaMinimum::Apply
        } else if groups.areas.is_empty() {
            AreaMinimum::AtSource
        } else {
            AreaMinimum::Apply
        };
        let demand = feeder_demand(
            self.profile,
            project.occupancy.as_deref(),
            panel.feeder.demand,
            groups,
            area_minimum,
        );
        if demand.deferred {
            self.deferred_minimum.push(panel.name.clone());
        }
        if at_source
            && panel.parent.is_none()
            && !panel.areas.is_empty()
            && groups.areas.len() > panel.areas.len()
        {
            self.warnings.push(format!(
                "{}: tiene área propia y sus subtableros también; con el área total en el general se suman las dos. Revisa que ninguna se cuente dos veces",
                panel.name
            ));
        }
        // Carga calculada sin lo que agrega la mínima por área: para la caída
        // con la carga capturada (decisión 0037) y para la fase más cargada
        // (decisión 0038).
        let installed = feeder_demand(
            self.profile,
            project.occupancy.as_deref(),
            panel.feeder.demand,
            groups,
            AreaMinimum::Installed,
        );
        let area = (settings.drop_with_installed_load
            && demand.demanded_va > 0.0
            && installed.demanded_va + 1e-9 < demand.demanded_va)
            .then_some((installed.demanded_va, demand.demanded_va));
        let less_va = load.running_less_va;
        let running =
            (demand.demanded_va > 0.0 && less_va.abs() > 1e-9).then_some(RunningDrop::Feeder {
                less_va,
                demanded_va: demand.demanded_va,
            });
        let drop_current = (area.is_some() || running.is_some()).then(|| {
            let base = area.map_or(demand.demanded_va, |(installed, _)| installed);
            DropCurrent {
                ratio: ((base - less_va) / demand.demanded_va).max(0.0),
                area,
                running,
            }
        });
        // La corriente sale de la potencia aparente calculada; los watts se
        // obtienen con el factor de potencia de la carga conectada.
        let demanded_w = demand.demanded_va * power_factor;
        let continuous_fraction = if demand.demanded_va > 0.0 {
            (demand.continuous_va / demand.demanded_va).min(1.0)
        } else {
            0.0
        };
        // Un error de estas reglas no se descarta: el tramo queda sin
        // calcular con su causa, en vez de dimensionarse sin ellas.
        let motors_given = |system: &System| -> Result<Option<Given>, Error> {
            match &load.largest_motor {
                Some(m) if load.connected_w > 0.0 => feeder_with_motors(
                    self.profile,
                    system,
                    panel.kind,
                    demanded_w,
                    power_factor,
                    continuous_fraction,
                    m,
                )
                .map(Some),
                _ => Ok(None),
            }
        };
        let primary_rating =
            transformer.map(|t| crate::transformer::rating(t.kva, panel.kind, system));
        let given = match &primary_rating {
            Some(Ok(r)) => motors_given(system).and_then(|motors| {
                crate::transformer::side_given(
                    self.profile,
                    panel.kind,
                    system,
                    demanded_w,
                    power_factor,
                    continuous_fraction,
                    motors,
                    *r,
                    "primario",
                    None,
                )
                .map(Some)
            }),
            // Sin potencia del transformador el primario no se puede
            // dimensionar: la causa va en la verificación «Transformador».
            Some(Err(e)) => Err(e.clone()),
            None => motors_given(system),
        };
        let motor_breaker_a = match (&load.largest_motor, panel.kind.reference_voltage(system)) {
            (Some(m), Ok(v)) if transformer.is_none() => {
                Some(m.breaker_va / (v * crate::calc::phase_multiplier(panel.kind)))
            }
            _ => None,
        };
        let has_load = load.connected_w > 0.0;
        let load_problem = load.problem();
        // Fase más cargada (decisión 0038). Con transformador, la corriente
        // del primario sale de su potencia, no de las fases del tablero.
        let phase_factor = if transformer.is_none() && load.phases_assigned {
            let captured = if demand.demanded_va > 0.0 {
                (installed.demanded_va / demand.demanded_va).min(1.0)
            } else {
                1.0
            };
            phase_factor(panel.kind, &load.phase_va, captured)
        } else {
            None
        };
        // El alimentador no puede tener más fases que el tablero que lo
        // alimenta.
        let upstream = panel
            .parent
            .as_deref()
            .and_then(|id| project.panels.iter().find(|p| p.id == id))
            .map_or(Ok(()), |parent| {
                let k = project
                    .panels
                    .iter()
                    .position(|p| p.id == parent.id)
                    .unwrap_or(index);
                crate::connection::bars_kind(project, k).and_then(|parent_kind| {
                    crate::connection::fits_upstream(panel.kind, parent_kind, &parent.id)
                })
            });
        let feeder = if let Some(e) = &load_problem {
            run_result(&panel.id, "Alimentador", None, Err(e.clone()), vec![])
        } else if has_load {
            let length = run_length(panel.feeder.length_m, "del alimentador");
            let mut outcome = upstream
                .and(both(given, length))
                .and_then(|(given, length_m)| {
                    size_run(
                        self.profile,
                        settings,
                        system,
                        &RunSpec {
                            kind: panel.kind,
                            power_w: demanded_w,
                            power_factor,
                            continuous_fraction,
                            length_m,
                            has_neutral: panel.feeder.has_neutral,
                            overrides: &panel.feeder.overrides,
                            drop_limit_percent: settings.feeder_drop_limit_percent,
                            drop_rule: Rule::FeederDrop,
                            upstream_drop_percent,
                            given,
                            drop_current,
                            phase_factor,
                            phase_in_given: false,
                            service: if panel.parent.is_none() {
                                self.project.source.service.as_ref()
                            } else {
                                None
                            },
                        },
                    )
                });
            // Coordinación: un interruptor de alimentador menor que el del
            // motor mayor puede dispararse cuando el motor arranca.
            if let (Ok((run, _)), Some(motor_a)) = (&outcome, motor_breaker_a) {
                if run.breaker_a + 1e-9 < motor_a {
                    self.warnings.push(format!(
                        "{}: el interruptor del alimentador ({:.0} A) es menor que el del motor mayor ({:.0} A); puede dispararse al arrancar el motor",
                        panel.name, run.breaker_a, motor_a
                    ));
                }
            }
            let mut extra = vec![demand.check.clone()];
            if let Ok((run, _)) = &mut outcome {
                run.steps.splice(0..0, demand.steps.iter().cloned());
                // Sin transformador, el interruptor del alimentador protege
                // las barras del tablero (408-36, decisión 0040).
                if transformer.is_none() {
                    extra.extend(bus_check(self.profile, panel, run.breaker_a));
                }
                if let (Some(t), Some(Ok(r))) = (transformer, &primary_rating) {
                    extra.push(crate::transformer::protection_check(
                        self.profile,
                        run.breaker_a,
                        r.rated_a,
                        true,
                        t.secondary_protection,
                        settings.include_iec_ratings,
                    ));
                }
            }
            if let Some(rating) = &primary_rating {
                match rating {
                    Ok(r) => extra.push(crate::transformer::capacity_check(
                        self.profile,
                        demand.demanded_va,
                        r.kva,
                    )),
                    Err(e) => extra.push(Check {
                        name: "Transformador".into(),
                        status: Status::NotEvaluated,
                        detail: e.to_string(),
                        references: vec![],
                    }),
                }
            }
            run_result(&panel.id, "Alimentador", Some(demanded_w), outcome, extra)
        } else {
            run_result(
                &panel.id,
                "Alimentador",
                Some(0.0),
                Err(load.no_load(&panel.id)),
                vec![],
            )
        };
        let mut panel_drop_percent = feeder
            .run
            .as_ref()
            .map_or(upstream_drop_percent, |r| r.cumulative_drop_percent);

        // Transformador: del secundario al tablero.
        let mut secondary = None;
        let mut transformer_summary = None;
        // Las barras del tablero: con transformador, la conexión de su
        // secundario, que sale de su topología (pendiente 17).
        let bars = crate::connection::bars_kind(project, index);
        if let Some(t) = transformer {
            let sec_rating = bars
                .clone()
                .and_then(|kind| crate::transformer::rating(t.kva, kind, &bus_system));
            transformer_summary = Some(TransformerResult {
                kva: t.kva,
                primary_a: primary_rating
                    .as_ref()
                    .and_then(|r| r.as_ref().ok())
                    .map(|r| r.rated_a),
                secondary_a: sec_rating.as_ref().ok().map(|r| r.rated_a),
                load_percent: sec_rating
                    .as_ref()
                    .ok()
                    .filter(|_| load_problem.is_none())
                    .map(|r| demand.demanded_va / (r.kva * 10.0)),
            });
            let mut outcome = if let Some(e) = &load_problem {
                Err(e.clone())
            } else if has_load {
                let length = run_length(t.secondary_length_m, "de los conductores del secundario");
                let secondary_kind = bars.clone();
                // Fase más cargada en el secundario (decisión 0038).
                let secondary_phase = match (&secondary_kind, load.phases_assigned) {
                    (Ok(kind), true) => {
                        let captured = if demand.demanded_va > 0.0 {
                            (installed.demanded_va / demand.demanded_va).min(1.0)
                        } else {
                            1.0
                        };
                        crate::calc::phase_factor(*kind, &load.phase_va, captured)
                    }
                    _ => None,
                };
                let given_s = sec_rating.clone().and_then(|r| {
                    motors_given(&bus_system).and_then(|motors| {
                        crate::transformer::side_given(
                            self.profile,
                            secondary_kind.clone()?,
                            &bus_system,
                            demanded_w,
                            power_factor,
                            continuous_fraction,
                            motors,
                            r,
                            "secundario",
                            secondary_phase,
                        )
                    })
                });
                length
                    .and_then(|length_m| given_s.map(|g| (length_m, g)))
                    .and_then(|(length_m, given_s)| {
                        size_run(
                            self.profile,
                            settings,
                            &bus_system,
                            &RunSpec {
                                kind: bars.clone()?,
                                power_w: demanded_w,
                                power_factor,
                                continuous_fraction,
                                length_m,
                                has_neutral: t.secondary_has_neutral,
                                overrides: &t.secondary_overrides,
                                drop_limit_percent: settings.feeder_drop_limit_percent,
                                drop_rule: Rule::FeederDrop,
                                // Sistema derivado: la caída se cuenta desde el secundario.
                                upstream_drop_percent: 0.0,
                                given: Some(given_s),
                                drop_current: None,
                                phase_factor: secondary_phase,
                                phase_in_given: true,
                                service: None,
                            },
                        )
                    })
            } else {
                Err(load.no_load(&panel.id))
            };
            let mut extra = Vec::new();
            if let Ok((run, _)) = &mut outcome {
                run.steps.insert(
                    0,
                    Step {
                        title: "Transformador".into(),
                        formula: None,
                        substitution: match (t.kva, t.impedance_percent) {
                            (Some(kva), Some(z)) => format!(
                                "{} kVA, {} % de impedancia",
                                crate::procedure::plain(kva),
                                crate::procedure::plain(z)
                            ),
                            (Some(kva), None) => format!(
                                "{} kVA, impedancia sin capturar",
                                crate::procedure::plain(kva)
                            ),
                            _ => "potencia sin capturar".to_string(),
                        },
                        note: Some(
                            "Sistema derivado: la caída de tensión del secundario y de sus circuitos se cuenta desde el transformador."
                                .into(),
                        ),
                        references: vec![self.profile.reference(Rule::TransformerProtection)],
                    },
                );
                if t.secondary_protection {
                    extra.extend(bus_check(self.profile, panel, run.breaker_a));
                    if let Ok(r) = &sec_rating {
                        extra.push(crate::transformer::protection_check(
                            self.profile,
                            run.breaker_a,
                            r.rated_a,
                            false,
                            true,
                            settings.include_iec_ratings,
                        ));
                    }
                } else {
                    extra.push(crate::transformer::unprotected_secondary(self.profile));
                }
                panel_drop_percent = run.cumulative_drop_percent;
            } else {
                panel_drop_percent = 0.0;
            }
            if let Err(e) = &sec_rating {
                extra.push(Check {
                    name: "Transformador".into(),
                    status: Status::NotEvaluated,
                    detail: e.to_string(),
                    references: vec![],
                });
            }
            secondary = Some(run_result(
                &panel.id,
                "Secundario del transformador",
                load_problem.is_none().then_some(demanded_w),
                outcome,
                extra,
            ));
        }

        let system = &bus_system;
        let circuits = panel
            .circuits
            .iter()
            .enumerate()
            .map(|(k, c)| {
                let motor = self.motors[index][k].clone();
                let given = match &motor {
                    Some(Ok(m)) => Some(Given {
                        nominal_a: m.current_a,
                        design_a: m.design_a,
                        breaker_a: Some(m.breaker_max_a),
                        motor_protection: true,
                        steps: m.steps.clone(),
                        ampacity_rules: m.ampacity_rules.clone(),
                        feeder_motor_limit_a: None,
                    }),
                    _ => None,
                };
                let outcome = bars
                    .clone()
                    .and_then(|own| crate::connection::fits_upstream(c.kind, own, &panel.id))
                    .and_then(|()| {
                        both(
                            self.circuit_load(index, k).map(|l| l.power_w),
                            run_length(c.length_m, "del circuito"),
                        )
                    })
                    .and_then(|(power_w, length_m)| {
                        size_run(
                            self.profile,
                            settings,
                            system,
                            &RunSpec {
                                kind: c.kind,
                                power_w,
                                power_factor: c.load.power_factor,
                                continuous_fraction: if c.load.continuous { 1.0 } else { 0.0 },
                                length_m,
                                has_neutral: c.has_neutral,
                                overrides: &c.overrides,
                                drop_limit_percent: settings.branch_drop_limit_percent,
                                drop_rule: Rule::BranchDrop,
                                upstream_drop_percent: panel_drop_percent,
                                given,
                                drop_current: match &motor {
                                    Some(Ok(m)) => {
                                        m.running.as_ref().filter(|_| m.current_a > 0.0).map(|r| {
                                            DropCurrent {
                                                ratio: r.current_a / m.current_a,
                                                area: None,
                                                running: Some(RunningDrop::Circuit {
                                                    running_a: r.current_a,
                                                    table_a: m.current_a,
                                                    note: r.note.clone(),
                                                }),
                                            }
                                        })
                                    }
                                    _ => None,
                                },
                                phase_factor: None,
                                phase_in_given: false,
                                service: None,
                            },
                        )
                    });
                let mut extra = match motor {
                    Some(Ok(m)) => m.checks,
                    // Sin potencia capturada no hubo carga general: la causa ya
                    // está en «Cálculo» (pendiente 19).
                    Some(Err(_)) if c.load.power_w.is_none() => vec![],
                    Some(Err(e)) => vec![Check {
                        name: "Datos del equipo".to_string(),
                        status: Status::NotEvaluated,
                        // Un dato que falta no es un dato inválido (0027).
                        detail: match &e {
                            Error::InvalidInput(msg) | Error::MissingData(msg)
                                if msg.starts_with("falta") =>
                            {
                                format!("{msg}; se calculó como carga general")
                            }
                            other => format!("{other}; se calculó como carga general"),
                        },
                        references: vec![],
                    }],
                    None => vec![],
                };
                extra.extend(outlet_check(self.profile, project.occupancy.as_deref(), c));
                let load_w = self.circuit_load(index, k).ok().map(|l| l.power_w);
                run_result(&c.id, &c.name, load_w, outcome, extra)
            })
            .collect();

        // Con la carga de algún circuito desconocida no hay desbalance que decir.
        let imbalance_percent =
            (load.phases_assigned && load.connected_w > 0.0 && load_problem.is_none()).then(|| {
                let mut used = load.phase_va;
                used.sort_by(|a, b| b.total_cmp(a));
                let count = poles(bars.clone().unwrap_or(panel.kind)) as usize;
                let (max, min) = (used[0], used[count - 1]);
                if max > 0.0 {
                    (max - min) / max * 100.0
                } else {
                    0.0
                }
            });
        if let Some(imbalance) = imbalance_percent {
            if imbalance > settings.imbalance_warning_percent {
                self.warnings.push(format!(
                    "{}: desbalance entre fases de {imbalance:.1} %",
                    panel.name
                ));
            }
        }

        self.results[index] = Some(PanelResult {
            id: panel.id.clone(),
            name: panel.name.clone(),
            connected_w: load.connected_w,
            load_unknown: load.unknown_reason(),
            demand_factor: if load.connected_w > 0.0 {
                demanded_w / load.connected_w
            } else {
                1.0
            },
            demanded_w,
            demanded_va: demand.demanded_va,
            demand: demand.lines,
            power_factor,
            phase_va: load.phase_va,
            imbalance_percent,
            feeder,
            transformer: transformer_summary,
            secondary,
            circuits,
            fault: None,
            fault_issue: None,
            fault_trace: None,
        });
        for child in self
            .children
            .get(panel.id.as_str())
            .cloned()
            .unwrap_or_default()
        {
            self.compute(child, panel_drop_percent, bus_system);
        }
    }
}

/// Valor normalizado igual o inmediato superior (240-6).
pub(crate) fn standard_at_least(
    profile: &Profile,
    current_a: f64,
    include_iec: bool,
) -> Result<f64, Error> {
    standard_rating_at_least(profile, current_a, include_iec)
}

/// Conductor al electrodo de puesta a tierra con el mayor de los
/// alimentadores que salen de la fuente.
fn electrode_conductor(
    profile: &Profile,
    project: &Project,
    roots: &[usize],
    results: &[Option<PanelResult>],
) -> Option<ElectrodeConductor> {
    let mut best: Option<(usize, ElectrodeConductor)> = None;
    for &i in roots {
        let panel = &project.panels[i];
        let Some(run) = results[i].as_ref().and_then(|r| r.feeder.run.as_ref()) else {
            continue;
        };
        // Con la acometida capturada (decisión 0045), el conductor al
        // electrodo se elige por ella; si no, por el alimentador principal.
        let (service_size, n, material) = match &project.source.service {
            Some(sc) => (
                sc.size.clone(),
                sc.conductors_per_phase.max(1),
                project.settings.material,
            ),
            None => (
                run.size.clone(),
                run.conductors_per_phase,
                panel
                    .feeder
                    .overrides
                    .material
                    .unwrap_or(project.settings.material),
            ),
        };
        let Ok(props) = profile.conductor(&service_size) else {
            continue;
        };
        let area = props.area_mm2 * f64::from(n);
        let Some(row) = profile.grounding_electrode_row(material, area) else {
            continue;
        };
        let size = Size::new(&row.electrode_copper);
        let rank = profile.size_rank(&size).unwrap_or(0);
        let conductor = format!(
            "{}{} de {}",
            if n > 1 {
                format!("{n} × ")
            } else {
                String::new()
            },
            crate::procedure::size_label(&service_size),
            crate::procedure::material_name(material)
        );
        let range = match &row.service_max_size {
            Some(s) => format!("hasta {}", crate::procedure::size_label(&Size::new(s))),
            None => "el mayor intervalo de la tabla".to_string(),
        };
        let step = Step {
            title: "Conductor al electrodo de puesta a tierra".into(),
            formula: None,
            substitution: format!(
                "Acometida de {conductor}{}: {} de cobre ({} de aluminio)",
                if n > 1 {
                    format!(", {} mm² equivalentes", crate::procedure::plain(area))
                } else {
                    String::new()
                },
                crate::procedure::size_label(&size),
                crate::procedure::size_label(&Size::new(&row.electrode_aluminum))
            ),
            note: Some(format!(
                "Fila de la tabla: {range} de {}. Si el conductor llega solo a una varilla, tubo o placa, no se exige mayor que 6 AWG de cobre; a un electrodo en concreto, 4 AWG de cobre (250-66(a) y (b)).",
                crate::procedure::material_name(material)
            )),
            references: vec![profile.reference(Rule::GroundingElectrode)],
        };
        let candidate = ElectrodeConductor {
            aluminum_size: Size::new(&row.electrode_aluminum),
            size,
            service: conductor,
            step,
        };
        if best.as_ref().map_or(true, |(r, _)| rank > *r) {
            best = Some((rank, candidate));
        }
    }
    best.map(|(_, c)| c)
}

/// Calcula todo el proyecto.
///
/// Devuelve `Err` solo si la estructura del proyecto es inválida. Un dato
/// faltante o un caso que las tablas no cubren no es un error: el elemento
/// queda como «no evaluado» con su explicación.
pub fn calculate(project: &Project) -> Result<ProjectResult, String> {
    let profile = Profile::by_id(&project.profile)
        .ok_or_else(|| format!("perfil normativo desconocido: «{}»", project.profile))?;
    validate(project)?;

    let mut children: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut roots = Vec::new();
    for (i, p) in project.panels.iter().enumerate() {
        match &p.parent {
            Some(parent) => children.entry(parent.as_str()).or_default().push(i),
            None => roots.push(i),
        }
    }
    let count = project.panels.len();
    let systems = bus_systems(project);
    let motors: Vec<Vec<Option<Result<MotorCircuit, Error>>>> = project
        .panels
        .iter()
        .zip(&systems)
        .map(|(p, system)| {
            p.circuits
                .iter()
                .map(|c| motor_circuit(profile, &project.settings, system, c))
                .collect()
        })
        .collect();
    let mut ctx = Context {
        project,
        profile,
        children,
        motors,
        loads: vec![PanelLoad::default(); count],
        results: vec![None; count],
        warnings: system_warnings(profile, project),
        systems,
        deferred_minimum: Vec::new(),
    };
    for &root in &roots {
        ctx.aggregate(root);
        ctx.compute(root, 0.0, project.source.system);
    }

    let grounding_electrode = electrode_conductor(profile, project, &roots, &ctx.results);
    // La corriente de cada motor y compresor, aunque su circuito no se haya
    // podido calcular; o lo que le falta para conocerla.
    let motor_data: crate::fault::MotorData = ctx
        .motors
        .iter()
        .map(|row| {
            row.iter()
                .map(|m| {
                    m.as_ref().map(|r| match r {
                        Ok(m) => Ok(m.current_a),
                        Err(Error::InvalidInput(msg) | Error::MissingData(msg)) => Err(msg.clone()),
                        Err(e) => Err(e.to_string()),
                    })
                })
                .collect()
        })
        .collect();
    let mut panels: Vec<PanelResult> = ctx.results.into_iter().flatten().collect();
    // Con el cálculo de cortocircuito apagado no hay estudio de falla: la
    // capacidad interruptiva queda fuera de alcance, anotada.
    let fault = if project.settings.fault_study {
        crate::fault::study(profile, project, &mut panels, &motor_data)
    } else {
        None
    };
    let runs: Vec<&RunResult> = panels.iter().flat_map(PanelResult::runs).collect();
    let statuses: Vec<Status> = runs.iter().map(|r| r.status).collect();
    let tally = |s: Status| statuses.iter().filter(|&&x| x == s).count();
    let verdict = Verdict::new(
        runs.len(),
        runs.iter().filter(|r| r.run.is_none()).count(),
        runs.iter().filter(|r| r.invalid_data).count(),
        // Las verificaciones de un tramo sin calcular ya cuentan como «sin calcular».
        // La capacidad interruptiva cuenta una vez por tablero, no una por
        // interruptor, con su estado de cuatro valores.
        runs.iter()
            .filter(|r| r.run.is_some())
            .flat_map(|r| {
                r.checks.iter().map(|c| {
                    if c.is_on_site() {
                        Outcome::OnSite
                    } else {
                        Outcome::from(c.status)
                    }
                })
            })
            .chain(fault.iter().flat_map(|f| {
                f.groups.iter().map(|g| match g.evaluation {
                    crate::evaluation::Evaluation::Invalid => Outcome::Invalid,
                    _ => Outcome::from(g.status),
                })
            })),
    );
    // Lo que tiene falla estimada se verifica por un método conservador; lo
    // que depende de una fuente sin datos queda fuera de alcance (decisiones
    // 0018 y 0026).
    let verdict = match &fault {
        Some(f) => {
            let verdict = if f.groups.iter().any(|g| g.fault_ka.is_some()) {
                verdict.with_conservative_fault()
            } else {
                verdict
            };
            if f.out_of_scope.is_empty() {
                verdict
            } else {
                verdict.with_out_of_scope_at(profile, &f.out_of_scope)
            }
        }
        None if !project.settings.fault_study => verdict.with_fault_study_off(profile),
        None => verdict.with_out_of_scope(profile),
    };
    // La mínima de 220-12 de los subtableros sin área se verificó en el
    // general: queda anotado, igual que lo que está fuera de alcance.
    let verdict = verdict.with_minimum_at_source(profile, &ctx.deferred_minimum);
    Ok(ProjectResult {
        project: project.name.clone(),
        profile: profile.title.to_string(),
        complies: tally(Status::Complies),
        fails: tally(Status::Fails),
        not_evaluated: tally(Status::NotEvaluated),
        panels,
        warnings: ctx.warnings,
        grounding_electrode,
        verdict,
        fault,
        kind_hints: crate::review::kind_hints(project),
        confirmed_general: crate::review::confirmed_general(project),
        duplicate_flags: crate::review::duplicate_flags(project),
    })
}
