//! Memoria técnico-descriptiva de un proyecto (decisión 0041).
//!
//! Estructura de una memoria de entrega: portada, datos de la empresa,
//! índice, capítulos numerados, un cálculo desarrollado por tipo de tramo,
//! tablas resumen de todos, conclusiones, firmas y anexos (unifilar,
//! imágenes y, si se pide, el procedimiento de cada tramo). Todo sale del
//! resultado ya calculado: aquí no se calcula nada.

use std::fmt::Write as _;

use ieestudio_diagrams::plan;
use ieestudio_project::{
    insulation_name, material_name, size_label, MinimumLighting, PanelResult, Project,
    ProjectResult, RunResult, Status,
};
use ieestudio_rules::{cite_all, Profile, Rule};

use crate::{
    capitalize, demand_table, interrupting_detail, interrupting_label, issue_heading, motor_table,
    panel_runs, q, schedule_row, signatures, steps, system_label, today,
};

/// Archivo binario que Typst lee por su nombre: el logo y las imágenes.
pub(crate) type Files = Vec<(String, Vec<u8>)>;

/// Un tramo con su lugar en el proyecto.
struct Item<'a> {
    panel: &'a PanelResult,
    id: String,
    run: &'a RunResult,
}

impl Item<'_> {
    fn title(&self) -> String {
        match self.id.as_str() {
            "ALIM" => format!("Alimentador de {}", self.panel.name),
            "SEC" => format!("Secundario del transformador de {}", self.panel.name),
            id => format!("Circuito {id} · {} ({})", self.run.name, self.panel.name),
        }
    }

    fn is_motor(&self) -> bool {
        self.run.run.as_ref().is_some_and(|r| {
            r.steps
                .first()
                .is_some_and(|s| s.title.starts_with("Corriente del motor"))
        })
    }
}

fn items(result: &ProjectResult) -> Vec<Item<'_>> {
    result
        .panels
        .iter()
        .flat_map(|panel| panel_runs(panel).map(move |(id, run)| Item { panel, id, run }))
        .collect()
}

/// Escribe una sección con un párrafo de texto simple.
fn para(out: &mut String, text: &str) {
    let _ = writeln!(out, "#par({})\n", q(text));
}

/// Texto Typst de la memoria y los archivos que usa.
pub(crate) fn project_source(project: &Project, result: &ProjectResult) -> (String, Files) {
    let s = &project.settings;
    let profile = Profile::by_id(&project.profile).unwrap_or(Profile::nom_001_sede_2012());
    let info = &project.info;
    let mut files: Files = Vec::new();
    let mut out = String::new();

    let logo = info.logo.as_ref().map(|l| {
        let name = format!("logo.{}", l.format.typst());
        files.push((name.clone(), l.data.clone()));
        name
    });
    let company = info.company.trim();
    let revision = info.revision.trim();
    let date = if info.date.trim().is_empty() {
        today()
    } else {
        info.date.trim().to_string()
    };
    let title = format!("Memoria de cálculo · {}", project.name);
    let footer = {
        let mut parts = Vec::new();
        if !company.is_empty() {
            parts.push(company.to_string());
        }
        parts.push("Memoria técnico-descriptiva".to_string());
        if !revision.is_empty() {
            parts.push(format!("Rev. {revision}"));
        }
        parts.join(" · ")
    };
    let _ = writeln!(out, "#let titulo = {}", q(&title));
    let _ = writeln!(out, "#let perfil = {}", q(&project.profile.to_uppercase()));
    let _ = writeln!(out, "#let version = {}", q(env!("CARGO_PKG_VERSION")));
    let _ = writeln!(out, "#let empresa = {}", q(company));
    let _ = writeln!(out, "#let pie = {}", q(&footer));
    let _ = writeln!(
        out,
        "#let logo = {}",
        logo.as_deref().map_or("none".to_string(), q)
    );
    out.push_str(crate::PREAMBLE);
    out.push_str(MEMORIA);

    // ------------------------------------------------------------ portada
    let mut cover: Vec<(&str, String)> = vec![("Proyecto:", project.name.clone())];
    for (label, value) in [
        ("Ubicación:", &info.location),
        ("Propietario:", &info.client),
    ] {
        if !value.trim().is_empty() {
            cover.push((label, value.trim().to_string()));
        }
    }
    let by = if company.is_empty() {
        info.prepared_by.trim()
    } else {
        company
    };
    if !by.is_empty() {
        cover.push(("Proyecto a cargo de:", by.to_string()));
    }
    if !info.responsible.trim().is_empty() {
        let license = if info.license.trim().is_empty() {
            String::new()
        } else {
            format!(" · Cédula profesional {}", info.license.trim())
        };
        cover.push((
            "Responsable:",
            format!("{}{license}", info.responsible.trim()),
        ));
    }
    let place = info
        .location
        .split(',')
        .rev()
        .nth(1)
        .or_else(|| info.location.split(',').next())
        .map(str::trim)
        .filter(|p| !p.is_empty());
    let place_date = match place {
        Some(p) => format!("{p}, {date}"),
        None => date.clone(),
    };
    out.push_str("#portada(\n");
    let _ = writeln!(out, "  {},", q("Instalación eléctrica en baja tensión"));
    let _ = writeln!(out, "  {},", q(&place_date));
    out.push_str("  (");
    for (k, v) in &cover {
        let _ = write!(out, "({}, {}), ", q(k), q(v));
    }
    out.push_str("),\n)\n");

    // --------------------------------------------- datos de la empresa
    if !company.is_empty() {
        out.push_str("#hoja-empresa(\n");
        for value in [
            company,
            info.company_address.trim(),
            info.company_contact.trim(),
            info.responsible.trim(),
            info.license.trim(),
        ] {
            let _ = writeln!(out, "  {},", q(value));
        }
        out.push_str(")\n");
    }

    out.push_str("#indice\n");

    // ------------------------------------------------------ 1. Introducción
    out.push_str("\n= Introducción\n");
    out.push_str("== Descripción del proyecto\n");
    para(&mut out, &description(project, result));
    out.push_str("== Objetivo\n");
    para(
        &mut out,
        &format!(
            "Determinar la carga de la instalación y seleccionar y justificar los conductores, las protecciones contra sobrecorriente, las canalizaciones y la puesta a tierra de equipos de cada alimentador y circuito derivado conforme a la {}, verificando la caída de tensión{}.",
            profile.document.code,
            if result.fault.is_some() {
                " y la capacidad interruptiva de los interruptores"
            } else {
                ""
            }
        ),
    );
    out.push_str("== Normatividad aplicable\n");
    let mut articles = vec!["110", "210", "215", "220", "240", "250", "310"];
    if result.panels.iter().any(|p| {
        p.feeder
            .checks
            .iter()
            .any(|c| c.name == "Capacidad de barras")
    }) {
        articles.push("408");
    }
    if items(result).iter().any(Item::is_motor) {
        articles.push("430");
    }
    if result.panels.iter().any(|p| p.transformer.is_some()) {
        articles.push("450");
    }
    let _ = writeln!(
        out,
        "- *{} — {}* (edición {}). Artículos {} y Capítulo 10, Tablas 8 y 9.\n- *NMX-J-136-ANCE* — Abreviaturas, números y símbolos usados en planos y diagramas eléctricos: simbología del diagrama unifilar.\n",
        q(&profile.document.code).trim_matches('"'),
        q(&profile.document.title).trim_matches('"'),
        profile.document.edition,
        list(&articles)
    );
    out.push_str("== Datos del suministro y criterios de diseño\n");
    crate::data_table(&mut out, &criteria(project, profile));

    // ----------------------------------------------- 2. Cálculo de la carga
    out.push_str("\n= Cálculo de la carga\n");
    para(
        &mut out,
        &format!(
            "La carga de cada tablero es la suma de sus circuitos y de los tableros que alimenta. La carga de cada alimentador se calcula con el artículo 220 ({}): la carga mínima de alumbrado por área cuando aplica y los factores de demanda de cada grupo. Las cargas continuas se consideran al {} % para dimensionar conductores y protecciones ({}).",
            profile.clause(Rule::FeederLoad),
            crate::plain(profile.parameters.continuous_load_factor * 100.0),
            profile.clause(Rule::DesignCurrent)
        ),
    );
    for panel in &result.panels {
        let _ = writeln!(out, "\n== #{};", q(&panel.name));
        let load = match &panel.load_unknown {
            None => {
                let [a, b, c] = panel.phase_va;
                let phases = match panel.imbalance_percent {
                    Some(i) => format!(
                        " Carga por fase: A {}, B {}{}; desbalance de {i:.1} %.",
                        va(a),
                        va(b),
                        if c > 0.0 {
                            format!(", C {}", va(c))
                        } else {
                            String::new()
                        }
                    ),
                    None => String::new(),
                };
                format!(
                    "Carga instalada de {} y carga calculada del alimentador de {} ({}, factor de potencia {:.2}).{phases}",
                    w(panel.connected_w),
                    va(panel.demanded_va),
                    w(panel.demanded_w),
                    panel.power_factor
                )
            }
            Some(why) => format!("La carga del tablero no se conoce: {why}."),
        };
        para(&mut out, &load);
        demand_table(&mut out, panel);
    }

    // --------------------------- 3. Conductores, protecciones, canalizaciones
    out.push_str("\n= Conductores, protecciones y canalizaciones\n");
    out.push_str("== Criterios de selección\n");
    out.push_str(CRITERIA);
    let all = items(result);
    let picks = representative(&all, project);
    if !picks.is_empty() {
        out.push_str("== Cálculo desarrollado por tipo de tramo\n");
        para(
            &mut out,
            "Se desarrolla completo un tramo de cada tipo; el resto se calcula con el mismo procedimiento y se resume en las tablas siguientes. Los valores se presentan redondeados; el cálculo se hace sin redondear pasos intermedios.",
        );
        for (why, item) in picks {
            let _ = writeln!(
                out,
                "\n=== #{};\n#text(fill: gris, size: 8.5pt, {})\n",
                q(&item.title()),
                q(why)
            );
            if let Some(run) = &item.run.run {
                steps(&mut out, &run.steps);
            }
        }
    }
    out.push_str("== Resumen de alimentadores y circuitos\n");
    for panel in &result.panels {
        let _ = writeln!(out, "\n#tabla-titulo({})", q(&panel.name));
        out.push_str("#cuadro(\n");
        for (id, item) in panel_runs(panel) {
            schedule_row(&mut out, &id, item);
        }
        out.push_str(")\n");
    }

    // ------------------------------------------------- 4. Caída de tensión
    out.push_str("\n= Caída de tensión\n");
    out.push_str(DROP);
    let _ = writeln!(
        out,
        "#datos({}, {}, {}, {}, {}, {})",
        q("Circuitos derivados"),
        q(&format!("{} % máximo", s.branch_drop_limit_percent)),
        q("Alimentadores"),
        q(&format!("{} % máximo", s.feeder_drop_limit_percent)),
        q("Acumulada desde la fuente"),
        q(&format!("{} % máximo", s.total_drop_limit_percent)),
    );
    if let Some(critical) = all
        .iter()
        .filter(|i| i.id != "ALIM" && i.id != "SEC")
        .filter_map(|i| i.run.run.as_ref().map(|r| (i, r)))
        .max_by(|a, b| {
            a.1.cumulative_drop_percent
                .total_cmp(&b.1.cumulative_drop_percent)
        })
    {
        out.push_str("== Ruta crítica\n");
        let path = route(project, result, critical.0.panel);
        let mut rows = String::new();
        for (name, run) in &path {
            let _ = write!(
                rows,
                "{}, mono({}), mono({}), ",
                q(name),
                q(&format!("{:.2}", run.drop_percent)),
                q(&format!("{:.2}", run.cumulative_drop_percent))
            );
        }
        let _ = write!(
            rows,
            "{}, mono({}), mono({}), ",
            q(&critical.0.title()),
            q(&format!("{:.2}", critical.1.drop_percent)),
            q(&format!("{:.2}", critical.1.cumulative_drop_percent))
        );
        let ok = critical.1.cumulative_drop_percent <= s.total_drop_limit_percent + 1e-9;
        para(
            &mut out,
            &format!(
                "La mayor caída acumulada desde la fuente es de {:.2} % en el {}, {} el límite de {} %.",
                critical.1.cumulative_drop_percent,
                lower_first(&critical.0.title()),
                if ok { "dentro de" } else { "por encima de" },
                s.total_drop_limit_percent
            ),
        );
        let _ = writeln!(
            out,
            "#tabla((1fr, 2.2cm, 2.6cm), (\"Tramo\", \"e %\", \"Σe %\"), {rows})"
        );
    }

    // -------------------------------------------------- 5. Puesta a tierra
    out.push_str("\n= Puesta a tierra\n");
    let electrode = result.grounding_electrode.as_ref().map_or(
        "El conductor del electrodo de puesta a tierra se define con el alimentador que sale de la fuente.".to_string(),
        |g| {
            format!(
                "El conductor del electrodo de puesta a tierra es de {} de cobre, para una acometida de {} ({}).",
                size_label(&g.size),
                g.service,
                profile.clause(Rule::GroundingElectrode)
            )
        },
    );
    para(&mut out, &electrode);
    para(
        &mut out,
        &format!(
            "Cada alimentador y circuito derivado lleva su conductor de puesta a tierra de equipos{}, seleccionado por la capacidad de su interruptor ({}). Cuando el conductor de fase se aumenta, el de puesta a tierra aumenta en la misma proporción de áreas ({}). Su calibre aparece en las tablas del capítulo anterior.",
            if s.bare_grounding { ", desnudo" } else { ", aislado" },
            profile.clause(Rule::EquipmentGrounding),
            profile.clause(Rule::GroundingIncrease)
        ),
    );

    // ------------------------------------------- 6. Capacidad interruptiva
    if let Some(study) = &result.fault {
        out.push_str("\n= Corriente de falla y capacidad interruptiva\n");
        para(
            &mut out,
            "La corriente de falla se estima con un método conservador: la red aguas arriba del transformador sin impedancia, o con la que da el dato de la suministradora. En cada tablero se descuentan sus alimentadores por el método punto a punto, y los motores aportan completos. En sistemas 1F-3H se toma la falla de fase a neutro. Cada valor es una cota superior: un interruptor que la alcanza cumple. El cálculo completo está en los anexos.",
        );
        let mut rows = String::new();
        for p in &result.panels {
            if let Some(f) = &p.fault {
                let _ = write!(
                    rows,
                    "{}, mono({}), ",
                    q(&p.name),
                    q(&format!("{:.2}", f.total_ka))
                );
            }
        }
        if !rows.is_empty() {
            let _ = writeln!(
                out,
                "#tabla((1fr, 3cm), (\"Barras\", \"Falla kA\"), {rows})"
            );
        }
        let mut rows = String::new();
        for g in &study.groups {
            let _ = write!(
                rows,
                "{}, estado({}), {}, ",
                q(&capitalize(&g.place)),
                q(interrupting_label(g)),
                q(&capitalize(interrupting_detail(&g.summary())))
            );
        }
        if !rows.is_empty() {
            let _ = writeln!(
                out,
                "#tabla((4cm, 2.6cm, 1fr), (\"Lugar\", \"Resultado\", \"Detalle\"), {rows})"
            );
        }
    }

    // ------------------------------------------------------ 7. Conclusiones
    out.push_str("\n= Conclusiones\n");
    let calculated = result.complies + result.fails + result.not_evaluated;
    let conclusion = if result.fails == 0 && result.not_evaluated == 0 {
        format!(
            "Los {calculated} tramos calculados cumplen con la {} en conductores, protecciones, canalizaciones, puesta a tierra y caída de tensión{}.",
            profile.document.code,
            if result.fault.is_some() {
                ", y los interruptores con la capacidad interruptiva requerida"
            } else {
                ""
            }
        )
    } else {
        // Un tramo que no cumple puede tener además verificaciones sin
        // evaluar: el dictamen las cuenta y aquí se dice que existen.
        let pending_checks = result.verdict.pending_checks;
        let on_site = result.verdict.on_site_checks;
        // Tramos que solo esperan un ajuste en obra: no les falta un dato.
        let on_site_runs = result
            .panels
            .iter()
            .flat_map(panel_runs)
            .filter(|(_, item)| {
                item.status == Status::NotEvaluated
                    && item.run.is_some()
                    && item
                        .checks
                        .iter()
                        .filter(|c| c.status != Status::Complies)
                        .all(|c| c.is_on_site())
            })
            .count();
        let mut pending = match (result.not_evaluated - on_site_runs, pending_checks) {
            (0, 0) => "ninguno queda pendiente de un dato".to_string(),
            (0, n) => format!(
                "ninguno queda pendiente por completo, pero {n} {} sin evaluar por falta de un dato",
                if n == 1 { "verificación queda" } else { "verificaciones quedan" }
            ),
            (t, _) => format!("{t} quedan pendientes de un dato"),
        };
        if on_site > 0 {
            pending.push_str(&format!(
                "; {} con la placa del equipo instalado",
                if on_site == 1 {
                    "1 ajuste se hace en obra".to_string()
                } else {
                    format!("{on_site} ajustes se hacen en obra")
                }
            ));
        }
        let fails = match result.fails {
            0 => "ninguno incumple".to_string(),
            1 => "1 no cumple".to_string(),
            n => format!("{n} no cumplen"),
        };
        format!(
            "De los {calculated} tramos calculados, {} cumplen con la {}; {fails} y {pending}. Las observaciones siguientes dicen qué hay que corregir o completar.",
            result.complies, profile.document.code
        )
    };
    para(&mut out, &conclusion);
    out.push_str("== Dictamen\n");
    crate::verdict_table(&mut out, &result.verdict, &profile.document.code);
    let notes = observations(result);
    if !notes.is_empty() {
        out.push_str("== Observaciones\n");
        out.push_str(&notes.join("\n"));
        out.push('\n');
    }
    signatures(&mut out, Some(info));

    // ------------------------------------------------------------ anexos
    // Los anexos llevan letra; sus subtítulos no se numeran ni van al índice.
    out.push_str("#set heading(numbering: none, outlined: false)\n");
    let mut letters = "ABCDEFGHIJKLMNOPQRSTUVWXYZ".chars();
    let mut next = || letters.next().map_or("Z".to_string(), String::from);
    let diagram = plan(project, result);
    let svg = diagram.to_svg();
    let _ = writeln!(
        out,
        "#page(flipped: {})[\n#anexo({}, [Diagrama unifilar])\n#block(height: 1fr, width: 100%, image(bytes({}), format: \"svg\", width: 100%, height: 100%, fit: \"contain\"))\n]",
        diagram.width > diagram.height,
        q(&next()),
        q(&svg)
    );
    for (k, image) in info.images.iter().enumerate() {
        let name = format!("imagen-{}.{}", k + 1, image.image.format.typst());
        files.push((name.clone(), image.image.data.clone()));
        let title = if image.title.trim().is_empty() {
            format!("Imagen {}", k + 1)
        } else {
            image.title.trim().to_string()
        };
        let _ = writeln!(
            out,
            "#pagebreak(weak: true)\n#anexo({}, {})\n#block(height: 1fr, width: 100%, align(center + horizon, image({}, width: 100%, height: 100%, fit: \"contain\")))",
            q(&next()),
            q(&title),
            q(&name)
        );
    }
    if let Some(study) = &result.fault {
        let _ = writeln!(
            out,
            "#pagebreak(weak: true)\n#anexo({}, [Cálculo de la corriente de falla])",
            q(&next())
        );
        let _ = writeln!(
            out,
            "#par({})\n",
            q(&format!("Método conservador. El dato de la suministradora en baja tensión se usa tal cual; en media tensión, la red se representa con la impedancia que da esa corriente y se combina en cuadratura con la del transformador de la acometida. Sin dato, por bus infinito: la red aguas arriba se toma sin impedancia. En cada tablero se descuentan sus alimentadores (método punto a punto): resistencia y reactancia de la Tabla 9, con la resistencia corregida a {} °C con la Tabla 8, nota 2, combinadas en cuadratura con la impedancia de la fuente; un tramo sin longitud no se descuenta. Así cada valor sigue siendo una cota superior. Los motores de cada tensión aportan completos y los de otra tensión llegan a través de la impedancia de su transformador. En el secundario de un transformador monofásico con derivación central (1F-3H) manda la falla de fase a neutro, estimada como {} veces la de fase a fase (máximo teórico del método punto a punto de Eaton Bussmann); el dato de la suministradora no se multiplica.", study.conductor_temperature_c, study.line_to_neutral_factor))
        );
        out.push_str("== Punto de conexión\n");
        // Los pasos que se repiten de una barra a otra (la misma fuente, el
        // mismo transformador) se escriben una sola vez.
        let mut seen = std::collections::HashSet::new();
        match (&study.source, &study.source_issue) {
            (Some(bus), _) => {
                new_steps(&mut out, &bus.steps, &mut seen);
                motor_table(&mut out, bus);
            }
            (None, Some(issue)) => {
                let _ = writeln!(
                    out,
                    "#{};",
                    q(&format!("{}: {}.", issue_heading(issue.kind), issue.reason))
                );
            }
            (None, None) => {}
        }
        for panel in &result.panels {
            match (&panel.fault, &panel.fault_issue) {
                (Some(bus), _) => {
                    if matches!(
                        bus.origin,
                        ieestudio_project::fault::FaultOrigin::Transformer { .. }
                    ) || bus.feeders.is_some()
                    {
                        let _ = writeln!(out, "\n== Barras de #{};", q(&panel.name));
                        new_steps(&mut out, &bus.steps, &mut seen);
                        motor_table(&mut out, bus);
                    }
                }
                (None, Some(issue))
                    if issue.kind != ieestudio_project::fault::IssueKind::OutOfScope =>
                {
                    let _ = writeln!(out, "\n== Barras de #{};", q(&panel.name));
                    let _ = writeln!(
                        out,
                        "#{};",
                        q(&format!("{}: {}.", issue_heading(issue.kind), issue.reason))
                    );
                }
                _ => {}
            }
        }
        if !study.incomplete_motors.is_empty() {
            out.push_str("\n== Motores sin datos\n");
            let rows: Vec<(&str, String)> = study
                .incomplete_motors
                .iter()
                .map(|m| (m.label.as_str(), capitalize(&m.missing)))
                .collect();
            crate::data_table(&mut out, &rows);
        }
        for group in &study.groups {
            let _ = writeln!(
                out,
                "\n#block(breakable: false)[\n== #{};\n#estado({}) #h(6pt) #{};\n]",
                q(&format!("Capacidad interruptiva en {}", group.place)),
                q(interrupting_label(group)),
                q(&format!(
                    "{}.",
                    capitalize(interrupting_detail(&group.summary()))
                ))
            );
            // Sin el procedimiento completo, solo lo que queda por resolver.
            for (title, entries) in group
                .trace
                .sections()
                .into_iter()
                .filter(|(t, _)| info.full_procedure || matches!(*t, "Falta" | "Problemas"))
            {
                let _ = writeln!(
                    out,
                    "#text(size: 8.5pt, fill: gris, font: \"IBM Plex Sans SmBld\")[#{};]",
                    q(title)
                );
                for entry in entries {
                    let _ = writeln!(out, "#text(size: 8.5pt)[- #{};]", q(&entry));
                }
            }
            if !info.full_procedure {
                continue;
            }
            let rows: Vec<(&str, String)> = group
                .breakers
                .iter()
                .map(|b| {
                    (
                        b.label.as_str(),
                        b.ka.map_or("Sin dato".to_string(), |ka| format!("{ka} kA")),
                    )
                })
                .collect();
            crate::data_table(&mut out, &rows);
        }
    }
    if info.full_procedure {
        let _ = writeln!(
            out,
            "#pagebreak(weak: true)\n#anexo({}, [Procedimiento de cálculo por tramo])",
            q(&next())
        );
        for item in &all {
            let _ = writeln!(
                out,
                "\n#block(breakable: false)[\n== #{};\n#estado({}) #h(6pt) #text(fill: gris, {})\n]",
                q(&item.title()),
                q(item.run.status.label()),
                q(&item
                    .run
                    .load_w
                    .map_or_else(|| "Sin potencia".to_string(), |w| format!("Carga de {w:.0} W")))
            );
            match &item.run.run {
                Some(run) => steps(&mut out, &run.steps),
                None => {
                    for check in &item.run.checks {
                        let _ = writeln!(
                            out,
                            "#{};",
                            q(&format!("{}: {}.", check.name, check.detail))
                        );
                    }
                }
            }
        }
    }
    (neutral_voice(&without_decisions(&out)), files)
}

/// Los avisos de datos pendientes se escriben para quien captura («confirma
/// que…», «quítalo…»); en la memoria se dicen como hechos del proyecto.
const NEUTRAL: [(&str, &str); 10] = [
    (
        ": si lo es, cámbialo de tipo para calcular su protección y su aportación a la falla; si no, confirma que es otra carga.",
        "; falta confirmar su tipo.",
    ),
    (
        ": si lo es, cámbialo de tipo para calcular su protección; si no, confirma que es otra carga",
        "; falta confirmar su tipo",
    ),
    (
        "; confirma que es otra carga o cámbiala de tipo",
        "; falta confirmar su tipo",
    ),
    (" se capturó como «Otra carga»", " está considerada como «Otra carga»"),
    (
        "parece el mismo equipo capturado dos veces. Si lo es, quítalo del tablero; si es un transformador de aislamiento, confirma que es otro equipo",
        "puede ser el mismo equipo considerado dos veces; falta confirmar que es un transformador de aislamiento",
    ),
    (
        "Si es un transformador de aislamiento, confirma que es otro equipo; si no, elige la tensión de su secundario",
        "Falta confirmar que es un transformador de aislamiento",
    ),
    (
        "puede ser el mismo equipo capturado dos veces. Si lo es, quítalo del tablero; si no, confirma que es otro equipo",
        "puede ser el mismo equipo considerado dos veces; falta confirmar que es otro equipo",
    ),
    ("; revisa el dato o si es de media tensión", "; el dato debe revisarse"),
    ("falta capturar los circuitos", "faltan los circuitos"),
    (": usa barras de ", ": se requieren barras de "),
];

fn neutral_voice(text: &str) -> String {
    NEUTRAL
        .iter()
        .fold(text.to_string(), |acc, (from, to)| acc.replace(from, to))
}

/// Quita las citas a las decisiones de diseño del programa, «(decisión
/// 0031)» o «, decisión 0028»: son del desarrollo de IEEStudio, no del
/// proyecto, y no van en una memoria que firma el ingeniero.
pub(crate) fn without_decisions(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("decisión ") {
        let after = &rest[i + "decisión ".len()..];
        let digits = after.chars().take_while(char::is_ascii_digit).count();
        if digits != 4 {
            out.push_str(&rest[..i + "decisión ".len()]);
            rest = after;
            continue;
        }
        let head = &rest[..i];
        let tail = &after[digits..];
        // «(decisión 0031)» entero, o el «, decisión 0028» dentro de un
        // paréntesis con más texto.
        let trimmed = head.trim_end();
        if let Some(open) = trimmed.strip_suffix('(') {
            if let Some(close) = tail.strip_prefix(')') {
                out.push_str(open.trim_end());
                rest = close;
                continue;
            }
            if let Some(more) = tail.strip_prefix(", ") {
                out.push_str(trimmed);
                rest = more;
                continue;
            }
        }
        if let Some(before) = trimmed.strip_suffix(',') {
            out.push_str(before);
            rest = tail;
            continue;
        }
        out.push_str(head);
        out.push_str("decisión ");
        rest = after;
    }
    out.push_str(rest);
    out
}

/// Descripción del proyecto: la del proyectista o una con sus datos.
fn description(project: &Project, result: &ProjectResult) -> String {
    let own = project.info.description.trim();
    if !own.is_empty() {
        return own.to_string();
    }
    let location = project.info.location.trim();
    let circuits: usize = result.panels.iter().map(|p| p.circuits.len()).sum();
    let roots: Vec<&PanelResult> = result
        .panels
        .iter()
        .filter(|p| {
            project
                .panels
                .iter()
                .any(|m| m.id == p.id && m.parent.is_none())
        })
        .collect();
    let installed: f64 = roots.iter().map(|p| p.connected_w).sum();
    let names: Vec<&str> = result.panels.iter().map(|p| p.name.as_str()).collect();
    let substation = project
        .source
        .substation
        .as_ref()
        .and_then(|s| s.kva)
        .map(|kva| format!(" mediante un transformador de {} kVA", crate::plain(kva)))
        .unwrap_or_default();
    let area: f64 = project
        .panels
        .iter()
        .flat_map(|p| &p.areas)
        .filter(|a| a.m2.is_finite() && a.m2 > 0.0)
        .map(|a| a.m2)
        .sum();
    let building = project
        .occupancy
        .as_deref()
        .and_then(|id| Profile::nom_001_sede_2012().occupancy(id))
        .map(|o| {
            if area > 0.0 {
                format!(
                    " El inmueble es de tipo «{}», con {} m² de superficie.",
                    o.label.to_lowercase(),
                    crate::plain(area)
                )
            } else {
                format!(" El inmueble es de tipo «{}».", o.label.to_lowercase())
            }
        })
        .unwrap_or_default();
    format!(
        "El proyecto comprende la instalación eléctrica en baja tensión de {}{}. Se alimenta de {} en {}{substation}. La instalación tiene {} ({}) con {circuits} circuitos derivados y una carga instalada de {}.{building}",
        project.name,
        if location.is_empty() {
            String::new()
        } else {
            format!(", ubicada en {location}")
        },
        project.source.name,
        system_label(&project.source.system),
        if names.len() == 1 {
            "un tablero".to_string()
        } else {
            format!("{} tableros", names.len())
        },
        list(&names),
        w(installed)
    )
}

/// Datos del suministro y los criterios que se usaron. Solo lo que aplica a
/// este proyecto.
fn criteria(project: &Project, profile: &Profile) -> Vec<(&'static str, String)> {
    let s = &project.settings;
    let mut rows = vec![(
        "Suministro",
        format!(
            "{}, {}",
            project.source.name,
            system_label(&project.source.system)
        ),
    )];
    if let Some(kva) = project.source.substation.as_ref().and_then(|s| s.kva) {
        rows.push((
            "Transformador de la acometida",
            format!("{} kVA", crate::plain(kva)),
        ));
    }
    if let Some(o) = project
        .occupancy
        .as_deref()
        .and_then(|id| profile.occupancy(id))
    {
        rows.push((
            "Tipo de inmueble",
            format!(
                "{} ({} VA/m², {})",
                o.label,
                o.va_per_m2,
                profile.clause(Rule::LightingLoad)
            ),
        ));
    }
    if s.minimum_lighting == MinimumLighting::TotalAtSource {
        rows.push((
            "Carga mínima de alumbrado",
            "Con el área total en el alimentador general; los subtableros sin área, con su carga instalada".to_string(),
        ));
    }
    rows.push((
        "Conductores",
        format!(
            "{} con aislamiento {}",
            capitalize(material_name(s.material)),
            insulation_name(s.insulation)
        ),
    ));
    rows.push(("Canalización", s.conduit.to_string()));
    rows.push(("Temperatura ambiente", format!("{} °C", s.ambient_c)));
    rows.push((
        "Temperatura de terminales",
        if s.terminals_75c {
            format!(
                "75 °C, equipo marcado para conductores de 75 °C ({})",
                profile.clause(Rule::Terminals)
            )
        } else {
            format!(
                "60 °C hasta 100 A y 75 °C arriba de 100 A ({})",
                profile.clause(Rule::Terminals)
            )
        },
    ));
    rows.push((
        "Puesta a tierra de equipos",
        if s.bare_grounding {
            "Conductor de cobre desnudo"
        } else {
            "Conductor de cobre aislado"
        }
        .to_string(),
    ));
    rows.push((
        "Caída de tensión",
        format!(
            "{} % en circuitos derivados, {} % en alimentadores y {} % acumulada",
            s.branch_drop_limit_percent, s.feeder_drop_limit_percent, s.total_drop_limit_percent
        ),
    ));
    if s.drop_with_installed_load {
        rows.push((
            "Corriente para la caída",
            "La de la carga instalada; la mínima por área solo dimensiona conductor y protección"
                .to_string(),
        ));
    }
    if s.resistance_at_terminals {
        rows.push((
            "Resistencia de los conductores",
            format!(
                "Tabla 9 ajustada a la temperatura de las terminales de cada tramo ({}; {})",
                profile.clause(Rule::Terminals),
                profile.clause(Rule::ResistanceTemperature)
            ),
        ));
    } else if let Some(t) = s.resistance_temperature_c {
        rows.push((
            "Resistencia de los conductores",
            format!("Ajustada a {t} °C"),
        ));
    }
    if let Some(sc) = &project.source.service {
        rows.push((
            "Acometida",
            format!(
                "{}{} en {} m; su caída se suma a la acumulada",
                if sc.conductors_per_phase > 1 {
                    format!("{}×", sc.conductors_per_phase)
                } else {
                    String::new()
                },
                size_label(&sc.size),
                crate::plain(sc.length_m)
            ),
        ));
    }
    rows
}

/// Un tramo por tipo: el alimentador general, el alimentador de subtablero
/// con más corriente, el circuito con la mayor caída acumulada y un motor.
fn representative<'a>(all: &'a [Item<'a>], project: &Project) -> Vec<(&'static str, &'a Item<'a>)> {
    let root = |item: &Item| {
        project
            .panels
            .iter()
            .any(|p| p.id == item.panel.id && p.parent.is_none())
    };
    let with_run = |i: &&Item| i.run.run.is_some();
    let nominal = |i: &Item| i.run.run.as_ref().map_or(0.0, |r| r.nominal_a);
    let cumulative = |i: &Item| {
        i.run
            .run
            .as_ref()
            .map_or(0.0, |r| r.cumulative_drop_percent)
    };
    let mut picks = Vec::new();
    if let Some(i) = all
        .iter()
        .filter(with_run)
        .find(|i| i.id == "ALIM" && root(i))
    {
        picks.push(("Alimentador que sale de la fuente.", i));
    }
    if let Some(i) = all
        .iter()
        .filter(with_run)
        .filter(|i| i.id == "ALIM" && !root(i))
        .max_by(|a, b| nominal(a).total_cmp(&nominal(b)))
    {
        picks.push(("Alimentador de subtablero con la mayor corriente.", i));
    }
    if let Some(i) = all
        .iter()
        .filter(with_run)
        .filter(|i| i.id != "ALIM" && i.id != "SEC" && !i.is_motor())
        .max_by(|a, b| cumulative(a).total_cmp(&cumulative(b)))
    {
        picks.push((
            "Circuito derivado con la mayor caída de tensión acumulada.",
            i,
        ));
    }
    if let Some(i) = all.iter().filter(with_run).find(|i| i.is_motor()) {
        picks.push(("Circuito derivado de motor (artículo 430).", i));
    }
    picks
}

/// Alimentadores desde la fuente hasta un tablero, en orden.
fn route<'a>(
    project: &Project,
    result: &'a ProjectResult,
    panel: &PanelResult,
) -> Vec<(String, &'a ieestudio_project::Run)> {
    let mut chain = Vec::new();
    let mut id = Some(panel.id.clone());
    while let Some(current) = id {
        if let Some(p) = result.panels.iter().find(|p| p.id == current) {
            if let Some(run) = p.secondary.as_ref().and_then(|s| s.run.as_ref()) {
                chain.push((format!("Secundario del transformador de {}", p.name), run));
            }
            if let Some(run) = &p.feeder.run {
                chain.push((format!("Alimentador de {}", p.name), run));
            }
        }
        id = project
            .panels
            .iter()
            .find(|p| p.id == current)
            .and_then(|p| p.parent.clone());
    }
    chain.reverse();
    chain
}

/// Lo que no cumple, lo que falta y los avisos del proyecto.
fn observations(result: &ProjectResult) -> Vec<String> {
    let mut notes = Vec::new();
    for panel in &result.panels {
        for (id, item) in panel_runs(panel) {
            for check in item.checks.iter().filter(|c| c.status != Status::Complies) {
                let who = match id.as_str() {
                    "ALIM" => format!("Alimentador de {}", panel.name),
                    "SEC" => format!("Secundario del transformador de {}", panel.name),
                    _ => format!("{id} {}", item.name),
                };
                let cite = cite_all(&check.references).map_or(String::new(), |c| format!(" ({c})"));
                // Lo que se ajusta en obra se dice como indicación de obra,
                // no como un dato que falta (decisión 0044).
                let (label, detail) = if check.is_on_site() {
                    let detail = check
                        .detail
                        .strip_prefix(ieestudio_project::ON_SITE)
                        .unwrap_or(&check.detail)
                        .trim_start_matches([':', ' ']);
                    ("Ajuste en obra", capitalize(detail))
                } else {
                    (check.status.label(), check.detail.clone())
                };
                notes.push(format!(
                    "- #estado({}) #h(4pt) *#{};* — #{};",
                    q(label),
                    q(&format!("{who}, {}", check.name.to_lowercase())),
                    q(&format!("{}{cite}.", detail.trim_end_matches('.')))
                ));
            }
        }
    }
    for group in result.fault.iter().flat_map(|f| &f.groups) {
        if group.status == Status::Complies {
            continue;
        }
        notes.push(format!(
            "- #estado({}) #h(4pt) *#{};* — #{};",
            q(interrupting_label(group)),
            q(&format!("Capacidad interruptiva en {}", group.place)),
            q(&format!(
                "{}.",
                capitalize(interrupting_detail(&group.summary()))
            ))
        ));
    }
    let warnings = result
        .warnings
        .iter()
        .cloned()
        .chain(result.duplicate_flags.iter().map(|f| f.text()))
        .chain(result.kind_hints.iter().map(|h| h.text()));
    for warning in warnings {
        notes.push(format!(
            "- #{};",
            q(&format!("{}.", capitalize(warning.trim_end_matches('.'))))
        ));
    }
    for label in &result.confirmed_general {
        notes.push(format!(
            "- #{};",
            q(&format!(
                "{label}: se confirmó como otra carga aunque su nombre parece de un motor; no aporta a la corriente de falla."
            ))
        ));
    }
    notes
}

fn w(watts: f64) -> String {
    format!("{} W", crate::plain(watts.round()))
}

fn va(volt_amperes: f64) -> String {
    format!("{} VA", crate::plain(volt_amperes.round()))
}

/// `a`, `a y b`, `a, b y c`.
fn list(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [one] => one.to_string(),
        [rest @ .., last] => format!("{} y {last}", rest.join(", ")),
    }
}

fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(c) => c.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Funciones de la memoria: portada, hoja de la empresa, índice, anexos y
/// tablas con encabezado.
const MEMORIA: &str = r##"
#let portada(subtitulo, lugar-fecha, filas) = page(header: none, footer: none, margin: (x: 2.5cm, y: 2.4cm))[
  #if logo != none { align(center, image(logo, height: 2.8cm)) } else { v(2.8cm) }
  #v(2cm)
  #align(center)[
    #text(24pt, font: "IBM Plex Sans SmBld", fill: azul)[MEMORIA DE CÁLCULO] \
    #v(2pt)
    #text(16pt, font: "IBM Plex Sans SmBld", fill: azul)[TÉCNICO-DESCRIPTIVA]
    #v(0.6cm)
    #line(length: 40%, stroke: 1.2pt + azul)
    #v(0.4cm)
    #text(13pt, subtitulo)
  ]
  #v(1.6cm)
  #table(
    columns: (4.6cm, 1fr), stroke: none, inset: (x: 0pt, y: 7pt),
    ..filas.map(((k, v)) => (text(font: "IBM Plex Sans SmBld", fill: azul, k), text(11pt, v))).flatten()
  )
  #v(1fr)
  #align(right, text(11pt, lugar-fecha))
]

#let hoja-empresa(nombre, domicilio, contacto, responsable, cedula) = page(header: none, footer: none, margin: (x: 2.5cm, y: 2.4cm))[
  #v(2.5cm)
  #align(center)[
    #text(13pt, font: "IBM Plex Sans SmBld", fill: azul)[DATOS DE LA EMPRESA]
    #v(1.4cm)
    #if logo != none { image(logo, height: 2.2cm); v(0.8cm) }
    #text(15pt, font: "IBM Plex Sans SmBld", nombre)
    #v(0.6cm)
    #if domicilio != "" { text(11pt, domicilio); v(0.3cm) }
    #if contacto != "" { text(11pt, contacto) }
  ]
  #v(1fr)
  #if responsable != "" {
    align(center)[
      #line(length: 55%, stroke: 0.6pt + tinta)
      #text(11pt, font: "IBM Plex Sans SmBld", responsable) \
      #text(9.5pt, fill: gris)[Responsable del proyecto#if cedula != "" [ · Cédula profesional #cedula]]
    ]
  }
  #v(2cm)
]

#let indice = page[
  #outline(title: text(15pt, font: "IBM Plex Sans SmBld", fill: azul)[Índice], depth: 2, indent: auto)
]

#let anexo(letra, titulo) = heading(level: 1, numbering: none, outlined: true)[Anexo #letra. #titulo]

#let tabla(columnas, encabezado, ..celdas) = {
  set text(8.5pt)
  table(
    columns: columnas,
    stroke: 0.5pt + linea,
    fill: (x, y) => if y == 0 { cabecera },
    inset: (x: 5pt, y: 4.5pt),
    table.header(..encabezado.map(e => text(font: "IBM Plex Sans SmBld", e))),
    ..celdas.pos(),
  )
}

#let tabla-titulo(t) = block(above: 1em, below: 0.4em, text(9pt, font: "IBM Plex Sans SmBld", fill: azul, t))
"##;

/// Criterios de selección con sus fórmulas.
const CRITERIA: &str = r##"
#criterio[Corriente nominal][#mono("I = P / (V · fp)") en una fase y #mono("I = P / (√3 · V · fp)") en tres fases. En alimentadores de dos o tres fases con carga desigual se toma la fase más cargada.]
#criterio[Corriente de diseño][#mono("Id = 1.25 · Ic + Inc"): 125 % de la carga continua más la no continua (210-19(a)(1), 215-2(a)(1)). En motores, 125 % de la corriente de tabla del motor mayor (430-22, 430-24).]
#criterio[Protección][Interruptor termomagnético de capacidad normalizada igual o inmediata superior a la corriente de diseño (240-6); el conductor queda protegido por él (240-4).]
#criterio[Conductor][Ampacidad de la Tabla 310-15(b)(16) corregida por temperatura y por agrupamiento, limitada por la temperatura de las terminales (110-14(c)); debe cubrir la corriente de diseño.]
#criterio[Puesta a tierra][Conductor de puesta a tierra de equipos por la capacidad del interruptor (Tabla 250-122), aumentado en proporción si el conductor de fase se aumenta (250-122(b)).]
#criterio[Canalización][Ocupación máxima del 40 % del área interior con tres o más conductores (Capítulo 10, Tabla 1).]
"##;

/// Fórmulas de la caída de tensión.
const DROP: &str = r##"
#criterio[Caída de tensión][#mono("e% = 2 · L · I · Zef / V · 100") en una fase y #mono("e% = √3 · L · I · Zef / V · 100") en tres fases, con #mono("Zef = R · cos θ + X · sen θ") de la Tabla 9 del Capítulo 10 y L en kilómetros. En 1F-3H con fases desiguales se suma la caída del neutro.]
"##;

/// Los pasos de una barra que no se escribieron ya en otra. Si se repiten
/// todos, una línea lo dice.
fn new_steps(
    out: &mut String,
    all: &[ieestudio_project::Step],
    seen: &mut std::collections::HashSet<(String, String)>,
) {
    let fresh: Vec<ieestudio_project::Step> = all
        .iter()
        .filter(|s| seen.insert((s.title.clone(), s.substitution.clone())))
        .cloned()
        .collect();
    let repeated = all.len() - fresh.len();
    if repeated > 0 {
        let _ = writeln!(
            out,
            "#text(size: 8.5pt, fill: gris)[{}]\n",
            if repeated == 1 {
                "Un paso es igual a uno ya calculado arriba y no se repite.".to_string()
            } else {
                format!("{repeated} pasos son iguales a los ya calculados arriba y no se repiten.")
            }
        );
    }
    steps(out, &fresh);
}

#[cfg(test)]
mod tests {
    use super::without_decisions;

    #[test]
    fn quita_las_citas_a_decisiones() {
        assert_eq!(
            without_decisions("método punto a punto (decisión 0031); sigue"),
            "método punto a punto; sigue"
        );
        assert_eq!(
            without_decisions("transformador (decisión 0028)."),
            "transformador."
        );
        assert_eq!(without_decisions("(criterio, decisión 0030)"), "(criterio)");
        assert_eq!(
            without_decisions("(decisión 0029, D-3) y más"),
            "(D-3) y más"
        );
        assert_eq!(
            without_decisions("una decisión del proyecto"),
            "una decisión del proyecto"
        );
    }
}
