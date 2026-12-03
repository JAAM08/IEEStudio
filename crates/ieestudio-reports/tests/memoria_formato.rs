//! Formato de la memoria (decisión 0041): portada, índice, membrete, colores
//! de las referencias, extensión y anexos.

use ieestudio_project::{calculate, example, EmbeddedImage, ReportImage};
use ieestudio_reports::{compose_project, project_source};

const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x90, 0xF7, 0xAC, 0xFD,
    0x0F, 0x00, 0x03, 0x55, 0x01, 0xE5, 0x89, 0x7B, 0x87, 0x01, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

#[test]
fn la_memoria_tiene_portada_indice_y_capitulos() {
    let project = example::house();
    let result = calculate(&project).unwrap();
    let source = project_source(&project, &result);
    for part in [
        "#portada(",
        "#indice\n",
        "= Introducción",
        "== Normatividad aplicable",
        "= Cálculo de la carga",
        "= Conductores, protecciones y canalizaciones",
        "= Caída de tensión",
        "= Puesta a tierra",
        "= Conclusiones",
        "[Diagrama unifilar]",
    ] {
        assert!(source.contains(part), "falta {part}");
    }
    // Sin empresa no hay hoja de membrete ni logo.
    assert!(!source.contains("#hoja-empresa("));
    assert!(source.contains("#let logo = none"));
    // Sin el procedimiento completo no hay anexo por tramo.
    assert!(!source.contains("Procedimiento de cálculo por tramo"));
}

/// Las referencias a la norma van en gris, no en amarillo: el amarillo se
/// confundía con una advertencia.
#[test]
fn las_referencias_no_parecen_advertencias() {
    let project = example::house();
    let result = calculate(&project).unwrap();
    let source = project_source(&project, &result);
    let def = source
        .lines()
        .find(|l| l.starts_with("#let referencia"))
        .expect("sin referencia()");
    assert!(def.contains("gris"), "{def}");
    assert!(!source.to_lowercase().contains("yellow"));
}

/// La memoria trata del proyecto: sin notas de alcance del programa.
#[test]
fn la_memoria_no_explica_decisiones_del_programa() {
    let project = example::house();
    let result = calculate(&project).unwrap();
    let source = project_source(&project, &result);
    for text in [
        "IEEStudio no",
        "fuera del alcance del programa",
        "Alcance del cálculo",
    ] {
        assert!(!source.contains(text), "dice «{text}»");
    }
}

#[test]
fn el_membrete_el_logo_y_las_imagenes_llegan_a_la_memoria() {
    let mut project = example::house();
    project.info.company = "Ingeniería de prueba".into();
    project.info.company_contact = "contacto@ejemplo.mx".into();
    project.info.logo = Some(EmbeddedImage::new(PNG.to_vec()).unwrap());
    project.info.images.push(ReportImage {
        title: "Croquis de localización".into(),
        image: EmbeddedImage::new(PNG.to_vec()).unwrap(),
    });
    let result = calculate(&project).unwrap();
    let source = project_source(&project, &result);
    assert!(source.contains("#hoja-empresa("));
    assert!(source.contains("#let logo = \"logo.png\""));
    assert!(source.contains("Croquis de localización"));
    assert!(source.contains("image(\"imagen-1.png\""));
    // Typst encuentra los archivos: la memoria se compone.
    let composed = compose_project(&project, &result).unwrap();
    assert!(composed.page_count() >= 5);
}

/// La memoria resume y desarrolla un tramo de cada tipo; el procedimiento
/// completo, como anexo, la alarga.
#[test]
fn el_procedimiento_completo_es_un_anexo_opcional() {
    let project = example::house();
    let result = calculate(&project).unwrap();
    let short = compose_project(&project, &result).unwrap().page_count();
    let mut full = project.clone();
    full.info.full_procedure = true;
    let long = compose_project(&full, &result).unwrap().page_count();
    assert!(long > short, "{long} ≤ {short}");
}

/// El relevador de un motor sin placa va como ajuste en obra, no como un
/// dato que falta (decisión 0044).
#[test]
fn el_relevador_sin_placa_es_un_ajuste_en_obra() {
    let project = example::house();
    let result = calculate(&project).unwrap();
    let source = project_source(&project, &result);
    assert!(source.contains("Ajuste en obra"));
    assert!(source.contains("se hace en obra"));
    assert!(!source.contains("falta la corriente de placa"));
}
