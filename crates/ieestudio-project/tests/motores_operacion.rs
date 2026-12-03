//! Motores sin placa (decisión 0044): la caída con la corriente de
//! operación cuando se conoce, y el relevador de sobrecarga como ajuste en
//! obra.

use ieestudio_project::{calculate, example, Project, ProjectResult, RunResult, Status};

/// La bomba del ejemplo: ½ hp a 127 V, 9.8 A de la Tabla 430-248.
fn pump_index(project: &Project) -> usize {
    project.panels[0]
        .circuits
        .iter()
        .position(|c| c.load.motor.is_some())
        .expect("el ejemplo tiene una bomba")
}

fn pump(result: &ProjectResult, k: usize) -> &RunResult {
    &result.panels[0].circuits[k]
}

#[test]
fn la_caida_usa_la_corriente_de_operacion_y_el_resto_la_de_tabla() {
    let base = example::house();
    let k = pump_index(&base);
    let before = calculate(&base).unwrap();
    let run0 = pump(&before, k).run.clone().unwrap();

    let mut project = base.clone();
    let motor = project.panels[0].circuits[k].load.motor.as_mut().unwrap();
    motor.running_a = Some(6.5);
    motor.running_source = "ficha técnica".into();
    let after = calculate(&project).unwrap();
    let run = pump(&after, k).run.clone().unwrap();

    // Corriente, diseño, interruptor y calibre: los de la tabla, sin cambio
    // (430-6(a)(1)).
    assert_eq!(run.nominal_a, run0.nominal_a);
    assert_eq!(run.design_a, run0.design_a);
    assert_eq!(run.breaker_a, run0.breaker_a);
    assert_eq!(run.size, run0.size);
    // La caída baja en la proporción de las corrientes.
    let ratio = 6.5 / run0.nominal_a;
    assert!((run.drop_percent - run0.drop_percent * ratio).abs() < 1e-9);
    let step = run
        .steps
        .iter()
        .find(|s| s.title == "Caída de tensión")
        .unwrap();
    let note = step.note.as_deref().unwrap();
    assert!(
        note.contains("corriente de operación del motor, 6.5 A de operación (ficha técnica)"),
        "{note}"
    );
    assert!(note.contains("430-6(a)(1)"), "{note}");

    // El alimentador: la misma corriente nominal, menos caída.
    let f0 = before.panels[0].feeder.run.as_ref().unwrap();
    let f1 = after.panels[0].feeder.run.as_ref().unwrap();
    assert_eq!(f1.nominal_a, f0.nominal_a);
    assert!(f1.drop_percent < f0.drop_percent);
    let note = f1
        .steps
        .iter()
        .find(|s| s.title == "Caída de tensión")
        .and_then(|s| s.note.as_deref())
        .unwrap();
    assert!(
        note.contains("corriente de operación y no con la de tabla"),
        "{note}"
    );
}

#[test]
fn con_la_potencia_de_entrada_la_corriente_sale_de_v_y_fp() {
    let mut project = example::house();
    let k = pump_index(&project);
    let circuit = &mut project.panels[0].circuits[k];
    let pf = circuit.load.power_factor;
    circuit.load.motor.as_mut().unwrap().running_w = Some(700.0);
    let result = calculate(&project).unwrap();
    let run = pump(&result, k).run.clone().unwrap();
    let base = calculate(&example::house()).unwrap();
    let run0 = pump(&base, k).run.clone().unwrap();
    let running = 700.0 / (127.0 * pf);
    assert!((run.drop_percent - run0.drop_percent * running / run0.nominal_a).abs() < 1e-9);
}

#[test]
fn un_dato_de_operacion_invalido_no_se_usa() {
    let mut project = example::house();
    let k = pump_index(&project);
    project.panels[0].circuits[k]
        .load
        .motor
        .as_mut()
        .unwrap()
        .running_a = Some(0.0);
    let result = calculate(&project).unwrap();
    let item = pump(&result, k);
    assert_ne!(item.status, Status::Complies);
    assert!(item.checks.iter().any(|c| c
        .detail
        .contains("corriente de operación del motor debe ser mayor que cero")));
}

#[test]
fn sin_placa_el_relevador_es_un_ajuste_en_obra() {
    let project = example::house();
    let k = pump_index(&project);
    let result = calculate(&project).unwrap();
    let item = pump(&result, k);
    let overload = item.checks.iter().find(|c| c.name == "Sobrecarga").unwrap();
    // Sigue pendiente: nada se marca conforme sin la verificación.
    assert_eq!(overload.status, Status::NotEvaluated);
    assert!(overload.is_on_site());
    assert!(
        overload.detail.contains("hasta 115 %"),
        "{}",
        overload.detail
    );
    assert!(!overload.detail.contains("falta"));
    // El dictamen lo cuenta aparte y no lo declara conforme.
    assert!(result.verdict.on_site_checks >= 1);
    let lines = result.verdict.lines("NOM-001-SEDE-2012");
    assert!(
        lines[1].2.contains("ajuste que se hace en obra"),
        "{}",
        lines[1].2
    );
    assert_ne!(lines[1].1, Status::Complies);
    // Con la placa, se calcula como siempre.
    let mut with = project.clone();
    with.panels[0].circuits[k]
        .load
        .motor
        .as_mut()
        .unwrap()
        .nameplate_a = Some(8.0);
    let result = calculate(&with).unwrap();
    let overload = pump(&result, k)
        .checks
        .iter()
        .find(|c| c.name == "Sobrecarga")
        .unwrap()
        .clone();
    assert_eq!(overload.status, Status::Complies);
    assert_eq!(result.verdict.on_site_checks, 0);
}

#[test]
fn sin_dato_de_operacion_el_archivo_no_cambia() {
    let text = example::house().to_json();
    for key in ["running_a", "running_w", "running_source"] {
        assert!(!text.contains(key), "{key}");
    }
}
