//! Etapa de cálculo antes de la beta (decisión 0040): base de 250-122(b)
//! sin la caída (BT-05), capacidad de barras (408-36, BT-07), fase más
//! cargada en el secundario de un transformador y neutro en la caída de
//! 1F-3H. Los valores esperados se calcularon a mano.

mod casos;

use ieestudio_core::{CircuitKind, Size, System};
use ieestudio_project::{calculate, Phase, Project, ProjectResult, Status};

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1e-6,
        "se esperaba {expected}, se obtuvo {actual}"
    );
}

/// Tablero 1F-3H 240/120 V con dos circuitos de alumbrado de fp 1, sin
/// mínima por área (no atiende superficie de piso) y sin estudio de falla.
fn split(a_w: f64, b_w: f64) -> Project {
    let mut p = casos::single_board(System::SPLIT_240_120, CircuitKind::LineToLine);
    p.settings.fault_study = false;
    let tg = &mut p.panels[0];
    tg.areas.clear();
    tg.no_floor_area = true;
    tg.circuits[0].load.power_w = Some(a_w);
    tg.circuits[1].load.power_w = Some(b_w);
    p
}

fn bus_check(r: &ProjectResult) -> Option<&ieestudio_project::Check> {
    r.panels[0]
        .feeder
        .checks
        .iter()
        .find(|c| c.name == "Capacidad de barras")
}

// ------------------------------------------------------------ BT-07, 408-36

#[test]
fn bus_smaller_than_breaker_fails() {
    // Interruptor de 125 A en barras de 100 A: no cumple.
    let mut p = split(800.0, 800.0);
    p.panels[0].board.bus_a = Some(100.0);
    p.panels[0].feeder.overrides.breaker_a = Some(125.0);
    let r = calculate(&p).unwrap();
    let c = bus_check(&r).expect("con barras capturadas se verifica");
    assert_eq!(c.status, Status::Fails);
    assert!(
        c.detail.contains("125 A") && c.detail.contains("100 A"),
        "{}",
        c.detail
    );
    assert!(c
        .references
        .iter()
        .any(|r| r.clause.as_deref() == Some("408-36")));
    assert_eq!(r.panels[0].feeder.status, Status::Fails);
}

#[test]
fn bus_equal_or_larger_complies() {
    for bus in [125.0, 225.0] {
        let mut p = split(800.0, 800.0);
        p.panels[0].board.bus_a = Some(bus);
        p.panels[0].feeder.overrides.breaker_a = Some(125.0);
        let r = calculate(&p).unwrap();
        assert_eq!(
            bus_check(&r).unwrap().status,
            Status::Complies,
            "barras de {bus} A"
        );
    }
}

#[test]
fn without_bus_rating_there_is_no_check() {
    let r = calculate(&split(800.0, 800.0)).unwrap();
    assert!(bus_check(&r).is_none());
}

#[test]
fn secondary_breaker_protects_the_bus_behind_a_transformer() {
    // TF-1 detrás de un transformador: lo protege el interruptor del
    // secundario, no el del primario.
    let mut p = casos::h01_intermedio_240_120();
    p.settings.fault_study = false;
    p.panels[1].board.bus_a = Some(100.0);
    p.panels[1]
        .transformer
        .as_mut()
        .unwrap()
        .secondary_overrides
        .breaker_a = Some(150.0);
    let r = calculate(&p).unwrap();
    let tf = &r.panels[1];
    let secondary = tf.secondary.as_ref().unwrap();
    let c = secondary
        .checks
        .iter()
        .find(|c| c.name == "Capacidad de barras")
        .expect("en el secundario");
    assert_eq!(c.status, Status::Fails);
    assert!(tf
        .feeder
        .checks
        .iter()
        .all(|c| c.name != "Capacidad de barras"));
}

// ------------------------------------------------- Neutro en 1F-3H (0040)

#[test]
fn unbalanced_split_phase_adds_the_neutral_to_the_drop() {
    // A 4,000 W, B 2,000 W, fp 1. Balanceada 6,000 / 240 = 25 A;
    // k = 2 · 4,000 / 6,000 = 1.3333: I_A = 33.33 A, I_B = 16.67 A.
    // El neutro lleva 16.67 A: I_eq = 2 · 33.33 − 16.67 = 50 A = 25 · (3k − 2).
    // La caída es la de 50 A en el lazo de 120 V.
    let unbalanced = calculate(&split(4000.0, 2000.0)).unwrap();
    let run = unbalanced.panels[0].feeder.run.as_ref().unwrap();
    close(run.nominal_a, 4000.0 / 120.0);
    let note = run
        .steps
        .iter()
        .find(|s| s.title == "Caída de tensión")
        .and_then(|s| s.note.clone())
        .unwrap();
    assert!(note.contains("I_eq = 2·I_A − I_B = 50.00 A"), "{note}");
    // Mismo conductor y la misma carga total, balanceada (3,000 W por fase):
    // 25 A. La caída desbalanceada es 50 / 25 = 2 veces la balanceada.
    let mut balanced = split(3000.0, 3000.0);
    balanced.panels[0].feeder.overrides.size = Some(run.size.clone());
    let b = calculate(&balanced).unwrap();
    let b = b.panels[0].feeder.run.as_ref().unwrap();
    close(run.drop_percent / b.drop_percent, 2.0);
}

#[test]
fn balanced_split_phase_has_no_neutral_term() {
    let r = calculate(&split(3000.0, 3000.0)).unwrap();
    let run = r.panels[0].feeder.run.as_ref().unwrap();
    close(run.nominal_a, 25.0);
    assert!(run
        .steps
        .iter()
        .all(|s| !s.note.as_deref().unwrap_or("").contains("I_eq")));
}

#[test]
fn three_phase_feeder_has_no_split_neutral_term() {
    // Solo 1F-3H: el neutro trifásico queda en el roadmap.
    let mut p = casos::single_board(System::WYE_220_127, CircuitKind::ThreePhase);
    p.settings.fault_study = false;
    p.panels[0].circuits[0].load.power_w = Some(3000.0);
    let r = calculate(&p).unwrap();
    let run = r.panels[0].feeder.run.as_ref().unwrap();
    assert!(run.steps.iter().any(|s| s.title == "Fase más cargada"));
    assert!(run
        .steps
        .iter()
        .all(|s| !s.note.as_deref().unwrap_or("").contains("I_eq")));
}

// ------------------------------------- Secundario de un transformador (0040)

#[test]
fn transformer_secondary_uses_the_heavier_phase() {
    // 480 → 240/120 V de 5 kVA: In secundario = 5,000 / 240 = 20.83 A;
    // 125 % = 26.04 A. Carga: A 4,000 W, B 800 W, fp 1, no continua.
    // Balanceada 4,800 / 240 = 20 A; k = 2 · 4,000 / 4,800 = 1.6667:
    // I = 33.33 A (4,000 / 120). Diseño = máx(33.33, 26.04) = 33.33 A.
    // Sin la fase más cargada habría quedado en 26.04 A.
    let mut p = casos::h01_intermedio_240_120();
    p.settings.fault_study = false;
    let tf = &mut p.panels[1];
    tf.areas.clear();
    tf.no_floor_area = true;
    tf.transformer.as_mut().unwrap().kva = Some(5.0);
    tf.circuits[0].load.power_w = Some(4000.0);
    tf.circuits[1].load.power_w = Some(800.0);
    assert_eq!(tf.circuits[0].phases, vec![Phase::A]);
    let r = calculate(&p).unwrap();
    let secondary = r.panels[1].secondary.as_ref().unwrap();
    let run = secondary
        .run
        .as_ref()
        .unwrap_or_else(|| panic!("{:?}", secondary.checks));
    close(run.nominal_a, 4000.0 / 120.0);
    close(run.design_a, 4000.0 / 120.0);
    assert!(run.steps.iter().any(|s| s.title == "Fase más cargada"));
    // El paso no se repite.
    assert_eq!(
        run.steps
            .iter()
            .filter(|s| s.title == "Fase más cargada")
            .count(),
        1
    );
}

#[test]
fn transformer_rating_still_governs_when_larger() {
    // 25 kVA: 125 % de 104.17 A = 130.21 A, mayor que los 33.33 A de la
    // fase más cargada: manda el transformador, sin escalar.
    let mut p = casos::h01_intermedio_240_120();
    p.settings.fault_study = false;
    let tf = &mut p.panels[1];
    tf.areas.clear();
    tf.no_floor_area = true;
    tf.circuits[0].load.power_w = Some(4000.0);
    tf.circuits[1].load.power_w = Some(800.0);
    let r = calculate(&p).unwrap();
    let run = r.panels[1]
        .secondary
        .as_ref()
        .unwrap()
        .run
        .as_ref()
        .unwrap();
    close(run.design_a, 1.25 * 25000.0 / 240.0);
}

// --------------------------------------------------- BT-05, 250-122(b)

#[test]
fn grounding_increase_holds_when_no_size_meets_the_drop() {
    // 1,600 W a 240 V = 6.67 A → 15 A; el menor calibre que cumple
    // ampacidad y protección es 14 AWG (2.08 mm²), con tierra de 14 AWG.
    // A 30 km ningún calibre cumple el 2 % de caída: antes la base era el
    // calibre forzado y la tierra no crecía. Con 4/0 (107.2 mm²):
    // 2.08 · 107.2 / 2.08 = 107.2 mm² → 4/0, sin pasar del calibre de fase.
    let mut p = split(800.0, 800.0);
    p.panels[0].feeder.length_m = Some(30000.0);
    p.panels[0].feeder.overrides.size = Some(Size::new("4/0"));
    let r = calculate(&p).unwrap();
    let run = r.panels[0].feeder.run.as_ref().unwrap();
    close(run.breaker_a, 15.0);
    assert!(
        run.recommended_size.is_none(),
        "ningún calibre cumple la caída"
    );
    assert_eq!(run.grounding_size, Size::new("4/0"));
}

#[test]
fn grounding_increase_base_is_the_smallest_protected_size() {
    // Alimentador general de la Casa del Jubilado: 2/0 forzado con 125 A.
    // El menor calibre protegido por 125 A es 2 AWG (115 A a 75 °C, el
    // normalizado inmediato superior es 125 A, 240-4(b)). Tierra de tabla
    // 6 AWG (13.30 mm²): 13.30 · 67.43 / 33.62 = 26.675 mm², más que los
    // 26.67 mm² del 3 AWG → 2 AWG.
    let mut p = split(8000.0, 8000.0);
    p.panels[0].feeder.length_m = Some(48.0);
    p.panels[0].feeder.overrides.size = Some(Size::new("2/0"));
    p.panels[0].feeder.overrides.breaker_a = Some(125.0);
    let r = calculate(&p).unwrap();
    let run = r.panels[0].feeder.run.as_ref().unwrap();
    assert_eq!(run.grounding_size, Size::new("2"));
}
