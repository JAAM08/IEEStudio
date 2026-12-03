//! Corriente de la fase más cargada en alimentadores desbalanceados
//! (decisión 0038). Los valores esperados se calcularon a mano.

use ieestudio_project::{calculate, Project, ProjectResult, Run as RunResult};

/// Un tablero alimentado desde la fuente con circuitos de carga general,
/// no continua y carga completa (sin factores de demanda). Cada circuito es
/// `(fases, watts, fp)`; una fase es de fase a neutro, dos son entre fases.
fn project(system: &str, kind: &str, circuits: &[(&[&str], f64, f64)]) -> Project {
    let circuits: Vec<String> = circuits
        .iter()
        .enumerate()
        .map(|(i, (phases, w, pf))| {
            let kind = if phases.len() == 1 { "LineToNeutral" } else { "LineToLine" };
            let phases: Vec<String> = phases.iter().map(|p| format!("\"{p}\"")).collect();
            format!(
                r#"{{ "id": "C-{n}", "name": "Carga {n}", "kind": "{kind}", "phases": [{phases}],
                   "load": {{ "power_w": {w}, "power_factor": {pf}, "continuous": false, "kind": "General" }},
                   "length_m": 10.0, "has_neutral": true, "overrides": {{}} }}"#,
                n = i + 1,
                phases = phases.join(", ")
            )
        })
        .collect();
    let json = format!(
        r#"{{
          "format_version": 6, "name": "Fase más cargada", "profile": "nom-001-sede-2012",
          "settings": {{ "material": "Copper", "insulation": "Thhw", "conduit": "Pvc40" }},
          "source": {{ "name": "Acometida", "system": {system}, "supplier": "CFE" }},
          "panels": [ {{
            "id": "A", "name": "Tablero A", "parent": null, "kind": "{kind}",
            "feeder": {{ "length_m": 20.0, "demand": "Full", "has_neutral": true, "overrides": {{}} }},
            "circuits": [ {} ]
          }} ]
        }}"#,
        circuits.join(",\n")
    );
    let mut p = Project::from_json(&json).unwrap();
    p.settings.fault_study = false;
    p
}

const SPLIT: &str = r#"{ "line_to_line_v": 240.0, "line_to_neutral_v": 120.0, "topology": "SinglePhaseThreeWire" }"#;
const WYE: &str =
    r#"{ "line_to_line_v": 220.0, "line_to_neutral_v": 127.0, "topology": "ThreePhaseWye" }"#;

fn feeder(result: &ProjectResult) -> &RunResult {
    let f = &result.panels[0].feeder;
    f.run.as_ref().unwrap_or_else(|| panic!("{:?}", f.checks))
}

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1e-6,
        "se esperaba {expected}, se obtuvo {actual}"
    );
}

fn phase_step(run: &RunResult) -> Option<&ieestudio_project::Step> {
    run.steps.iter().find(|s| s.title == "Fase más cargada")
}

#[test]
fn split_phase_uses_the_heavier_phase() {
    // Tablero «A» de la Casa del Jubilado: fase A 4,236 W, fase B 4,680 W,
    // fp 0.9. S_A = 4,706.67 VA, S_B = 5,200 VA.
    // Balanceada: 9,906.67 / 240 = 41.278 A. Fase B: 5,200 / 120 = 43.333 A.
    let r = calculate(&project(
        SPLIT,
        "LineToLine",
        &[(&["A"], 4236.0, 0.9), (&["B"], 4680.0, 0.9)],
    ))
    .unwrap();
    let run = feeder(&r);
    close(run.nominal_a, 5200.0 / 120.0);
    close(run.design_a, 5200.0 / 120.0);
    let step = phase_step(run).expect("paso de la fase más cargada");
    assert!(
        step.substitution
            .contains("k = 2 × 5,200 VA / 9,907 VA = 1.0498"),
        "{}",
        step.substitution
    );
    assert!(step.note.as_deref().unwrap().contains("manda la fase B"));
    // Normativa: el paso cita la corriente de diseño del alimentador.
    assert!(step.references.iter().any(|r| r
        .clause
        .as_deref()
        .is_some_and(|c| c.contains("215-2(a)(1)"))));
}

#[test]
fn all_load_on_one_phase_doubles_the_current() {
    // 3 × 2,000 W, fp 1, todo en la fase A: 6,000 / 120 = 50 A, no
    // 6,000 / 240 = 25 A.
    let r = calculate(&project(
        SPLIT,
        "LineToLine",
        &[
            (&["A"], 2000.0, 1.0),
            (&["A"], 2000.0, 1.0),
            (&["A"], 2000.0, 1.0),
        ],
    ))
    .unwrap();
    let run = feeder(&r);
    close(run.nominal_a, 50.0);
    assert!(run.breaker_a >= 50.0);
    assert!(run.allowable_ampacity_a >= 50.0);
}

#[test]
fn balanced_load_does_not_change() {
    // Cargas entre fases a 240 V: 4,800 W / 240 = 20 A, sin paso nuevo.
    let r = calculate(&project(
        SPLIT,
        "LineToLine",
        &[(&["A", "B"], 2400.0, 1.0), (&["A", "B"], 2400.0, 1.0)],
    ))
    .unwrap();
    let run = feeder(&r);
    close(run.nominal_a, 20.0);
    assert!(phase_step(run).is_none());
}

#[test]
fn three_phase_uses_the_heavier_phase() {
    // 3F-4H 220/127 V, fp 1: A 3,000 W, B 2,000 W, C 1,000 W.
    // Balanceada: 6,000 / (√3 · 220) = 15.746 A; k = 3 × 3,000 / 6,000 = 1.5.
    let mut p = project(
        WYE,
        "ThreePhase",
        &[
            (&["A"], 3000.0, 1.0),
            (&["B"], 2000.0, 1.0),
            (&["C"], 1000.0, 1.0),
        ],
    );
    p.panels[0].feeder.overrides.nonlinear = Some(false);
    let r = calculate(&p).unwrap();
    let run = feeder(&r);
    close(run.nominal_a, 1.5 * 6000.0 / (3f64.sqrt() * 220.0));
}

#[test]
fn single_phase_feeder_has_no_factor() {
    // 1F-2H: una sola fase, la corriente ya es la de su fase.
    let r = calculate(&project(
        SPLIT,
        "LineToNeutral",
        &[(&["A"], 1200.0, 1.0), (&["A"], 1200.0, 1.0)],
    ))
    .unwrap();
    let run = feeder(&r);
    close(run.nominal_a, 20.0);
    assert!(phase_step(run).is_none());
}

#[test]
fn minimum_lighting_is_spread_evenly() {
    // Tienda de 300 m² (33 VA/m²): mínima de 9,900 VA. Alumbrado capturado
    // de 3,000 W, fp 1, todo en la fase A. La mínima agrega 6,900 VA que no
    // están en ninguna fase: fase A = 3,000 + 6,900 / 2 = 6,450 VA.
    // I = 6,450 / 120 = 53.75 A (balanceada 41.25 A; sin repartir la
    // mínima saldría 82.5 A).
    let mut p = project(SPLIT, "LineToLine", &[(&["A"], 3000.0, 1.0)]);
    p.occupancy = Some("stores".into());
    p.panels[0].feeder.demand = ieestudio_project::Demand::Article220;
    p.panels[0].circuits[0].load.kind = ieestudio_project::LoadKind::Lighting;
    p.panels[0].areas = vec![ieestudio_project::Area {
        description: "Local".into(),
        occupancy: None,
        m2: 300.0,
    }];
    let r = calculate(&p).unwrap();
    close(r.panels[0].demanded_va, 9900.0);
    let run = feeder(&r);
    close(run.nominal_a, 53.75);
    let step = phase_step(run).unwrap();
    assert!(
        step.substitution
            .contains("k = 1 + 1.0000 × 0.3030 = 1.3030"),
        "{}",
        step.substitution
    );
    // Con la caída con la carga capturada, la caída usa los 3,000 VA en la
    // fase A: I_A = 3,000 / 120 = 25 A, I_B = 0, y el neutro regresa los
    // 25 A (decisión 0040): I_eq = 2 · 25 − 0 = 50 A.
    p.settings.drop_with_installed_load = true;
    let on = calculate(&p).unwrap();
    let drop = feeder(&on)
        .steps
        .iter()
        .find(|s| s.title == "Caída de tensión")
        .unwrap();
    assert!(
        drop.note
            .as_deref()
            .unwrap()
            .contains("× 4.0000 (fase más cargada y neutro, 3k − 2) = 50.00 A:"),
        "{:?}",
        drop.note
    );
    close(feeder(&on).nominal_a, 53.75);
}
