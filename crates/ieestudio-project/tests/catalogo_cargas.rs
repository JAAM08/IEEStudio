//! Catálogo de cargas por tablero (decisión 0042): la potencia de un
//! circuito con piezas es la suma de sus piezas.

use ieestudio_project::{calculate, example, CatalogItem, LoadKind, Pieces, Project};

fn with_catalog() -> Project {
    let mut project = example::house();
    let panel = &mut project.panels[0];
    panel.catalog = vec![
        CatalogItem {
            name: "Lámpara 60×60".into(),
            watts: 40.0,
            kind: LoadKind::Lighting,
        },
        CatalogItem {
            name: "Contacto doble".into(),
            watts: 180.0,
            kind: LoadKind::Receptacles,
        },
    ];
    panel.set_pieces(0, "Lámpara 60×60", 12);
    panel.set_pieces(0, "Contacto doble", 1);
    project
}

#[test]
fn la_potencia_es_la_suma_de_las_piezas() {
    let project = with_catalog();
    let circuit = &project.panels[0].circuits[0];
    assert_eq!(circuit.load.power_w, Some(12.0 * 40.0 + 180.0));
    // En el orden del catálogo.
    let items: Vec<&str> = circuit.pieces.iter().map(|p| p.item.as_str()).collect();
    assert_eq!(items, ["Lámpara 60×60", "Contacto doble"]);
    let result = calculate(&project).unwrap();
    assert_eq!(result.panels[0].circuits[0].load_w, Some(660.0));
}

#[test]
fn al_abrir_el_archivo_manda_el_catalogo() {
    let project = with_catalog();
    let mut text = project.to_json();
    // Un archivo editado a mano con otra potencia: al abrirlo se corrige.
    text = text.replacen("\"power_w\": 660.0", "\"power_w\": 999.0", 1);
    assert!(text.contains("999.0"));
    let back = Project::from_json(&text).unwrap();
    assert_eq!(back.panels[0].circuits[0].load.power_w, Some(660.0));
    assert_eq!(back.panels[0].catalog, project.panels[0].catalog);
}

#[test]
fn cambiar_el_catalogo_actualiza_los_circuitos() {
    let mut project = with_catalog();
    let panel = &mut project.panels[0];
    panel.catalog[0].watts = 36.0;
    panel.sync_catalog();
    assert_eq!(panel.circuits[0].load.power_w, Some(12.0 * 36.0 + 180.0));
    panel.rename_catalog_item("Lámpara 60×60", "Panel LED");
    assert_eq!(panel.circuits[0].pieces[0].item, "Panel LED");
    panel.remove_catalog_item(1);
    assert_eq!(panel.circuits[0].pieces.len(), 1);
    assert_eq!(panel.circuits[0].load.power_w, Some(12.0 * 36.0));
    // Sin piezas la potencia vuelve a capturarse: no se supone.
    panel.set_pieces(0, "Panel LED", 0);
    assert!(panel.circuits[0].pieces.is_empty());
    assert_eq!(panel.circuits[0].load.power_w, None);
}

#[test]
fn un_circuito_sin_tipos_del_catalogo_conserva_su_potencia() {
    let mut project = example::house();
    let before = project.panels[0].circuits[1].load.power_w;
    project.panels[0].circuits[1].pieces.push(Pieces {
        item: "De otro tablero".into(),
        count: 3,
    });
    assert!(!project.panels[0].sync_catalog());
    assert_eq!(project.panels[0].circuits[1].load.power_w, before);
}

#[test]
fn sin_catalogo_el_archivo_no_cambia() {
    let project = example::house();
    let text = project.to_json();
    assert!(!text.contains("\"catalog\""));
    assert!(!text.contains("\"pieces\""));
}
