//! Unifilar fase 3 (decisión 0043): hoja de papel, cajetín y nombres en
//! varios renglones, y DXF R2010 con bloques y atributos.

use std::collections::{BTreeMap, HashSet};

use ieestudio_diagrams::{block_tags, plan, Element};
use ieestudio_project::{calculate, example, SheetSize};

/// Pares código-valor de un DXF de texto.
fn pairs(dxf: &[u8]) -> Vec<(i32, String)> {
    let text = String::from_utf8(dxf.to_vec()).expect("R2010 va en UTF-8");
    let lines: Vec<&str> = text.lines().collect();
    lines
        .chunks(2)
        .filter(|c| c.len() == 2)
        .map(|c| (c[0].trim().parse().unwrap(), c[1].to_string()))
        .collect()
}

fn texts(diagram: &ieestudio_diagrams::Diagram) -> Vec<String> {
    diagram
        .elements
        .iter()
        .filter_map(|e| match e {
            Element::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn el_dxf_r2010_lleva_bloques_con_atributos() {
    let house = example::house();
    let result = calculate(&house).unwrap();
    let diagram = plan(&house, &result);
    assert!(!diagram.blocks.is_empty());
    let dxf = diagram.to_dxf();
    let p = pairs(&dxf);
    let value = |code: i32, after: &str| {
        let i = p.iter().position(|(_, v)| v == after).unwrap();
        p[i + 1..]
            .iter()
            .find(|(c, _)| *c == code)
            .unwrap()
            .1
            .clone()
    };
    assert_eq!(value(1, "$ACADVER"), "AC1024");
    assert_eq!(value(70, "$INSUNITS"), "4");
    // Cada handle es único y el siguiente libre es mayor que todos.
    // El encabezado lleva el siguiente libre con el mismo código 5.
    let tables = p.iter().position(|(_, v)| v == "TABLES").unwrap();
    let handles: Vec<u32> = p[tables..]
        .iter()
        .filter(|(c, _)| *c == 5 || *c == 105)
        .map(|(_, v)| u32::from_str_radix(v, 16).unwrap())
        .collect();
    let unique: HashSet<u32> = handles.iter().copied().collect();
    assert_eq!(unique.len(), handles.len(), "handles repetidos");
    let seed = u32::from_str_radix(&value(5, "$HANDSEED"), 16).unwrap();
    assert!(handles.iter().all(|h| *h < seed));
    // Un INSERT por símbolo, y cada bloque insertado está definido.
    let entities = p.iter().position(|(_, v)| v == "ENTITIES").unwrap();
    let inserts = p[entities..]
        .iter()
        .filter(|(c, v)| *c == 0 && v == "INSERT")
        .count();
    assert_eq!(inserts, diagram.blocks.len());
    let block_names: HashSet<&str> = diagram.blocks.iter().map(|b| b.name).collect();
    for name in &block_names {
        assert!(
            p.iter().any(|(c, v)| *c == 2 && v == name),
            "falta el bloque {name}"
        );
    }
    // Los atributos: cada interruptor de circuito lleva su ID, su ITM y su
    // calibre.
    let first = &house.panels[0].circuits[0];
    let run = result.panels[0].circuits[0].run.as_ref().unwrap();
    let breaker = diagram
        .blocks
        .iter()
        .find(|b| {
            b.name == "IEE-ITM"
                && b.attributes
                    .iter()
                    .any(|(t, v)| *t == "ID" && *v == first.id)
        })
        .expect("sin el interruptor del primer circuito");
    let itm = breaker
        .attributes
        .iter()
        .find(|(t, _)| *t == "ITM")
        .unwrap();
    assert_eq!(itm.1, format!("{}P-{:.0} A", run.poles, run.breaker_a));
    assert_eq!(block_tags("IEE-ITM"), ["ID", "ITM", "CALIBRE"]);
    let attribs = p.iter().filter(|(c, v)| *c == 0 && v == "ATTRIB").count();
    let expected: usize = diagram
        .blocks
        .iter()
        .filter(|b| !b.attributes.is_empty())
        .map(|b| block_tags(b.name).len())
        .sum();
    assert_eq!(attribs, expected);
    // Lo que no es símbolo va suelto: textos y polilíneas.
    let loose =
        diagram.elements.len() - diagram.blocks.iter().map(|b| b.range.len()).sum::<usize>();
    let drawn = p[entities..]
        .iter()
        .filter(|(c, v)| *c == 0 && (v == "TEXT" || v == "LWPOLYLINE"))
        .count();
    assert_eq!(drawn, loose);
    // Termina bien.
    assert_eq!(p.last().unwrap(), &(0, "EOF".to_string()));
}

#[test]
fn en_una_hoja_de_papel_todo_cabe_en_el_marco() {
    let mut house = example::house();
    house.info.plan_sheet = Some(SheetSize::Tabloid);
    let result = calculate(&house).unwrap();
    let diagram = plan(&house, &result);
    let (w, h) = SheetSize::Tabloid.size_mm();
    assert_eq!((diagram.width, diagram.height), (w, h));
    assert_eq!(diagram.paper, Some(SheetSize::Tabloid));
    let inside = |(x, y): (f64, f64)| (0.0..=w).contains(&x) && (0.0..=h).contains(&y);
    for e in &diagram.elements {
        match e {
            Element::Path { points, .. } => assert!(points.iter().all(|p| inside(*p))),
            Element::Rect { min, size, .. } => {
                assert!(inside(*min) && inside((min.0 + size.0, min.1 + size.1)))
            }
            Element::Text { pos, .. } => assert!(inside(*pos)),
        }
    }
    // El marco a 10 mm del borde.
    assert!(diagram.elements.iter().any(|e| matches!(
        e,
        Element::Rect { min, .. } if (min.0 - 10.0).abs() < 1e-9 && (min.1 - 10.0).abs() < 1e-9
    )));
    let all = texts(&diagram);
    assert!(all.iter().any(|t| t == "SIN ESCALA"));
    assert!(all.iter().any(|t| t.contains("Doble carta")));
    // El SVG mide lo que la hoja.
    assert!(diagram.to_svg().contains(r#"width="431.8mm""#));
    // El DXF queda en milímetros de la hoja.
    let p = pairs(&diagram.to_dxf());
    let i = p.iter().position(|(_, v)| v == "$LIMMAX").unwrap();
    assert_eq!(p[i + 1].1.parse::<f64>().unwrap(), w);
}

#[test]
fn una_hoja_chica_avisa_del_texto() {
    let mut house = example::house();
    // Muchos circuitos: el dibujo crece y en carta el texto no se lee.
    let extra: Vec<_> = (0..30)
        .map(|k| {
            let mut c = house.panels[0].circuits[0].clone();
            c.id = format!("X-{k}");
            c
        })
        .collect();
    house.panels[0].circuits.extend(extra);
    house.info.plan_sheet = Some(SheetSize::Letter);
    let result = calculate(&house).unwrap();
    let diagram = plan(&house, &result);
    assert!(
        diagram
            .warnings
            .iter()
            .any(|w| w.contains("usa una hoja mayor")),
        "{:?}",
        diagram.warnings
    );
    house.info.plan_sheet = Some(SheetSize::A0);
    let diagram = plan(&house, &calculate(&house).unwrap());
    assert!(diagram.warnings.is_empty(), "{:?}", diagram.warnings);
}

/// El cajetín y los nombres de los circuitos van en varios renglones en vez
/// de cortarse.
#[test]
fn los_textos_largos_no_se_cortan() {
    let mut house = example::house();
    house.name = "Construcción de la Casa del Jubilado en Silao de la Victoria, Guanajuato".into();
    house.panels[0].circuits[0].name = "Alumbrado de pasillo y escaleras norte".into();
    let result = calculate(&house).unwrap();
    let diagram = plan(&house, &result);
    let all = texts(&diagram);
    let joined = all.join(" ");
    assert!(joined.contains("Construcción de la Casa del Jubilado en"));
    assert!(joined.contains("Guanajuato"));
    assert!(!all
        .iter()
        .any(|t| t.contains("Construcción") && t.ends_with('…')));
    assert!(all.iter().any(|t| t == "ALUMBRADO DE PASILLO Y"));
    assert!(all.iter().any(|t| t == "ESCALERAS NORTE"));
}

#[test]
fn sin_hoja_el_archivo_no_cambia() {
    let house = example::house();
    assert!(!house.to_json().contains("plan_sheet"));
    let mut with = house.clone();
    with.info.plan_sheet = Some(SheetSize::A1);
    let back = ieestudio_project::Project::from_json(&with.to_json()).unwrap();
    assert_eq!(back.info.plan_sheet, Some(SheetSize::A1));
    // Cuenta de bloques por nombre: el unifilar de la casa tiene interruptores
    // y cargas.
    let result = calculate(&house).unwrap();
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for b in plan(&house, &result).blocks {
        *count.entry(b.name).or_default() += 1;
    }
    assert!(count["IEE-ITM"] > house.panels[0].circuits.len());
}
