//! Caída con la resistencia a la temperatura de las terminales y con la
//! acometida (decisión 0045).

use ieestudio_core::Size;
use ieestudio_project::{calculate, example, ServiceConductor, Status};

fn resistance_step(run: &ieestudio_project::Run) -> Option<&ieestudio_project::Step> {
    run.steps
        .iter()
        .find(|s| s.title == "Ajuste de la resistencia por temperatura")
}

#[test]
fn la_resistancia_va_a_la_temperatura_de_las_terminales_de_cada_tramo() {
    let base = example::house();
    let before = calculate(&base).unwrap();
    let mut project = base.clone();
    project.settings.resistance_at_terminals = true;
    let after = calculate(&project).unwrap();
    // Circuitos de 100 A o menos: terminales de 60 °C, R × (1 − 15 α).
    for (b, a) in before.panels[0]
        .circuits
        .iter()
        .zip(&after.panels[0].circuits)
    {
        let (rb, ra) = (b.run.as_ref().unwrap(), a.run.as_ref().unwrap());
        // Con menos resistencia el calibre por caída puede bajar; con el
        // mismo calibre, la caída baja en la proporción de R.
        if ra.size == rb.size {
            assert!(ra.drop_percent < rb.drop_percent, "{}", a.id);
        }
        let step = resistance_step(ra).expect("sin el paso del ajuste");
        assert!(
            step.substitution.contains("(60 − 75)"),
            "{}",
            step.substitution
        );
        assert!(step
            .note
            .as_deref()
            .unwrap()
            .contains("terminales del tramo"));
        assert!(step
            .references
            .iter()
            .any(|r| r.clause.as_deref() == Some("110-14(c)")));
        // La corriente y el interruptor no cambian.
        assert_eq!(ra.nominal_a, rb.nominal_a);
        assert_eq!(ra.breaker_a, rb.breaker_a);
    }
    // Con el equipo marcado para 75 °C, la resistencia queda a 75 °C.
    project.settings.terminals_75c = true;
    let marked = calculate(&project).unwrap();
    let run = marked.panels[0].circuits[0].run.as_ref().unwrap();
    let step = resistance_step(run).unwrap();
    assert!(
        step.substitution.contains("(75 − 75)"),
        "{}",
        step.substitution
    );
}

#[test]
fn la_caida_de_la_acometida_se_suma_a_la_acumulada() {
    let base = example::house();
    let before = calculate(&base).unwrap();
    let mut project = base.clone();
    project.source.service = Some(ServiceConductor {
        size: Size::new("6"),
        conductors_per_phase: 1,
        length_m: 10.0,
    });
    let after = calculate(&project).unwrap();
    let (fb, fa) = (
        before.panels[0].feeder.run.as_ref().unwrap(),
        after.panels[0].feeder.run.as_ref().unwrap(),
    );
    // El alimentador no cambia; su acumulada lleva la acometida.
    assert_eq!(fa.drop_percent, fb.drop_percent);
    let service = fa.cumulative_drop_percent - fa.drop_percent;
    assert!(service > 0.0);
    let step = fa
        .steps
        .iter()
        .find(|s| s.title == "Caída de la acometida")
        .expect("sin el paso de la acometida");
    assert!(
        step.substitution.contains(&format!("{service:.2} %")),
        "{}",
        step.substitution
    );
    // Y cada circuito la arrastra.
    for (b, a) in before.panels[0]
        .circuits
        .iter()
        .zip(&after.panels[0].circuits)
    {
        let d = a.run.as_ref().unwrap().cumulative_drop_percent
            - b.run.as_ref().unwrap().cumulative_drop_percent;
        assert!((d - service).abs() < 1e-9, "{}", a.id);
    }
    // Con más acometida, más caída: lo que dice la fórmula.
    project.source.service.as_mut().unwrap().length_m = 20.0;
    let longer = calculate(&project).unwrap();
    let f2 = longer.panels[0].feeder.run.as_ref().unwrap();
    assert!(((f2.cumulative_drop_percent - f2.drop_percent) - 2.0 * service).abs() < 1e-9);
}

#[test]
fn una_acometida_invalida_no_se_supone() {
    let mut project = example::house();
    project.source.service = Some(ServiceConductor {
        size: Size::new("6"),
        conductors_per_phase: 1,
        length_m: -3.0,
    });
    let result = calculate(&project).unwrap();
    let feeder = &result.panels[0].feeder;
    assert!(feeder.run.is_none());
    assert_eq!(feeder.status, Status::NotEvaluated);
}

#[test]
fn sin_estas_opciones_el_archivo_no_cambia() {
    let text = example::house().to_json();
    assert!(!text.contains("resistance_at_terminals"));
    assert!(!text.contains("\"service\""));
}

/// La Tabla 250-66 elige el conductor al electrodo por la acometida.
#[test]
fn el_conductor_al_electrodo_sale_de_la_acometida() {
    let mut project = example::house();
    let before = calculate(&project).unwrap().grounding_electrode.unwrap();
    project.source.service = Some(ServiceConductor {
        size: Size::new("250"),
        conductors_per_phase: 1,
        length_m: 5.0,
    });
    let after = calculate(&project).unwrap().grounding_electrode.unwrap();
    assert!(after.service.contains("250 kcmil"), "{}", after.service);
    assert_ne!(after.size, before.size);
}
