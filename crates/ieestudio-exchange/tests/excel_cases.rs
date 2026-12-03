//! El cuadro de cargas va y vuelve de Excel sin perder datos.

use ieestudio_exchange::{export_xlsx, import_xlsx, CIRCUITS_SHEET};
use ieestudio_project::{calculate, example, LoadKind, Project};
use rust_xlsxwriter::Workbook;

fn empty_like(project: &Project) -> Project {
    let mut empty = project.clone();
    empty.panels.clear();
    empty
}

#[test]
fn export_and_import_round_trip() {
    let house = example::house();
    let result = calculate(&house).unwrap();
    let bytes = export_xlsx(&house, Some(&result)).unwrap();
    assert!(bytes.starts_with(b"PK"), "un .xlsx es un zip");

    // Al importarlo en un proyecto sin tableros, se crean el tablero y sus
    // circuitos con los mismos datos.
    let mut target = empty_like(&house);
    let report = import_xlsx(&mut target, &bytes).unwrap();
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert_eq!(report.circuits_added, house.panels[0].circuits.len());
    assert_eq!(report.panels_created, vec!["TG-1".to_string()]);
    let (a, b) = (&house.panels[0], &target.panels[0]);
    assert_eq!(a.name, b.name);
    assert_eq!(a.feeder.length_m, b.feeder.length_m);
    for (x, y) in a.circuits.iter().zip(&b.circuits) {
        assert_eq!(x.id, y.id);
        assert_eq!(x.name, y.name);
        assert_eq!(x.kind, y.kind);
        assert_eq!(x.phases, y.phases);
        assert_eq!(x.load.kind, y.load.kind);
        assert_eq!(x.load.continuous, y.load.continuous);
        assert_eq!(x.load.power_w, y.load.power_w);
        assert_eq!(x.length_m, y.length_m);
        assert_eq!(x.load.motor, y.load.motor);
        assert_eq!(x.load.compressor, y.load.compressor);
        assert_eq!(x.overrides.size, y.overrides.size);
    }

    // Al importarlo sobre el mismo proyecto todo se actualiza y nada cambia.
    let mut same = house.clone();
    let report = import_xlsx(&mut same, &bytes).unwrap();
    assert_eq!(report.circuits_updated, house.panels[0].circuits.len());
    assert_eq!(report.circuits_added, 0);
    assert_eq!(same, house);
}

/// Una hoja escrita a mano: columnas en otro orden, sin las opcionales, con
/// abreviaturas y con filas malas que se informan sin detener la importación.
#[test]
fn a_hand_written_sheet_is_imported_with_its_errors() {
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    sheet.set_name(CIRCUITS_SHEET).unwrap();
    let rows: [[&str; 7]; 6] = [
        [
            "ID",
            "Tablero",
            "Potencia W",
            "Tipo de carga",
            "Conexión",
            "Fases",
            "Motor hp",
        ],
        ["L-1", "TA", "1500", "Alumbrado", "1F", "a", ""],
        ["M-1", "TA", "", "Motor", "3F", "ABC", "7-1/2"],
        ["X-1", "TA", "mil", "General", "1 fase", "B", ""],
        ["X-2", "TA", "100", "Calefactor", "1 fase", "B", ""],
        ["M-2", "TA", "", "Motor", "3F", "ABC", ""],
    ];
    for (r, row) in rows.iter().enumerate() {
        for (c, value) in row.iter().enumerate() {
            sheet.write_string(r as u32, c as u16, *value).unwrap();
        }
    }
    let bytes = book.save_to_buffer().unwrap();
    let mut project = empty_like(&example::house());
    let report = import_xlsx(&mut project, &bytes).unwrap();
    assert_eq!(report.circuits_added, 2);
    assert_eq!(report.errors.len(), 3, "{:?}", report.errors);
    assert!(report.errors[0].contains("fila 4") && report.errors[0].contains("mil"));
    assert!(report.errors[1].contains("Calefactor"));
    assert!(report.errors[2].contains("Motor hp"));
    let panel = &project.panels[0];
    assert_eq!(panel.circuits[0].load.kind, LoadKind::Lighting);
    assert_eq!(panel.circuits[0].load.power_w, Some(1500.0));
    assert_eq!(panel.circuits[1].load.kind, LoadKind::Motor);
    assert_eq!(panel.circuits[1].load.motor.as_ref().unwrap().hp, "7-1/2");
    assert!(report.summary().contains("2 circuitos nuevos"));
}

#[test]
fn a_sheet_without_the_key_columns_is_rejected() {
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    sheet.write_string(0, 0, "Circuito").unwrap();
    let bytes = book.save_to_buffer().unwrap();
    let mut project = example::house();
    let error = import_xlsx(&mut project, &bytes).unwrap_err();
    assert!(error.contains("Tablero"), "{error}");
    assert!(import_xlsx(&mut project, b"no es excel").is_err());
}

/// Un tablero con áreas de distinto tipo las conserva al volver de Excel, y
/// un área total distinta no las aplasta: se informa.
#[test]
fn areas_by_type_survive_the_round_trip() {
    let mut house = example::house();
    house.panels[0].areas.push(ieestudio_project::Area {
        description: "Pasillos".into(),
        occupancy: Some("halls_corridors".into()),
        m2: 20.0,
    });
    let bytes = export_xlsx(&house, None).unwrap();
    let mut same = house.clone();
    let report = import_xlsx(&mut same, &bytes).unwrap();
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert_eq!(same.panels[0].areas, house.panels[0].areas);

    // Un libro con otra área total.
    let mut changed = house.clone();
    changed.panels[0].areas.truncate(1);
    changed.panels[0].areas[0].m2 = 200.0;
    let bytes = export_xlsx(&changed, None).unwrap();
    let mut target = house.clone();
    let report = import_xlsx(&mut target, &bytes).unwrap();
    assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
    assert_eq!(target.panels[0].areas, house.panels[0].areas);
}

/// Cuadro de cargas en formato de entrega (decisión 0042): una hoja por
/// tablero con el catálogo, las piezas y lo calculado.
#[test]
fn el_cuadro_de_entrega_lleva_el_catalogo_y_lo_calculado() {
    use calamine::{open_workbook_from_rs, Data, Reader, Xlsx};
    use ieestudio_exchange::{installed_by_kind, SUMMARY_SHEET};
    use ieestudio_project::CatalogItem;

    let mut house = example::house();
    let panel = &mut house.panels[0];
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
    panel.set_pieces(0, "Lámpara 60×60", 10);
    panel.set_pieces(0, "Contacto doble", 2);
    let result = calculate(&house).unwrap();
    let bytes = export_xlsx(&house, Some(&result)).unwrap();
    let mut book: Xlsx<_> = open_workbook_from_rs(std::io::Cursor::new(bytes.clone())).unwrap();
    let names = book.sheet_names();
    assert_eq!(names[0], SUMMARY_SHEET);
    let tab = format!("TAB {}", house.panels[0].id);
    assert_eq!(names[1], tab);
    // Las hojas de captura siguen ahí: el libro se puede volver a importar.
    assert!(names.iter().any(|n| n == CIRCUITS_SHEET));

    let range = book.worksheet_range(&tab).unwrap();
    let text = |r: u32, c: u32| match range.get_value((r, c)) {
        Some(Data::String(s)) => s.clone(),
        Some(Data::Float(f)) => format!("{f}"),
        Some(Data::Int(i)) => format!("{i}"),
        _ => String::new(),
    };
    assert!(text(0, 0).starts_with("CUADRO DE CARGAS"));
    // Encabezado: nombre de cada tipo y su potencia por pieza.
    assert_eq!(text(8, 2), "Lámpara 60×60");
    assert_eq!(text(9, 2), "40");
    assert_eq!(text(8, 3), "Contacto doble");
    assert_eq!(text(9, 3), "180");
    // Primer circuito: posición, descripción, piezas y potencia total.
    let first = &house.panels[0].circuits[0];
    assert!(!text(10, 0).is_empty());
    assert_eq!(text(10, 1), first.name);
    assert_eq!(text(10, 2), "10");
    assert_eq!(text(10, 3), "2");
    assert_eq!(text(10, 4), "760");
    // La fila del total es la del alimentador, con la carga instalada.
    let total_row = (10..60)
        .find(|r| text(*r, 0).starts_with("TOTAL"))
        .expect("sin fila de total");
    assert_eq!(text(total_row, 2), "10");
    assert_eq!(
        text(total_row, 4),
        format!("{}", result.panels[0].connected_w.round())
    );

    // Carga instalada por tipo: las piezas con el tipo del catálogo.
    let kinds = installed_by_kind(&house, &result);
    let lighting = kinds
        .iter()
        .find(|(k, _)| *k == LoadKind::Lighting)
        .map(|(_, w)| *w)
        .unwrap();
    assert!(lighting >= 400.0);

    // Y el libro se vuelve a importar sin errores ni cambiar las potencias
    // de los circuitos con piezas.
    let mut again = house.clone();
    let report = import_xlsx(&mut again, &bytes).unwrap();
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert_eq!(again.panels[0].circuits[0].load.power_w, Some(760.0));
}
