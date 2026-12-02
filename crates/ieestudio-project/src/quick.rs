//! Cálculo rápido de un solo circuito, sin proyecto: corriente, protección,
//! verificación del conductor y caída de tensión.
//!
//! Devuelve el resultado, el procedimiento paso a paso con los valores
//! sustituidos y, cuando no cumple, alternativas ya calculadas.

use ieestudio_core::{CircuitKind, ConduitType, Material, Size, System};
use ieestudio_electrical::conduit::{size_conduit, ConductorGroup, ConduitInput, Covering};
use ieestudio_electrical::current::{design_current, nominal_current};
use ieestudio_electrical::sizing::{
    check_conductor, equipment_grounding, select_conductor, standard_rating_at_least, SizingInput,
    VoltageDropLimit,
};
use ieestudio_electrical::voltage_drop::{
    max_length_m, voltage_drop, VoltageDropInput, VoltageDropResult,
};
use serde::{Deserialize, Serialize};

use crate::calc::{neutral_counts, poles};
use crate::model::MotorLoad;
use crate::motors::{motor_parts, MotorCircuit};
use crate::procedure::{
    conductor_steps, conduit_step, current_step, drop_steps, plain, size_label, ConductorData, Step,
};
use crate::verdict::Verdict;
use crate::Status;
use ieestudio_core::Insulation;
use ieestudio_rules::Profile;

/// Mayor número de conductores por fase que se propone en una recomendación.
const MAX_SUGGESTED_PARALLEL: u32 = 6;

/// Datos del cálculo rápido.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuickInput {
    pub system: System,
    pub kind: CircuitKind,
    /// `true` si la carga se captura como corriente; `false`, como potencia.
    pub load_in_amperes: bool,
    pub power_w: f64,
    pub current_a: f64,
    pub power_factor: f64,
    /// Carga continua: opera a su corriente máxima tres horas o más.
    pub continuous: bool,
    /// Longitud de un sentido, en metros.
    pub length_m: f64,
    pub size: Size,
    pub conductors_per_phase: u32,
    pub material: Material,
    pub insulation: Insulation,
    /// Lleva neutro además de las fases. Un circuito de una fase siempre lo lleva.
    pub has_neutral: bool,
    /// Carga mayormente no lineal; `None` sin capturar (decisión 0030, T-6).
    #[serde(default)]
    pub nonlinear: Option<bool>,
    pub conduit: ConduitType,
    /// Temperatura ambiente, en °C.
    pub ambient_c: f64,
    pub limit_percent: f64,
    /// Temperatura del conductor para ajustar la resistencia; `None` usa 75 °C.
    pub resistance_temperature_c: Option<f64>,
    /// Motor: su corriente sale de la tabla por potencia y tensión, y su
    /// conductor e interruptor siguen el artículo 430. Sustituye la carga
    /// en watts o amperes.
    #[serde(default)]
    pub motor: Option<MotorLoad>,
    /// Interruptor y equipo marcados para conductores de 75 °C: con 100 A o
    /// menos se usa la columna de 75 °C (110-14(c)(1)(a)(4), decisión 0039).
    #[serde(default)]
    pub terminals_75c: bool,
}

impl Default for QuickInput {
    /// Alimentador trifásico de referencia: 61.7 kW a 95 m con 3/0 AWG.
    fn default() -> Self {
        QuickInput {
            system: System::WYE_220_127,
            kind: CircuitKind::ThreePhase,
            load_in_amperes: false,
            power_w: 61_700.0,
            current_a: 100.0,
            power_factor: 0.9,
            continuous: false,
            length_m: 95.0,
            size: Size::new("3/0"),
            conductors_per_phase: 1,
            material: Material::Copper,
            insulation: Insulation::Thw,
            has_neutral: false,
            nonlinear: None,
            conduit: ConduitType::Emt,
            ambient_c: 30.0,
            limit_percent: 3.0,
            resistance_temperature_c: None,
            motor: None,
            terminals_75c: false,
        }
    }
}

/// Alternativa ya calculada. Nunca se aplica sola.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Recommendation {
    pub title: String,
    /// Resultado de la alternativa, por ejemplo `2.77 %`.
    pub value: String,
    pub detail: String,
    /// Calibre y conductores por fase que la alternativa propone, si cambia alguno.
    pub apply: Option<(Size, u32)>,
}

/// Corriente de diseño, interruptor y verificación del conductor elegido.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Protection {
    pub design_a: f64,
    pub breaker_a: f64,
    pub poles: u32,
    /// Conductores portadores de corriente considerados para el agrupamiento.
    pub current_carrying_conductors: u32,
    /// Ampacidad de tabla en la columna del aislamiento, por conductor.
    pub table_ampacity_a: f64,
    pub insulation_c: f64,
    pub temperature_factor: f64,
    pub bundling_factor: f64,
    pub corrected_ampacity_a: f64,
    pub terminal_c: f64,
    pub terminal_ampacity_a: f64,
    pub allowable_ampacity_a: f64,
    /// La ampacidad cubre la carga y la corriente de diseño.
    pub meets_ampacity: bool,
    /// El interruptor protege al conductor (240-4).
    pub protected: bool,
    /// Menor calibre que cumple ampacidad y protección con estos conductores por fase.
    pub minimum_size: Option<Size>,
    /// Por qué no se pudo determinar `minimum_size`, solo cuando es por
    /// falta del conductor de puesta a tierra.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minimum_size_error: Option<String>,
    /// Conductor de puesta a tierra de equipos (250-122).
    pub grounding_size: Option<Size>,
    /// Por qué no se pudo determinar `grounding_size`. Sin conductor de
    /// puesta a tierra el circuito queda sin evaluar, nunca conforme.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grounding_error: Option<String>,
    /// Tubería para las fases, el neutro y la tierra desnuda.
    pub conduit: Option<String>,
    /// Por qué no se calculó la tubería, cuando es por falta del conductor
    /// de puesta a tierra: nunca se calcula una tubería sin él.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conduit_error: Option<String>,
    pub status: Status,
}

impl QuickResult {
    /// Veredicto del circuito: calculado si se pudo evaluar la protección y se
    /// determinó el conductor de puesta a tierra, y conforme solo si la
    /// protección y la caída de tensión cumplen.
    pub fn verdict(&self) -> Verdict {
        let protection = match &self.protection {
            Ok(p) => p.status,
            Err(_) => Status::NotEvaluated,
        };
        // El conductor de puesta a tierra es parte del circuito: sin él, el
        // cálculo y el dictamen quedan incompletos (fase 0.1, C-2).
        let grounding = match &self.protection {
            Ok(p) if p.grounding_error.is_some() => Status::NotEvaluated,
            _ => Status::Complies,
        };
        let uncalculated = self.protection.is_err() || grounding == Status::NotEvaluated;
        let mut verdict = Verdict::new(
            1,
            usize::from(uncalculated),
            0,
            [protection, self.status, grounding].map(crate::verdict::Outcome::from),
        );
        verdict.out_of_scope = self.out_of_scope.clone();
        verdict
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct QuickResult {
    /// Corriente nominal de la carga.
    pub current_a: f64,
    pub drop: VoltageDropResult,
    /// Estado de la caída de tensión.
    pub status: Status,
    /// Protección y conductor, o el motivo por el que no se pudo evaluar.
    pub protection: Result<Protection, String>,
    /// Longitud máxima con la que la selección actual cumple el límite.
    pub max_length_m: f64,
    pub steps: Vec<Step>,
    pub recommendations: Vec<Recommendation>,
    pub warnings: Vec<String>,
    /// Verificaciones de la norma que el programa no hace.
    pub out_of_scope: Vec<crate::verdict::OutOfScope>,
}

fn drop_input(input: &QuickInput, current_a: f64) -> VoltageDropInput {
    VoltageDropInput {
        kind: input.kind,
        system: input.system,
        current_a,
        length_m: input.length_m,
        power_factor: input.power_factor,
        size: input.size.clone(),
        material: input.material,
        raceway: input.conduit.raceway_material(),
        conductors_per_phase: input.conductors_per_phase,
        conductor_temperature_c: input.resistance_temperature_c,
    }
}

/// Conductores portadores de corriente en cada tubo. Con conductores en
/// paralelo cada juego lleva su tubo, así que se cuenta un juego. El neutro
/// sigue el mismo criterio que el proyecto (310-15(b)(5), decisión 0030).
fn current_carrying(input: &QuickInput, _n: u32) -> Result<u32, ieestudio_core::Error> {
    let has_neutral = input.kind == CircuitKind::LineToNeutral
        || (input.has_neutral && input.system.line_to_neutral_v.is_some());
    let counts = neutral_counts(&input.system, input.kind, has_neutral, input.nonlinear)?;
    Ok(poles(input.kind) + u32::from(counts))
}

/// Datos para evaluar ampacidad y protección con `n` conductores por fase.
/// Con `drop` también se exige el límite de caída de tensión.
fn sizing_input(
    input: &QuickInput,
    current_a: f64,
    n: u32,
    drop: Option<&VoltageDropInput>,
    motor: Option<&MotorCircuit>,
) -> SizingInput {
    let (continuous_a, noncontinuous_a) = if input.continuous {
        (current_a, 0.0)
    } else {
        (0.0, current_a)
    };
    SizingInput {
        continuous_a,
        noncontinuous_a,
        material: input.material,
        grounding_material: input.material,
        insulation: input.insulation,
        wet_location: false,
        ambient_c: input.ambient_c,
        // `quick_circuit` ya revisó que se puede contar.
        current_carrying_conductors: current_carrying(input, n).unwrap_or(0),
        nipple: false,
        conductors_per_phase: n,
        terminal_rating: input
            .terminals_75c
            .then_some(ieestudio_core::TempRating::C75),
        include_iec_ratings: false,
        minimum_size: None,
        voltage_drop: drop.map(|d| VoltageDropLimit {
            input: d.clone(),
            limit_percent: input.limit_percent,
        }),
        design_a: motor.map(|m| m.design_a),
        breaker_a: motor.map(|m| m.breaker_max_a),
        motor_protection: motor.is_some(),
    }
}

/// Corriente de diseño e interruptor: los del motor, o 125 % de la continua
/// más la no continua y el normalizado igual o inmediato superior.
fn design_and_breaker(profile: &Profile, sizing: &SizingInput) -> Result<(f64, f64), String> {
    let design_a = sizing
        .design_a
        .unwrap_or_else(|| design_current(profile, sizing.continuous_a, sizing.noncontinuous_a));
    let breaker_a = match sizing.breaker_a {
        Some(b) => b,
        None => standard_rating_at_least(profile, design_a, false).map_err(|e| e.to_string())?,
    };
    Ok((design_a, breaker_a))
}

fn protection(
    profile: &Profile,
    input: &QuickInput,
    current_a: f64,
    motor: Option<&MotorCircuit>,
) -> Result<(Protection, Vec<Step>), String> {
    let n = input.conductors_per_phase;
    let sizing = sizing_input(input, current_a, n, None, motor);
    let (design_a, breaker_a) = design_and_breaker(profile, &sizing)?;
    let check =
        check_conductor(profile, &sizing, &input.size, breaker_a).map_err(|e| e.to_string())?;
    // Lo que no se puede determinar por falta del conductor de puesta a
    // tierra se conserva con su causa, nunca se descarta en silencio (fase
    // 0.1, C-2).
    let selected = select_conductor(profile, &sizing);
    let minimum_size = selected.as_ref().ok().map(|r| r.conductor.size.clone());
    let grounding = equipment_grounding(
        profile,
        breaker_a,
        input.material,
        true,
        minimum_size.as_ref().unwrap_or(&input.size),
        &input.size,
    );
    // El calibre mínimo lleva causa solo si falta por la tierra: si ningún
    // calibre de fase cumple la carga, se queda como antes, sin causa.
    let minimum_size_error = match (&selected, &grounding) {
        (Err(e), Err(g)) if e == g => Some(e.to_string()),
        _ => None,
    };
    let (grounding_size, grounding_error) = match grounding {
        Ok(g) => (Some(g.size), None),
        Err(e) => (None, Some(e.to_string())),
    };
    let mut steps = conductor_steps(&ConductorData {
        profile,
        continuous_a: sizing.continuous_a,
        noncontinuous_a: sizing.noncontinuous_a,
        design_a,
        breaker_a,
        breaker_forced: false,
        given_design: motor.is_some(),
        motor_protection: motor.is_some(),
        poles: poles(input.kind),
        material: input.material,
        insulation: input.insulation,
        ambient_c: input.ambient_c,
        current_carrying_conductors: sizing.current_carrying_conductors,
        check: &check,
        minimum_size: minimum_size.as_ref(),
        grounding: grounding_size.as_ref().map(|g| (g, input.material)),
        terminals_75c: input.terminals_75c,
    });

    // Tubería: fases y neutro del calibre elegido, más la tierra desnuda. Con
    // paralelos, un juego completo por tubo.
    let has_neutral = input.kind == CircuitKind::LineToNeutral
        || (input.has_neutral && input.system.line_to_neutral_v.is_some());
    // Sin conductor de puesta a tierra no se calcula la tubería: sería la de
    // un circuito incompleto (fase 0.1, C-2).
    let conduit_error = grounding_size
        .is_none()
        .then(|| "no se calculó porque falta el conductor de puesta a tierra".to_string());
    let conduit = grounding_size.as_ref().and_then(|ground| {
        let groups = vec![
            ConductorGroup {
                count: poles(input.kind) + u32::from(has_neutral),
                size: input.size.clone(),
                covering: Covering::Insulated(input.insulation.dimension_group()),
            },
            ConductorGroup {
                count: 1,
                size: ground.clone(),
                covering: Covering::Bare,
            },
        ];
        size_conduit(
            profile,
            &ConduitInput {
                groups,
                conduit: input.conduit,
                nipple: false,
            },
        )
        .ok()
    });
    let conduit = conduit.map(|c| {
        let mut step = conduit_step(profile, &c, input.conduit, false);
        if n > 1 {
            step.substitution = format!("{n} tubos: {}", step.substitution);
            if let Some(note) = &mut step.note {
                note.push_str(&format!(
                    " Un juego completo por tubo, con su propio conductor de puesta a tierra: {n} tubos iguales."
                ));
            }
        }
        steps.push(step);
        let one = format!(
            "{} de {} mm ({}\")",
            input.conduit, c.conduit.metric_designator, c.conduit.trade_size
        );
        if n > 1 {
            format!("{n} tubos {one}")
        } else {
            one
        }
    });

    let meets_ampacity = check.meets_ampacity();
    let result = Protection {
        design_a,
        breaker_a,
        poles: poles(input.kind),
        current_carrying_conductors: sizing.current_carrying_conductors,
        table_ampacity_a: check.table_ampacity_a,
        insulation_c: check.insulation_rating.celsius(),
        temperature_factor: check.temperature_factor,
        bundling_factor: check.bundling_factor,
        corrected_ampacity_a: check.corrected_ampacity_a,
        terminal_c: check.terminal_rating.celsius(),
        terminal_ampacity_a: check.terminal_ampacity_a,
        allowable_ampacity_a: check.allowable_ampacity_a,
        meets_ampacity,
        protected: check.protected,
        minimum_size,
        minimum_size_error,
        grounding_size,
        grounding_error,
        conduit,
        conduit_error,
        status: if meets_ampacity && check.protected {
            Status::Complies
        } else {
            Status::Fails
        },
    };
    Ok((result, steps))
}

/// Calcula un circuito suelto: corriente, protección, conductor y caída de tensión.
///
/// Devuelve un error con explicación cuando las tablas no cubren el caso o un
/// dato no es válido; ese caso se muestra como «no evaluado».
pub fn quick_circuit(profile: &Profile, input: &QuickInput) -> Result<QuickResult, String> {
    if !(input.limit_percent.is_finite() && input.limit_percent > 0.0) {
        return Err("el límite de caída debe ser mayor que cero".into());
    }
    input
        .kind
        .reference_voltage(&input.system)
        .map_err(|e| e.to_string())?;
    // Sin saber si el neutro es portador no hay ampacidad (decisión 0030).
    current_carrying(input, 1).map_err(|e| e.to_string())?;
    let motor = match &input.motor {
        Some(data) => Some(
            motor_parts(profile, false, input.kind, &input.system, data, None)
                .map_err(|e| e.to_string())?,
        ),
        None => None,
    };
    let current_a = match &motor {
        Some(m) => m.current_a,
        None if input.load_in_amperes => input.current_a,
        None => nominal_current(input.power_w, input.power_factor, input.kind, &input.system)
            .map_err(|e| e.to_string())?,
    };
    let base = drop_input(input, current_a);
    let drop = voltage_drop(profile, &base).map_err(|e| e.to_string())?;
    let max_length =
        max_length_m(profile, &base, input.limit_percent).map_err(|e| e.to_string())?;
    let drop_complies = drop.drop_percent <= input.limit_percent;
    let n = input.conductors_per_phase;
    let rank = profile.size_rank(&input.size).map_err(|e| e.to_string())?;
    let parallel_rank = profile
        .size_rank(&profile.parameters.smallest_parallel_size)
        .map_err(|e| e.to_string())?;

    let mut warnings = Vec::new();
    if n > 1 && rank < parallel_rank {
        warnings.push(format!(
            "La norma permite conductores en paralelo a partir de {}; el {} no se puede instalar en paralelo.",
            size_label(&profile.parameters.smallest_parallel_size),
            size_label(&input.size)
        ));
    }

    let mut steps = match &motor {
        Some(m) => m.steps.clone(),
        None => vec![current_step(
            input.kind,
            (!input.load_in_amperes).then_some(input.power_w),
            input.power_factor,
            drop.reference_voltage_v,
            current_a,
        )],
    };
    let protection = match protection(profile, input, current_a, motor.as_ref()) {
        Ok((p, conductor)) => {
            steps.extend(conductor);
            Ok(p)
        }
        Err(e) => {
            steps.push(Step {
                title: "Protección y conductor".into(),
                formula: None,
                substitution: "Sin evaluar".into(),
                note: Some(format!("No se pudo calcular: {e}.")),
                references: vec![],
            });
            Err(e)
        }
    };
    let conductor_fails = matches!(&protection, Ok(p) if p.status == Status::Fails);
    steps.extend(drop_steps(profile, &base, &drop, input.limit_percent, None));

    Ok(QuickResult {
        current_a,
        steps,
        recommendations: recommendations(
            profile,
            input,
            &base,
            &drop,
            conductor_fails,
            max_length,
            rank,
            parallel_rank,
            motor.as_ref(),
        ),
        status: if drop_complies {
            Status::Complies
        } else {
            Status::Fails
        },
        protection,
        max_length_m: max_length,
        drop,
        warnings,
        out_of_scope: crate::verdict::out_of_scope(profile),
    })
}

#[allow(clippy::too_many_arguments)]
fn recommendations(
    profile: &Profile,
    input: &QuickInput,
    base: &VoltageDropInput,
    drop: &VoltageDropResult,
    conductor_fails: bool,
    max_length: f64,
    rank: usize,
    parallel_rank: usize,
    motor: Option<&MotorCircuit>,
) -> Vec<Recommendation> {
    let limit = input.limit_percent;
    let n = input.conductors_per_phase;
    let drop_fails = drop.drop_percent > limit;
    let mut list = Vec::new();

    // Evalúa una alternativa contra el interruptor del circuito: devuelve su
    // caída de tensión y si cumple ampacidad, protección y caída.
    let try_option = |size: &Size, count: u32| -> Option<(f64, bool)> {
        let sizing = sizing_input(input, base.current_a, count, Some(base), motor);
        let (_, breaker_a) = design_and_breaker(profile, &sizing).ok()?;
        let check = check_conductor(profile, &sizing, size, breaker_a).ok()?;
        Some((check.voltage_drop_percent?, check.passes()))
    };

    if drop_fails || conductor_fails {
        // Calibre mayor con los mismos conductores por fase.
        let mut skipped = Vec::new();
        for c in profile.sizes.iter().skip(rank + 1) {
            let size = Size::new(&c.size);
            let Some((percent, passes)) = try_option(&size, n) else {
                continue;
            };
            if passes {
                let per_phase = if n == 1 {
                    "un conductor por fase".to_string()
                } else {
                    format!("{n} conductores por fase")
                };
                let mut detail = format!(
                    "Calibre mínimo que cumple ampacidad, protección y caída con {per_phase}."
                );
                if !skipped.is_empty() {
                    detail.push_str(&format!(
                        " Los intermedios no alcanzan: {}.",
                        skipped.join(", ")
                    ));
                }
                list.push(Recommendation {
                    title: format!("Subir a {}", size_label(&size)),
                    value: format!("{percent:.2} %"),
                    detail,
                    apply: Some((size, n)),
                });
                break;
            }
            skipped.push(if percent > limit {
                format!("{} queda en {percent:.2} %", size_label(&size))
            } else {
                format!("{} no cubre la corriente", size_label(&size))
            });
        }

        // Más conductores por fase, con el menor calibre que cumple.
        'parallel: for count in (n + 1).max(2)..=MAX_SUGGESTED_PARALLEL {
            for c in profile.sizes.iter().skip(parallel_rank) {
                let size = Size::new(&c.size);
                let Some((percent, true)) = try_option(&size, count) else {
                    continue;
                };
                list.push(Recommendation {
                    title: format!("{count} de {} por fase", size_label(&size)),
                    value: format!("{percent:.2} %"),
                    detail: format!(
                        "Conductores en paralelo, un juego completo por tubo. La norma permite paralelo a partir de {}.",
                        size_label(&profile.parameters.smallest_parallel_size)
                    ),
                    apply: Some((size, count)),
                });
                break 'parallel;
            }
        }
    }

    let (title, detail) = if drop_fails {
        (
            format!("Mantener {}", size_label(&input.size)),
            format!(
                "Longitud máxima con la que la selección actual cumple el {limit:.2} % de caída. El tramo capturado mide {} m.",
                plain(input.length_m)
            ),
        )
    } else {
        (
            "Margen de longitud".to_string(),
            format!(
                "Longitud máxima con la que la selección actual sigue cumpliendo el {limit:.2} % de caída. El tramo capturado mide {} m.",
                plain(input.length_m)
            ),
        )
    };
    list.push(Recommendation {
        title,
        value: if max_length.is_finite() {
            format!("hasta {max_length:.1} m")
        } else {
            "sin límite".to_string()
        },
        detail,
        apply: None,
    });
    list
}

impl QuickInput {
    /// El circuito del cálculo rápido como circuito de un proyecto con los
    /// criterios `settings`. El calibre que se verificó aquí pasa como
    /// fijado; el material, el aislamiento y el tubo, solo si difieren de los
    /// del proyecto. Una carga capturada en amperes pasa a watts con la
    /// tensión de este sistema.
    pub fn to_circuit(&self, id: &str, settings: &crate::Settings) -> crate::Circuit {
        let power_w = if self.load_in_amperes {
            let volts = self.kind.reference_voltage(&self.system).unwrap_or(0.0);
            self.current_a * volts * crate::calc::phase_multiplier(self.kind) * self.power_factor
        } else {
            self.power_w
        };
        let (kind, motor) = match &self.motor {
            Some(m) => (crate::LoadKind::Motor, Some(m.clone())),
            None => (crate::LoadKind::General, None),
        };
        crate::Circuit {
            id: id.to_string(),
            name: match &self.motor {
                Some(m) => format!("Motor de {} hp", crate::hp_label(&m.hp)),
                None => "Circuito del cálculo rápido".to_string(),
            },
            kind: self.kind,
            phases: vec![],
            load: crate::Load {
                power_w: Some(power_w),
                power_factor: self.power_factor,
                continuous: self.continuous && self.motor.is_none(),
                kind,
                outlets: None,
                motor,
                compressor: None,
                confirmed_general: false,
            },
            length_m: Some(self.length_m),
            has_neutral: self.has_neutral,
            overrides: crate::Overrides {
                size: Some(self.size.clone()),
                conductors_per_phase: (self.conductors_per_phase > 1)
                    .then_some(self.conductors_per_phase),
                material: (self.material != settings.material).then_some(self.material),
                insulation: (self.insulation != settings.insulation).then_some(self.insulation),
                conduit: (self.conduit != settings.conduit).then_some(self.conduit),
                ..crate::Overrides::default()
            },
            pieces: Vec::new(),
        }
    }
}
