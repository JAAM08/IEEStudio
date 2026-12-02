//! Reparto del área de un tablero entre él y sus subtableros (decisión 0037).
//!
//! Cuando solo se conoce el área total del inmueble, el usuario puede pedir
//! que se reparta en proporción al alumbrado general capturado de cada rama.
//! No es un cálculo de la norma sino una propuesta: escribe las áreas en el
//! modelo, a la vista y editables, y su descripción dice de dónde salieron.
//! El cálculo nunca reparte por su cuenta.

use crate::model::{Area, LoadKind, Panel, Project};

/// Áreas nuevas de cada tablero, por índice en `project.panels`.
#[derive(Debug, Clone, PartialEq)]
pub struct Distribution {
    pub areas: Vec<(usize, Vec<Area>)>,
    /// Alumbrado general de cada tablero que recibió área, en VA, en el
    /// mismo orden que `areas`: para decir cómo se repartió.
    pub lighting_va: Vec<f64>,
}

/// Alumbrado general capturado en los circuitos propios de un tablero, en
/// VA. Un circuito de alumbrado sin potencia o sin factor de potencia es un
/// error: repartir sin él daría un área equivocada.
fn own_lighting_va(panel: &Panel) -> Result<f64, String> {
    let mut total = 0.0;
    for c in &panel.circuits {
        if c.load.kind != LoadKind::Lighting {
            continue;
        }
        let Some(w) = c.load.power_w else {
            return Err(format!(
                "falta la potencia del circuito de alumbrado {} del {}",
                c.id, panel.name
            ));
        };
        if c.load.power_factor <= 0.0 {
            return Err(format!(
                "el circuito de alumbrado {} del {} no tiene factor de potencia",
                c.id, panel.name
            ));
        }
        total += w / c.load.power_factor;
    }
    Ok(total)
}

/// Índices de un tablero y todos los que cuelgan de él.
fn subtree(project: &Project, root: usize) -> Vec<usize> {
    let mut out = vec![root];
    let mut k = 0;
    while k < out.len() {
        let id = project.panels[out[k]].id.clone();
        for (i, p) in project.panels.iter().enumerate() {
            if p.parent.as_deref() == Some(id.as_str()) && !out.contains(&i) {
                out.push(i);
            }
        }
        k += 1;
    }
    out
}

/// Reparte las áreas de un tablero entre él (por sus circuitos propios) y
/// sus subtableros directos, en proporción al alumbrado general de cada rama.
/// Cada área conserva su tipo; un subtablero sin alumbrado no recibe área.
pub fn distribute(project: &Project, panel: usize) -> Result<Distribution, String> {
    let parent = project
        .panels
        .get(panel)
        .ok_or_else(|| "el tablero no existe".to_string())?;
    if parent.areas.is_empty() {
        return Err(format!("el {} no tiene área que repartir", parent.name));
    }
    if let Some(a) = parent
        .areas
        .iter()
        .find(|a| !(a.m2.is_finite() && a.m2 > 0.0))
    {
        return Err(format!(
            "la superficie «{}» no es válida: debe ser mayor que 0 m²",
            a.description.trim()
        ));
    }
    let children: Vec<usize> = project
        .panels
        .iter()
        .enumerate()
        .filter(|(_, p)| p.parent.as_deref() == Some(parent.id.as_str()))
        .map(|(i, _)| i)
        .collect();
    if children.is_empty() {
        return Err(format!("el {} no tiene subtableros", parent.name));
    }
    let mut shares = vec![(panel, own_lighting_va(parent)?)];
    for &child in &children {
        // Un subtablero que no atiende superficie de piso no recibe área.
        if project.panels[child].no_floor_area {
            continue;
        }
        let branch = subtree(project, child);
        if let Some(&with_area) = branch
            .iter()
            .find(|&&i| !project.panels[i].areas.is_empty())
        {
            return Err(format!(
                "el {} ya tiene área; quítala o reparte a mano",
                project.panels[with_area].name
            ));
        }
        let mut va = 0.0;
        for i in branch {
            va += own_lighting_va(&project.panels[i])?;
        }
        shares.push((child, va));
    }
    let total: f64 = shares.iter().map(|(_, va)| va).sum();
    if total <= 0.0 {
        return Err(format!(
            "no hay alumbrado general capturado bajo el {} para repartir el área",
            parent.name
        ));
    }
    let mut areas = Vec::new();
    let mut lighting_va = Vec::new();
    for (index, va) in shares {
        if va <= 0.0 {
            continue;
        }
        let fraction = va / total;
        let own = index == panel;
        let list = parent
            .areas
            .iter()
            .map(|a| Area {
                description: if own {
                    a.description.clone()
                } else {
                    let base = if a.description.trim().is_empty() {
                        "Área".to_string()
                    } else {
                        a.description.clone()
                    };
                    format!("{base} (parte del {}, por alumbrado)", parent.name)
                },
                occupancy: a.occupancy.clone(),
                m2: a.m2 * fraction,
            })
            .collect();
        areas.push((index, list));
        lighting_va.push(va);
    }
    // El tablero de origen pierde su área si sus circuitos propios no
    // tienen alumbrado.
    if !areas.iter().any(|(i, _)| *i == panel) {
        areas.insert(0, (panel, Vec::new()));
        lighting_va.insert(0, 0.0);
    }
    Ok(Distribution { areas, lighting_va })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Circuit, Load};

    fn lighting(id: &str, w: f64) -> Circuit {
        let mut c = crate::example::house().panels[0].circuits[0].clone();
        c.id = id.into();
        c.load = Load {
            power_w: Some(w),
            power_factor: 0.9,
            continuous: true,
            kind: LoadKind::Lighting,
            ..c.load
        };
        c
    }

    fn project() -> Project {
        let mut p = crate::example::house();
        let mut root = p.panels[0].clone();
        root.id = "G".into();
        root.name = "Tablero G".into();
        root.circuits.clear();
        root.areas = vec![Area {
            description: "Planta".into(),
            occupancy: None,
            m2: 330.0,
        }];
        let mut a = root.clone();
        a.id = "A".into();
        a.name = "Tablero A".into();
        a.parent = Some("G".into());
        a.areas.clear();
        a.circuits = vec![lighting("A-1", 900.0)];
        let mut b = a.clone();
        b.id = "B".into();
        b.name = "Tablero B".into();
        b.circuits = vec![lighting("B-1", 1800.0)];
        p.panels = vec![root, a, b];
        p
    }

    #[test]
    fn splits_in_proportion_to_lighting() {
        let d = distribute(&project(), 0).unwrap();
        // G no tiene alumbrado propio: se queda sin área.
        assert_eq!(d.areas[0], (0, vec![]));
        let a = &d.areas[1].1[0];
        let b = &d.areas[2].1[0];
        assert!((a.m2 - 110.0).abs() < 1e-9);
        assert!((b.m2 - 220.0).abs() < 1e-9);
        assert!((a.m2 + b.m2 - 330.0).abs() < 1e-9);
        assert!(a.description.contains("por alumbrado"));
    }

    #[test]
    fn refuses_when_a_child_already_has_area() {
        let mut p = project();
        p.panels[2].areas.push(Area {
            description: String::new(),
            occupancy: None,
            m2: 10.0,
        });
        let e = distribute(&p, 0).unwrap_err();
        assert!(e.contains("ya tiene área"), "{e}");
    }

    #[test]
    fn refuses_a_lighting_circuit_without_power() {
        let mut p = project();
        p.panels[1].circuits[0].load.power_w = None;
        let e = distribute(&p, 0).unwrap_err();
        assert!(e.contains("falta la potencia"), "{e}");
    }

    #[test]
    fn skips_a_subpanel_without_floor_area() {
        let mut p = project();
        p.panels[2].no_floor_area = true;
        let d = distribute(&p, 0).unwrap();
        // Todo el alumbrado que cuenta es el de A: se lleva los 330 m².
        assert_eq!(d.areas.len(), 2);
        assert!((d.areas[1].1[0].m2 - 330.0).abs() < 1e-9);
    }

    #[test]
    fn refuses_an_invalid_area() {
        let mut p = project();
        p.panels[0].areas[0].m2 = 0.0;
        let e = distribute(&p, 0).unwrap_err();
        assert!(e.contains("no es válida"), "{e}");
    }

    #[test]
    fn keeps_the_share_of_the_panel_own_lighting() {
        let mut p = project();
        p.panels[0].circuits = vec![lighting("G-1", 900.0)];
        let d = distribute(&p, 0).unwrap();
        let own = &d.areas[0];
        assert_eq!(own.0, 0);
        assert!((own.1[0].m2 - 82.5).abs() < 1e-9);
        assert_eq!(own.1[0].description, "Planta");
    }
}
