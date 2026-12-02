//! Datos inválidos antes de agregar la carga: factor de potencia (BT-01) y
//! superficies del artículo 220. Un dato inválido no es un dato faltante ni
//! un cero: el alimentador no se calcula con él y el mensaje lo dice.

use ieestudio_project::{calculate, Area, Check, Project, ProjectResult, Status};

/// Tienda 1F-3H 240/120 V con un tablero y dos circuitos de alumbrado de
/// 1,200 W a 240 V, fp 0.9, continuos.
fn project() -> Project {
    let json = r#"{
      "format_version": 6, "name": "Validación", "profile": "nom-001-sede-2012",
      "occupancy": "stores",
      "settings": { "material": "Copper", "insulation": "Thhw", "conduit": "Pvc40" },
      "source": { "name": "Acometida",
        "system": { "line_to_line_v": 240.0, "line_to_neutral_v": 120.0, "topology": "SinglePhaseThreeWire" },
        "supplier": "CFE" },
      "panels": [ {
        "id": "A", "name": "Tablero A", "parent": null, "kind": "LineToLine",
        "feeder": { "length_m": 10.0, "demand": "Article220", "has_neutral": true, "overrides": {} },
        "areas": [ { "description": "Local", "occupancy": null, "m2": 50.0 } ],
        "circuits": [
          { "id": "C-1", "name": "Alumbrado", "kind": "LineToLine", "phases": ["A", "B"],
            "load": { "power_w": 1200.0, "power_factor": 0.9, "continuous": true, "kind": "Lighting" },
            "length_m": 10.0, "has_neutral": false, "overrides": {} },
          { "id": "C-2", "name": "Alumbrado", "kind": "LineToLine", "phases": ["A", "B"],
            "load": { "power_w": 1200.0, "power_factor": 0.9, "continuous": true, "kind": "Lighting" },
            "length_m": 10.0, "has_neutral": false, "overrides": {} }
        ]
      } ]
    }"#;
    let mut p = Project::from_json(json).unwrap();
    p.settings.fault_study = false;
    p
}

fn load_check(r: &ProjectResult) -> &Check {
    r.panels[0]
        .feeder
        .checks
        .iter()
        .find(|c| c.name == "Carga del alimentador")
        .unwrap()
}

#[test]
fn valid_project_is_calculated() {
    // 2 × 1,200 / 0.9 = 2,666.67 VA, más que la mínima de 50 × 33 = 1,650 VA.
    let r = calculate(&project()).unwrap();
    assert!(r.panels[0].feeder.run.is_some());
    assert!((r.panels[0].demanded_va - 2400.0 / 0.9).abs() < 1e-6);
}

#[test]
fn invalid_power_factor_stops_the_feeder() {
    for pf in [0.0, -0.5, 1.2, f64::NAN, f64::INFINITY] {
        let mut p = project();
        p.panels[0].circuits[1].load.power_factor = pf;
        let r = calculate(&p).unwrap();
        let feeder = &r.panels[0].feeder;
        // No se calcula con 1,333 VA como si C-2 valiera 0 VA.
        assert!(
            feeder.run.is_none(),
            "fp {pf}: el alimentador no debe calcularse"
        );
        let detail = feeder
            .checks
            .iter()
            .map(|c| c.detail.as_str())
            .collect::<Vec<_>>()
            .join(" | ");
        assert!(
            detail.contains("el factor de potencia del circuito C-2 de A no es válido"),
            "fp {pf}: {detail}"
        );
        // El circuito mismo también lo marca.
        let c2 = r.panels[0].circuits.iter().find(|c| c.id == "C-2").unwrap();
        assert!(c2.run.is_none(), "fp {pf}");
    }
}

#[test]
fn invalid_area_is_not_a_captured_area() {
    for m2 in [0.0, -10.0, f64::NAN, f64::INFINITY] {
        let mut p = project();
        p.panels[0].areas[0].m2 = m2;
        let r = calculate(&p).unwrap();
        let check = load_check(&r);
        assert_eq!(check.status, Status::NotEvaluated, "m² {m2}");
        assert!(
            check
                .detail
                .contains("no es válida: debe ser mayor que 0 m²"),
            "m² {m2}: {}",
            check.detail
        );
        assert!(!check.detail.contains("falta el área"), "m² {m2}");
    }
}

#[test]
fn missing_area_says_it_is_missing() {
    let mut p = project();
    p.panels[0].areas.clear();
    let r = calculate(&p).unwrap();
    let check = load_check(&r);
    assert_eq!(check.status, Status::NotEvaluated);
    assert!(check.detail.contains("falta el área"), "{}", check.detail);
}

#[test]
fn no_floor_area_is_explicitly_not_applicable() {
    let mut p = project();
    p.panels[0].areas.clear();
    p.panels[0].no_floor_area = true;
    let r = calculate(&p).unwrap();
    let check = load_check(&r);
    assert_eq!(check.status, Status::Complies);
    assert!(check.detail.contains("no aplica"), "{}", check.detail);
    assert!(check
        .references
        .iter()
        .any(|r| r.clause.as_deref().is_some_and(|c| c.contains("220-12"))));
    // Se calcula con la carga capturada.
    assert!((r.panels[0].demanded_va - 2400.0 / 0.9).abs() < 1e-6);
    // Un área capturada manda sobre la marca.
    p.panels[0].areas = vec![Area {
        description: "Local".into(),
        occupancy: None,
        m2: 200.0,
    }];
    let r = calculate(&p).unwrap();
    assert!((r.panels[0].demanded_va - 200.0 * 33.0).abs() < 1e-6);
}

#[test]
fn no_floor_area_is_written_only_when_set() {
    let mut p = project();
    assert!(!p.to_json().contains("no_floor_area"));
    p.panels[0].no_floor_area = true;
    let json = p.to_json();
    assert!(json.contains("\"no_floor_area\": true"));
    assert!(Project::from_json(&json).unwrap().panels[0].no_floor_area);
}
