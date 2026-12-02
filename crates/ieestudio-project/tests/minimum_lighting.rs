//! Carga mínima de alumbrado con el área total en el general y caída de
//! tensión con la carga capturada (decisión 0037). Los valores esperados se
//! calcularon a mano.
//!
//! Proyecto: tienda (Tabla 220-12, 33 VA/m²; Tabla 220-42, 100 %), 1F-3H
//! 240/120 V. El tablero G (300 m²) alimenta al subtablero A, que tiene un
//! circuito de alumbrado de 3,000 W a 240 V (fases balanceadas) con fp 1 y
//! carga continua.

use ieestudio_project::{calculate, MinimumLighting, PanelResult, Project, Status};

const PROJECT: &str = r#"{
  "format_version": 6,
  "name": "Mínima de alumbrado",
  "profile": "nom-001-sede-2012",
  "occupancy": "stores",
  "settings": { "material": "Copper", "insulation": "Thhw", "conduit": "Pvc40" },
  "source": {
    "name": "Acometida",
    "system": { "line_to_line_v": 240.0, "line_to_neutral_v": 120.0, "topology": "SinglePhaseThreeWire" },
    "supplier": "CFE"
  },
  "panels": [
    {
      "id": "G", "name": "Tablero G", "parent": null, "kind": "LineToLine",
      "feeder": { "length_m": 30.0, "demand": "Article220", "has_neutral": true, "overrides": {} },
      "areas": [ { "description": "Local", "occupancy": null, "m2": 300.0 } ],
      "circuits": []
    },
    {
      "id": "A", "name": "Tablero A", "parent": "G", "kind": "LineToLine",
      "feeder": { "length_m": 10.0, "demand": "Article220", "has_neutral": true, "overrides": {} },
      "circuits": [
        {
          "id": "A-1", "name": "Alumbrado", "kind": "LineToLine", "phases": ["A", "B"],
          "load": { "power_w": 3000.0, "power_factor": 1.0, "continuous": true, "kind": "Lighting" },
          "length_m": 10.0, "has_neutral": true, "overrides": {}
        }
      ]
    }
  ]
}"#;

fn project() -> Project {
    let mut p = Project::from_json(PROJECT).unwrap();
    p.settings.fault_study = false;
    p
}

fn panel<'a>(result: &'a ieestudio_project::ProjectResult, id: &str) -> &'a PanelResult {
    result.panels.iter().find(|p| p.id == id).unwrap()
}

fn load_check(panel: &PanelResult) -> &ieestudio_project::Check {
    panel
        .feeder
        .checks
        .iter()
        .find(|c| c.name == "Carga del alimentador")
        .unwrap()
}

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1e-6,
        "se esperaba {expected}, se obtuvo {actual}"
    );
}

#[test]
fn by_default_a_subpanel_without_area_is_not_evaluated() {
    let result = calculate(&project()).unwrap();
    // G: mínima de 300 m² × 33 VA/m² = 9,900 VA, mayor que los 3,000 VA
    // capturados.
    close(panel(&result, "G").demanded_va, 9900.0);
    let a = load_check(panel(&result, "A"));
    assert_eq!(a.status, Status::NotEvaluated);
    assert!(a.detail.contains("falta el área"), "{}", a.detail);
}

#[test]
fn total_at_source_evaluates_subpanels_with_their_captured_load() {
    let mut p = project();
    p.settings.minimum_lighting = MinimumLighting::TotalAtSource;
    let result = calculate(&p).unwrap();
    // El general sigue con la mínima del área total.
    let g = panel(&result, "G");
    close(g.demanded_va, 9900.0);
    let run = g.feeder.run.as_ref().unwrap();
    // 9,900 VA / 240 V = 41.25 A; todo continuo: 1.25 · 41.25 = 51.5625 A.
    close(run.nominal_a, 41.25);
    close(run.design_a, 51.5625);
    // El subtablero usa sus 3,000 VA y se evalúa.
    let a = panel(&result, "A");
    close(a.demanded_va, 3000.0);
    let check = load_check(a);
    assert_eq!(check.status, Status::Complies);
    assert!(check.detail.contains("área total"), "{}", check.detail);
    // Normativa: la verificación cita 220-12 y la memoria lo anota.
    assert!(check
        .references
        .iter()
        .any(|r| r.clause.as_deref().is_some_and(|c| c.contains("220-12"))));
    let note = result
        .verdict
        .out_of_scope
        .iter()
        .find(|o| o.name == "Carga mínima de alumbrado por tablero")
        .expect("anotada");
    assert!(
        note.resolve_with.contains("Tablero A se calculó"),
        "{}",
        note.resolve_with
    );
    let step = a
        .feeder
        .run
        .as_ref()
        .unwrap()
        .steps
        .iter()
        .find(|s| s.title == "Carga: alumbrado general")
        .unwrap();
    assert!(step.note.as_deref().unwrap_or("").contains("área total"));
}

#[test]
fn a_subpanel_with_its_own_area_keeps_its_minimum() {
    let mut p = project();
    p.settings.minimum_lighting = MinimumLighting::TotalAtSource;
    p.panels[1].areas = vec![ieestudio_project::Area {
        description: "Bodega".into(),
        occupancy: None,
        m2: 100.0,
    }];
    let result = calculate(&p).unwrap();
    // 100 m² × 33 VA/m² = 3,300 VA, mayor que 3,000 VA.
    close(panel(&result, "A").demanded_va, 3300.0);
    assert!(result
        .verdict
        .out_of_scope
        .iter()
        .all(|o| o.name != "Carga mínima de alumbrado por tablero"));
    // G suma su área propia y la del subtablero, y avisa.
    close(panel(&result, "G").demanded_va, 400.0 * 33.0);
    assert!(result
        .warnings
        .iter()
        .any(|w| w.contains("se suman las dos")));
}

#[test]
fn drop_uses_the_captured_load_when_asked() {
    let off = calculate(&project()).unwrap();
    let mut p = project();
    p.settings.drop_with_installed_load = true;
    let on = calculate(&p).unwrap();
    let before = panel(&off, "G").feeder.run.as_ref().unwrap();
    let after = panel(&on, "G").feeder.run.as_ref().unwrap();
    // Dimensionamiento igual: la mínima sigue mandando.
    close(after.nominal_a, before.nominal_a);
    close(after.design_a, before.design_a);
    close(after.breaker_a, before.breaker_a);
    assert_eq!(after.size, before.size);
    // La caída es proporcional a la corriente: 3,000 / 9,900 de la anterior,
    // con I = 41.25 · 3,000 / 9,900 = 12.50 A.
    close(after.drop_percent, before.drop_percent * 3000.0 / 9900.0);
    let step = after
        .steps
        .iter()
        .find(|s| s.title == "Caída de tensión")
        .unwrap();
    assert!(
        step.note.as_deref().unwrap().contains("= 12.50 A"),
        "{:?}",
        step.note
    );
    assert!(step.substitution.contains("12.50"), "{}", step.substitution);
    // La caída acumulada del subtablero baja con la del general.
    let a_off = panel(&off, "A").feeder.run.as_ref().unwrap();
    let a_on = panel(&on, "A").feeder.run.as_ref().unwrap();
    close(a_on.drop_percent, a_off.drop_percent);
    close(
        a_on.cumulative_drop_percent,
        after.drop_percent + a_on.drop_percent,
    );
}

#[test]
fn without_a_minimum_above_the_load_nothing_changes() {
    let mut p = project();
    p.panels[0].areas[0].m2 = 50.0; // 1,650 VA < 3,000 VA capturados
    let off = calculate(&p).unwrap();
    p.settings.drop_with_installed_load = true;
    let on = calculate(&p).unwrap();
    let a = panel(&off, "G").feeder.run.as_ref().unwrap();
    let b = panel(&on, "G").feeder.run.as_ref().unwrap();
    close(a.drop_percent, b.drop_percent);
    let step = b
        .steps
        .iter()
        .find(|s| s.title == "Caída de tensión")
        .unwrap();
    assert!(!step
        .note
        .as_deref()
        .unwrap_or("")
        .contains("carga capturada"));
}

#[test]
fn settings_are_written_only_when_changed() {
    let p = project();
    let json = p.to_json();
    assert!(!json.contains("minimum_lighting"));
    assert!(!json.contains("drop_with_installed_load"));
    let mut p = p;
    p.settings.minimum_lighting = MinimumLighting::TotalAtSource;
    p.settings.drop_with_installed_load = true;
    let json = p.to_json();
    assert!(
        json.contains("\"minimum_lighting\": \"TotalAtSource\""),
        "{json}"
    );
    assert!(
        json.contains("\"drop_with_installed_load\": true"),
        "{json}"
    );
    let back = Project::from_json(&json).unwrap();
    assert_eq!(back.settings, p.settings);
}
