//! Datos de la memoria guardados en el proyecto (decisión 0041): membrete,
//! logo e imágenes dentro del `.iees`.

use ieestudio_project::{
    example, EmbeddedImage, ImageFormat, Project, ReportImage, MAX_IMAGE_BYTES,
};

/// Un PNG de 1 × 1 px.
const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x90, 0xF7, 0xAC, 0xFD,
    0x0F, 0x00, 0x03, 0x55, 0x01, 0xE5, 0x89, 0x7B, 0x87, 0x01, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

#[test]
fn el_logo_y_las_imagenes_viajan_en_el_archivo() {
    let mut project = example::house();
    project.info.company = "Ingeniería de prueba".into();
    project.info.company_address = "Irapuato, Gto.".into();
    project.info.description = "Casa habitación de dos niveles.".into();
    project.info.full_procedure = true;
    project.info.logo = Some(EmbeddedImage::new(PNG.to_vec()).unwrap());
    project.info.images.push(ReportImage {
        title: "Croquis de localización".into(),
        image: EmbeddedImage::new(PNG.to_vec()).unwrap(),
    });
    let text = project.to_json();
    let back = Project::from_json(&text).unwrap();
    assert_eq!(back.info, project.info);
    assert_eq!(back.info.logo.as_ref().unwrap().format, ImageFormat::Png);
    assert_eq!(back.info.images[0].image.data, PNG);
}

#[test]
fn un_proyecto_sin_membrete_no_cambia_su_archivo() {
    let project = example::house();
    let text = project.to_json();
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    let info = value["info"].as_object().unwrap();
    for key in ["company", "logo", "images", "full_procedure", "description"] {
        assert!(!info.contains_key(key), "{key} en {info:?}");
    }
    // Y un archivo anterior a la 0041 abre igual.
    assert_eq!(Project::from_json(&text).unwrap().info, project.info);
}

#[test]
fn solo_se_aceptan_png_y_jpeg_de_tamano_razonable() {
    assert!(EmbeddedImage::new(b"GIF89a....".to_vec()).is_err());
    let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 0, 0x10];
    assert_eq!(
        EmbeddedImage::new(jpeg.to_vec()).unwrap().format,
        ImageFormat::Jpg
    );
    let mut big = PNG.to_vec();
    big.resize(MAX_IMAGE_BYTES + 1, 0);
    let err = EmbeddedImage::new(big).unwrap_err();
    assert!(err.contains("máximo"), "{err}");
}
