//! Terminales marcadas para 75 °C en circuitos de 100 A o menos
//! (110-14(c)(1)(a)(4), decisión 0039). Valores de la Tabla 310-15(b)(16),
//! cobre: 6 AWG 55 A a 60 °C y 65 A a 75 °C; 4 AWG 70 A a 60 °C.
//!
//! Caso: salida de un inversor de 48 A continuos a 240 V (Casa del Jubilado,
//! Silao). Corriente de diseño 1.25 · 48 = 60 A, interruptor de 60 A.

use ieestudio_core::{Insulation, Size, System};
use ieestudio_project::quick::{quick_circuit, QuickInput};
use ieestudio_project::{calculate, Project, Run};
use ieestudio_rules::Profile;

/// Un tablero 1F-3H con un circuito entre fases de 11,520 W, fp 1, continuo.
fn project(watts: f64) -> Project {
    let json = format!(
        r#"{{
      "format_version": 6, "name": "Terminales", "profile": "nom-001-sede-2012",
      "settings": {{ "material": "Copper", "insulation": "Thhw", "conduit": "Pvc40" }},
      "source": {{ "name": "Acometida",
        "system": {{ "line_to_line_v": 240.0, "line_to_neutral_v": 120.0, "topology": "SinglePhaseThreeWire" }},
        "supplier": "CFE" }},
      "panels": [ {{
        "id": "G", "name": "Tablero G", "parent": null, "kind": "LineToLine",
        "feeder": {{ "length_m": 5.0, "demand": "Full", "has_neutral": true, "overrides": {{}} }},
        "circuits": [
          {{ "id": "SFV", "name": "Salida del inversor", "kind": "LineToLine", "phases": ["A", "B"],
            "load": {{ "power_w": {watts}, "power_factor": 1.0, "continuous": true, "kind": "General" }},
            "length_m": 10.0, "has_neutral": true, "overrides": {{}} }}
        ]
      }} ]
    }}"#
    );
    let mut p = Project::from_json(&json).unwrap();
    p.settings.fault_study = false;
    p
}

fn circuit(p: &Project) -> Run {
    let r = calculate(p).unwrap();
    r.panels[0].circuits[0].run.clone().unwrap()
}

fn ampacity_note(run: &Run) -> String {
    run.steps
        .iter()
        .find(|s| s.title == "Ampacidad del conductor")
        .and_then(|s| s.note.clone())
        .unwrap_or_default()
}

#[test]
fn by_default_60c_terminals_need_4_awg() {
    // 6 AWG a 60 °C lleva 55 A < 60 A: sube a 4 AWG (70 A).
    let run = circuit(&project(11520.0));
    assert!((run.design_a - 60.0).abs() < 1e-9);
    assert!((run.breaker_a - 60.0).abs() < 1e-9);
    assert_eq!(run.size, Size::new("4"));
    assert!(!ampacity_note(&run).contains("declaradas por el usuario"));
}

#[test]
fn project_with_75c_terminals_keeps_6_awg() {
    // 6 AWG a 75 °C lleva 65 A ≥ 60 A.
    let mut p = project(11520.0);
    p.settings.terminals_75c = true;
    let run = circuit(&p);
    assert_eq!(run.size, Size::new("6"));
    assert!((run.allowable_ampacity_a - 65.0).abs() < 1e-9);
    let note = ampacity_note(&run);
    assert!(note.contains("En terminales de 75 °C: 65 A"), "{note}");
    assert!(note.contains("110-14(c)(1)(a)(4)"), "{note}");
}

#[test]
fn a_run_can_override_the_project() {
    // Proyecto en 75 °C, pero este tramo con la regla: vuelve a 4 AWG.
    let mut p = project(11520.0);
    p.settings.terminals_75c = true;
    p.panels[0].circuits[0].overrides.terminals_75c = Some(false);
    assert_eq!(circuit(&p).size, Size::new("4"));
    // Proyecto con la regla, pero este tramo marcado para 75 °C: 6 AWG.
    let mut p = project(11520.0);
    p.panels[0].circuits[0].overrides.terminals_75c = Some(true);
    assert_eq!(circuit(&p).size, Size::new("6"));
}

#[test]
fn insulation_of_60c_still_limits() {
    // TW es de 60 °C: las terminales no pueden subir la columna del
    // aislamiento. 6 AWG TW: 55 A → 4 AWG.
    let mut p = project(11520.0);
    p.settings.terminals_75c = true;
    p.settings.insulation = Insulation::Tw;
    let run = circuit(&p);
    assert_eq!(run.size, Size::new("4"));
    assert!(!ampacity_note(&run).contains("declaradas por el usuario"));
}

#[test]
fn above_100_a_nothing_changes() {
    // 28,800 W / 240 = 120 A continuos → 150 A de diseño: ya es 75 °C.
    let off = circuit(&project(28800.0));
    let mut p = project(28800.0);
    p.settings.terminals_75c = true;
    let on = circuit(&p);
    assert_eq!(off.size, on.size);
    assert!((off.allowable_ampacity_a - on.allowable_ampacity_a).abs() < 1e-9);
    assert!(!ampacity_note(&on).contains("declaradas por el usuario"));
}

#[test]
fn quick_calculation_accepts_75c_terminals() {
    let input = QuickInput {
        system: System::SPLIT_240_120,
        kind: ieestudio_core::CircuitKind::LineToLine,
        load_in_amperes: true,
        current_a: 48.0,
        power_factor: 1.0,
        continuous: true,
        length_m: 10.0,
        size: Size::new("6"),
        insulation: Insulation::Thhw,
        has_neutral: true,
        ambient_c: 30.0,
        ..QuickInput::default()
    };
    let off = quick_circuit(Profile::nom_001_sede_2012(), &input).unwrap();
    let off = off.protection.unwrap();
    assert!((off.terminal_c - 60.0).abs() < 1e-9);
    assert!((off.allowable_ampacity_a - 55.0).abs() < 1e-9);
    assert!(!off.meets_ampacity);
    let on = quick_circuit(
        Profile::nom_001_sede_2012(),
        &QuickInput {
            terminals_75c: true,
            ..input
        },
    )
    .unwrap()
    .protection
    .unwrap();
    assert!((on.terminal_c - 75.0).abs() < 1e-9);
    assert!((on.allowable_ampacity_a - 65.0).abs() < 1e-9);
    assert!(on.meets_ampacity);
}

#[test]
fn settings_are_written_only_when_set() {
    let mut p = project(11520.0);
    assert!(!p.to_json().contains("terminals_75c"));
    p.settings.terminals_75c = true;
    p.panels[0].circuits[0].overrides.terminals_75c = Some(false);
    let json = p.to_json();
    assert!(json.contains("\"terminals_75c\": true"));
    assert!(json.contains("\"terminals_75c\": false"));
    let back = Project::from_json(&json).unwrap();
    assert!(back.settings.terminals_75c);
    assert_eq!(
        back.panels[0].circuits[0].overrides.terminals_75c,
        Some(false)
    );
}
