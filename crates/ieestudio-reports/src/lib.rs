//! Memoria de cálculo en PDF.
//!
//! El documento se escribe como texto Typst a partir del proyecto y de su
//! resultado, y Typst lo compone. Todo el contenido sale del resultado ya
//! calculado: aquí no se calcula nada.

use std::fmt::Write as _;

use ieestudio_core::{CircuitKind, System};
use ieestudio_diagrams::plan;
use ieestudio_project::quick::{QuickInput, QuickResult};
use ieestudio_project::verdict::Verdict;
use ieestudio_project::{
    insulation_name, material_name, size_label, MinimumLighting, PanelResult, Project, ProjectInfo,
    ProjectResult, RunResult, Status, Step,
};
use ieestudio_rules::{cite_all, Profile, Rule};
use typst_as_lib::TypstEngine;
use typst_layout::PagedDocument;

static FONTS: [&[u8]; 3] = [
    include_bytes!("../../../assets/fonts/IBMPlexSans-Regular.ttf"),
    include_bytes!("../../../assets/fonts/IBMPlexSans-SemiBold.ttf"),
    include_bytes!("../../../assets/fonts/IBMPlexMono-Regular.ttf"),
];

/// Estilo y funciones del documento.
const PREAMBLE: &str = r##"
#let tinta = rgb("#1b222c")
#let gris = rgb("#5d6877")
#let linea = rgb("#d5dae1")
#let acento = rgb("#b97a00")
#let bien = rgb("#1f8a5b")
#let mal = rgb("#b8401a")
#let duda = rgb("#7a5a00")

#set document(title: titulo, author: "IEEStudio")
#set page(
  paper: "us-letter",
  margin: (x: 1.8cm, top: 2.2cm, bottom: 2cm),
  header: context {
    set text(8pt, fill: gris)
    grid(columns: (1fr, auto), titulo, [IEEStudio · #perfil])
    v(-6pt)
    line(length: 100%, stroke: 0.5pt + linea)
  },
  footer: context {
    set text(8pt, fill: gris)
    grid(
      columns: (1fr, auto),
      [Generado con IEEStudio #version. No constituye aprobación profesional.],
      [Página #counter(page).display() de #counter(page).final().first()],
    )
  },
)
#set text(font: "IBM Plex Sans", size: 9.5pt, fill: tinta, lang: "es")
#set par(leading: 0.55em)
#show heading.where(level: 1): it => block(above: 1.6em, below: 0.8em, text(13pt, font: "IBM Plex Sans SmBld", it.body))
#show heading.where(level: 2): it => block(above: 1.4em, below: 0.7em, text(10.5pt, font: "IBM Plex Sans SmBld", it.body))

#let mono(t) = text(font: "IBM Plex Mono", size: 8.5pt, t)
#let estado(e) = {
  let color = if e == "Cumple" { bien } else if e == "No cumple" { mal } else { duda }
  text(fill: color, font: "IBM Plex Sans SmBld", e)
}
#let rotulo(t) = text(7.5pt, fill: gris, tracking: 0.4pt, upper(t))

#let datos(..pares) = table(
  columns: (5.2cm, 1fr),
  stroke: (x, y) => (bottom: 0.5pt + linea),
  inset: (x: 0pt, y: 4.5pt),
  ..pares.pos().enumerate().map(((i, c)) => if calc.even(i) { text(fill: gris, c) } else { c })
)

#let paso(n, nombre, formula, sustitucion, nota, ref) = block(
  breakable: false,
  width: 100%,
  inset: (left: 0pt, y: 3pt),
  grid(
    columns: (0.7cm, 1fr),
    text(11pt, font: "IBM Plex Sans SmBld", fill: acento, str(n)),
    {
      text(font: "IBM Plex Sans SmBld", nombre)
      if formula != none { linebreak(); text(fill: gris, mono(formula)) }
      linebreak()
      mono(sustitucion)
      if nota != none { linebreak(); text(8.5pt, fill: gris, nota) }
      if ref != none { linebreak(); text(7.5pt, fill: acento, "Referencia: " + ref) }
    },
  ),
)

#let cuadro(..filas) = {
  set text(8pt)
  table(
    columns: (auto, 1fr, auto, auto, auto, auto, auto, auto, auto, auto, auto, auto),
    align: (x, y) => if x in (2, 3, 4, 9, 10) { right } else { left },
    stroke: (x, y) => (bottom: 0.5pt + linea),
    inset: (x: 4pt, y: 4.5pt),
    table.header(
      ..("ID", "Descripción", "Carga W", "I A", "L m", "Calibre", "Tierra", "Tubo", "ITM", "e %", "Σe %", "Estado").map(rotulo),
    ),
    ..filas.pos(),
  )
}
"##;

/// Texto como cadena de Typst, con comillas y diagonales invertidas escapadas.
fn q(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

fn opt(text: &Option<String>) -> String {
    text.as_deref().map_or("none".to_string(), q)
}

/// `220/127 V, 3F-4H, trifásico en estrella`. La topología es la declarada
/// (decisión 0030); sin ella, lo dice.
fn system_label(system: &System) -> String {
    let volts = match (system.line_to_line_v, system.line_to_neutral_v) {
        (Some(ll), Some(ln)) => format!("{ll:.0}/{ln:.0} V"),
        (Some(v), None) | (None, Some(v)) => format!("{v:.0} V"),
        (None, None) => "sin tensión definida".to_string(),
    };
    match system.topology {
        Some(t) => format!("{volts}, {}", t.label()),
        None => format!("{volts}, topología sin declarar"),
    }
}

fn kind_label(kind: CircuitKind) -> &'static str {
    match kind {
        CircuitKind::LineToNeutral => "1 fase y neutro",
        CircuitKind::LineToLine => "2 fases",
        CircuitKind::ThreePhase => "3 fases",
    }
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn yes_no(value: bool) -> &'static str {
    if value {
        "Sí"
    } else {
        "No"
    }
}

fn today() -> String {
    const MONTHS: [&str; 12] = [
        "enero",
        "febrero",
        "marzo",
        "abril",
        "mayo",
        "junio",
        "julio",
        "agosto",
        "septiembre",
        "octubre",
        "noviembre",
        "diciembre",
    ];
    use chrono::Datelike;
    let now = chrono::Local::now();
    format!(
        "{} de {} de {}",
        now.day(),
        MONTHS[now.month0() as usize],
        now.year()
    )
}

fn head(out: &mut String, title: &str, profile: &str) {
    let _ = writeln!(out, "#let titulo = {}", q(title));
    let _ = writeln!(out, "#let perfil = {}", q(&profile.to_uppercase()));
    let _ = writeln!(out, "#let version = {}", q(env!("CARGO_PKG_VERSION")));
    out.push_str(PREAMBLE);
}

fn data_table(out: &mut String, rows: &[(&str, String)]) {
    out.push_str("#datos(\n");
    for (name, value) in rows {
        let _ = writeln!(out, "  {}, {},", q(name), q(value));
    }
    out.push_str(")\n");
}

fn steps(out: &mut String, steps: &[Step]) {
    for (i, step) in steps.iter().enumerate() {
        let _ = writeln!(
            out,
            "#paso({}, {}, {}, {}, {}, {})",
            i + 1,
            q(&step.title),
            opt(&step.formula),
            q(&step.substitution),
            opt(&step.note),
            opt(&cite_all(&step.references))
        );
    }
}

/// Espacio para firmas. Con los datos de la obra, los nombres ya impresos.
fn signatures(out: &mut String, info: Option<&ProjectInfo>) {
    let name = |text: &str| {
        if text.trim().is_empty() {
            String::new()
        } else {
            format!("#text(9.5pt, {})\\ ", q(text.trim()))
        }
    };
    let (prepared, responsible) = match info {
        Some(i) => {
            let license = if i.license.trim().is_empty() {
                String::new()
            } else {
                format!("Cédula profesional {}", i.license.trim())
            };
            (
                name(&i.prepared_by),
                format!("{}{}", name(&i.responsible), name(&license)),
            )
        }
        None => (String::new(), String::new()),
    };
    let _ = writeln!(
        out,
        r#"
#v(1.6cm)
#block(breakable: false, grid(
  columns: (1fr, 1fr),
  column-gutter: 1.5cm,
  [#line(length: 100%, stroke: 0.5pt + tinta) {prepared}#text(8.5pt, fill: gris)[Elaboró: nombre, firma y fecha]],
  [#line(length: 100%, stroke: 0.5pt + tinta) {responsible}#text(8.5pt, fill: gris)[Revisó y aprobó: nombre, cédula profesional y firma]],
))"#
    );
}

/// `Sin falla estimada` o `Dato inválido, sin falla estimada`.
fn issue_heading(kind: ieestudio_project::fault::IssueKind) -> &'static str {
    match kind {
        ieestudio_project::fault::IssueKind::Invalid => "Dato inválido, sin falla estimada",
        _ => "Sin falla estimada",
    }
}

/// Cálculo, verificación normativa y aprobación profesional, en tres filas.
fn verdict_table(out: &mut String, verdict: &Verdict, code: &str) {
    out.push_str("#table(columns: (4.2cm, 2.6cm, 1fr), stroke: (x, y) => (bottom: 0.5pt + linea), inset: (x: 0pt, y: 5pt),\n");
    for (level, status, detail) in verdict.lines(code) {
        let state = match status {
            Status::Complies => "Cumple",
            Status::Fails => "No cumple",
            Status::NotEvaluated => "Pendiente",
        };
        // El encabezado no cabe con la norma en la columna del estado.
        let (label, explanation) = verdict.split_line(&detail);
        let _ = writeln!(
            out,
            "  text(fill: gris, {}), text(font: \"IBM Plex Sans SmBld\", fill: if {} == \"Cumple\" {{ bien }} else if {} == \"No cumple\" {{ mal }} else {{ duda }}, {}), {},",
            q(level),
            q(state),
            q(state),
            q(&label),
            q(&explanation)
        );
    }
    out.push_str(")\n");
}

/// Carga del alimentador por grupo, según el artículo 220.
fn demand_table(out: &mut String, panel: &ieestudio_project::PanelResult) {
    if panel.demand.is_empty() || panel.load_unknown.is_some() {
        return;
    }
    out.push_str("#table(columns: (4.4cm, 2.1cm, 1fr, 2.1cm), stroke: (x, y) => (bottom: 0.5pt + linea), inset: (x: 0pt, y: 4pt), align: (left, right, left, right),\n");
    out.push_str("  text(fill: gris, size: 8pt)[Carga del alimentador], text(fill: gris, size: 8pt)[Conectada VA], text(fill: gris, size: 8pt)[#h(8pt)Factor de demanda], text(fill: gris, size: 8pt)[Calculada VA],\n");
    for line in &panel.demand {
        let cite = cite_all(&line.references).map_or(String::new(), |c| format!(" · {c}"));
        let _ = writeln!(
            out,
            "  {}, {}, [#h(8pt)#text(size: 8pt, {})#text(size: 7pt, fill: gris, {})], {},",
            q(&line.label),
            q(&format!("{:.0}", line.connected_va)),
            q(&line.detail),
            q(&cite),
            q(&format!("{:.0}", line.demanded_va)),
        );
    }
    let _ = writeln!(
        out,
        "  text(font: \"IBM Plex Sans SmBld\", \"Total\"), {}, [], text(font: \"IBM Plex Sans SmBld\", {}),",
        q(&format!(
            "{:.0}",
            panel.demand.iter().map(|l| l.connected_va).sum::<f64>()
        )),
        q(&format!("{:.0}", panel.demanded_va)),
    );
    out.push_str(")\n");
}

fn schedule_row(out: &mut String, id: &str, item: &RunResult) {
    let cells: Vec<String> = match &item.run {
        Some(run) => {
            let size = if run.conductors_per_phase > 1 {
                format!("{}×{}", run.conductors_per_phase, run.size.0)
            } else {
                run.size.0.clone()
            };
            vec![
                load_cell(item.load_w),
                format!("{:.2}", run.nominal_a),
                format!("{:.1}", run.length_m),
                size,
                run.grounding_size.0.clone(),
                run.conduit
                    .as_ref()
                    .map_or("—".to_string(), |c| c.short_label()),
                format!("{}P-{:.0}", run.poles, run.breaker_a),
                format!("{:.2}", run.drop_percent),
                format!("{:.2}", run.cumulative_drop_percent),
            ]
        }
        None => {
            let mut cells = vec![load_cell(item.load_w)];
            cells.extend(std::iter::repeat_n("—".to_string(), 8));
            cells
        }
    };
    let _ = write!(out, "  {}, {}, ", q(id), q(&item.name));
    for cell in cells {
        let _ = write!(out, "mono({}), ", q(&cell));
    }
    let _ = writeln!(out, "estado({}),", q(item.status.label()));
}

fn panel_runs(panel: &PanelResult) -> impl Iterator<Item = (String, &RunResult)> {
    std::iter::once(("ALIM".to_string(), &panel.feeder))
        .chain(panel.secondary.iter().map(|s| ("SEC".to_string(), s)))
        .chain(panel.circuits.iter().map(|c| (c.id.clone(), c)))
}

/// Texto Typst de la memoria de cálculo de un proyecto.
pub fn project_source(project: &Project, result: &ProjectResult) -> String {
    let s = &project.settings;
    let profile = Profile::by_id(&project.profile).unwrap_or(Profile::nom_001_sede_2012());
    let mut out = String::new();
    let info = &project.info;
    let revision = info.revision.trim();
    head(
        &mut out,
        &if revision.is_empty() {
            format!("Memoria de cálculo · {}", project.name)
        } else {
            format!("Memoria de cálculo · {} · Rev. {revision}", project.name)
        },
        &project.profile,
    );
    let date = if info.date.trim().is_empty() {
        today()
    } else {
        info.date.trim().to_string()
    };

    let _ = writeln!(
        out,
        "#text(18pt, font: \"IBM Plex Sans SmBld\", \"Memoria de cálculo eléctrico\")\n\n#text(12pt, {})\n\n#text(fill: gris, {})",
        q(&project.name),
        q(&format!(
            "Instalación eléctrica de baja tensión calculada con la {} · {date}",
            project.profile.to_uppercase(),
        ))
    );

    let mut work: Vec<(&str, String)> = Vec::new();
    for (label, value) in [
        ("Cliente", &info.client),
        ("Ubicación", &info.location),
        ("Revisión", &info.revision),
        ("Elaboró", &info.prepared_by),
        ("Responsable", &info.responsible),
        ("Cédula profesional", &info.license),
    ] {
        if !value.trim().is_empty() {
            work.push((label, value.trim().to_string()));
        }
    }
    if !work.is_empty() {
        out.push_str("\n= Datos de la obra\n");
        data_table(&mut out, &work);
    }

    out.push_str("\n= Datos y criterios de diseño\n");
    data_table(
        &mut out,
        &[
            (
                "Suministro",
                format!(
                    "{}, {}",
                    project.source.name,
                    system_label(&project.source.system)
                ),
            ),
            (
                "Tipo de inmueble",
                project
                    .occupancy
                    .as_deref()
                    .and_then(|id| profile.occupancy(id))
                    .map_or("Sin elegir".to_string(), |o| {
                        format!("{} ({} VA/m², Tabla 220-12)", o.label, o.va_per_m2)
                    }),
            ),
            // Lo que la norma pide y este cálculo no verifica, para que nadie
            // lo dé por revisado (decisión 0018). Con datos de la fuente la
            // capacidad interruptiva se verifica por bus infinito (0023).
            match &result.fault {
                Some(study) => ("Capacidad interruptiva", interrupting_basis(profile, study)),
                None => (
                    "Fuera de alcance",
                    result
                        .verdict
                        .out_of_scope
                        .iter()
                        .map(|o| format!("{}: {}", o.label(), o.resolve_with))
                        .collect::<Vec<_>>()
                        .join("; "),
                ),
            },
            (
                "Conductor al electrodo de puesta a tierra",
                result.grounding_electrode.as_ref().map_or(
                    "Sin alimentador calculado desde la fuente".to_string(),
                    |g| {
                        format!(
                            "{} de cobre para una acometida de {} (Tabla 250-66)",
                            size_label(&g.size),
                            g.service
                        )
                    },
                ),
            ),
            ("Conductor", capitalize(material_name(s.material))),
            ("Aislamiento", insulation_name(s.insulation).to_string()),
            ("Canalización", s.conduit.to_string()),
            ("Temperatura ambiente", format!("{} °C", s.ambient_c)),
            ("Lugar mojado", yes_no(s.wet_location).to_string()),
            (
                "Conductor de puesta a tierra",
                if s.bare_grounding {
                    "Desnudo"
                } else {
                    "Aislado"
                }
                .to_string(),
            ),
            (
                "Caída de tensión permitida",
                format!(
                    "{} % en circuitos derivados, {} % en alimentadores y {} % acumulada",
                    s.branch_drop_limit_percent,
                    s.feeder_drop_limit_percent,
                    s.total_drop_limit_percent
                ),
            ),
            (
                "Carga mínima de alumbrado",
                match s.minimum_lighting {
                    MinimumLighting::EveryPanel => format!(
                        "Por área en cada tablero ({})",
                        profile.clause(Rule::LightingLoad)
                    ),
                    MinimumLighting::TotalAtSource => format!(
                        "Con el área total en el alimentador general ({}); los subtableros sin área se calculan con su carga capturada",
                        profile.clause(Rule::LightingLoad)
                    ),
                },
            ),
            (
                "Temperatura de terminales",
                if s.terminals_75c {
                    format!(
                        "75 °C: el equipo está marcado para conductores de 75 °C ({}); los tramos que dicen otra cosa lo indican",
                        profile.clause(Rule::Terminals)
                    )
                } else {
                    format!(
                        "Regla de {}: 60 °C con 100 A o menos, 75 °C arriba de 100 A, salvo los tramos con terminales de 75 °C declaradas",
                        profile.clause(Rule::Terminals)
                    )
                },
            ),
            (
                "Corriente para la caída de tensión",
                if s.drop_with_installed_load {
                    "La de la carga capturada con sus factores de demanda, sin lo que agrega la mínima por área; la mínima dimensiona conductor y protección".to_string()
                } else {
                    "La de la carga calculada del tramo, con la mínima por área si la hay".to_string()
                },
            ),
            (
                "Resistencia para la caída de tensión",
                match s.resistance_temperature_c {
                    Some(t) => format!(
                        "Ajustada a {t} °C ({})",
                        profile.clause(Rule::ResistanceTemperature)
                    ),
                    None => format!(
                        "La de la tabla de impedancias, a 75 °C ({})",
                        profile.clause(Rule::Impedance)
                    ),
                },
            ),
            (
                "Interruptores",
                format!(
                    "Capacidades normalizadas ({}), {} 16, 32 y 63 A",
                    profile.clause(Rule::StandardRatings),
                    if s.include_iec_ratings {
                        "incluidas"
                    } else {
                        "sin"
                    }
                ),
            ),
            (
                "Norma",
                format!(
                    "{}, {} (edición {})",
                    profile.document.code, profile.document.title, profile.document.edition
                ),
            ),
        ],
    );

    out.push_str("\n= Resumen\n");
    verdict_table(&mut out, &result.verdict, &profile.document.code);
    let _ = writeln!(
        out,
        "De los tramos calculados, #text(fill: bien, font: \"IBM Plex Sans SmBld\")[{} cumplen], #text(fill: mal, font: \"IBM Plex Sans SmBld\")[{} no cumplen] y #text(fill: duda, font: \"IBM Plex Sans SmBld\")[{} quedaron sin evaluar]. Un tramo «sin evaluar» no está aprobado: falta un dato o su regla aún no está implementada. La capacidad interruptiva se revisa aparte, por tablero.",
        result.complies, result.fails, result.not_evaluated
    );

    for panel in &result.panels {
        let _ = writeln!(out, "\n== Cuadro de cargas · #{};", q(&panel.name));
        let [a, b, c] = panel.phase_va;
        let mut transformer = String::new();
        if let Some(t) = &panel.transformer {
            match (t.kva, t.load_percent) {
                (Some(kva), Some(load)) => transformer.push_str(&format!(
                    " Se alimenta por un transformador intermedio de {kva} kVA (primario {}, secundario {}), cargado al {load:.0} %.",
                    t.primary_a.map_or("—".into(), |a| format!("{a:.2} A")),
                    t.secondary_a.map_or("—".into(), |a| format!("{a:.2} A")),
                )),
                (Some(kva), None) => transformer.push_str(&format!(
                    " Se alimenta por un transformador intermedio de {kva} kVA; su carga no se conoce."
                )),
                _ => transformer.push_str(
                    " Se alimenta por un transformador intermedio sin potencia capturada: sus dos lados quedan sin calcular.",
                ),
            }
        }
        let balance = match panel.imbalance_percent {
            Some(i) => format!(
                " Carga por fase: A {a:.0} VA, B {b:.0} VA, C {c:.0} VA; desbalance de {i:.1} %."
            ),
            None => String::new(),
        };
        // Una suma parcial no es la carga del tablero (pendiente 19).
        let load = match &panel.load_unknown {
            None => format!(
                "Carga conectada de {:.0} W y carga calculada del alimentador de {:.0} VA ({:.0} W, factor resultante {:.2}), factor de potencia {:.2}.{balance}",
                panel.connected_w, panel.demanded_va, panel.demanded_w, panel.demand_factor, panel.power_factor
            ),
            Some(why) => format!("La carga del tablero no se conoce: {why}."),
        };
        let _ = writeln!(
            out,
            "#text(fill: gris, {})",
            q(&format!("{load}{transformer}"))
        );
        demand_table(&mut out, panel);
        out.push_str("#cuadro(\n");
        for (id, item) in panel_runs(panel) {
            schedule_row(&mut out, &id, item);
        }
        out.push_str(")\n");
    }

    // Diagrama unifilar en una hoja horizontal, ajustado a la página.
    let svg = plan(project, result).to_svg();
    let _ = writeln!(
        out,
        "\n#page(flipped: true)[\n= Diagrama unifilar\n#block(height: 1fr, width: 100%, image(bytes({}), format: \"svg\", width: 100%, height: 100%, fit: \"contain\"))\n]",
        q(&svg)
    );

    // Observaciones: todo lo que no cumple o no se evaluó, y los avisos.
    let mut notes = Vec::new();
    for panel in &result.panels {
        for (id, item) in panel_runs(panel) {
            for check in item.checks.iter().filter(|c| c.status != Status::Complies) {
                let who = if id == "ALIM" {
                    format!("Alimentador de {}", panel.name)
                } else if id == "SEC" {
                    format!("Secundario del transformador de {}", panel.name)
                } else {
                    format!("{id} {}", item.name)
                };
                let cite = cite_all(&check.references).map_or(String::new(), |c| format!(" ({c})"));
                notes.push(format!(
                    "- #estado({}) · #{}; · #{}; #{};",
                    q(check.status.label()),
                    q(&who),
                    q(&format!("{}:", check.name)),
                    q(&format!("{}{cite}", check.detail))
                ));
            }
        }
    }
    // La capacidad interruptiva, una vez por lugar.
    for group in result.fault.iter().flat_map(|f| &f.groups) {
        if group.status == Status::Complies {
            continue;
        }
        let cite = cite_all(&group.references).map_or(String::new(), |c| format!(" ({c})"));
        notes.push(format!(
            "- #estado({}) · #{}; · #{};",
            q(interrupting_label(group)),
            q(&format!("Capacidad interruptiva en {}:", group.place)),
            q(&format!("{}{cite}", interrupting_detail(&group.summary())))
        ));
    }
    for warning in &result.warnings {
        notes.push(format!(
            "- #text(fill: duda, font: \"IBM Plex Sans SmBld\")[Aviso] · #{};",
            q(warning)
        ));
    }
    for flag in &result.duplicate_flags {
        notes.push(format!(
            "- #text(fill: duda, font: \"IBM Plex Sans SmBld\")[Aviso] · #{};",
            q(&flag.text())
        ));
    }
    for hint in &result.kind_hints {
        notes.push(format!(
            "- #text(fill: duda, font: \"IBM Plex Sans SmBld\")[Aviso] · #{};",
            q(&hint.text())
        ));
    }
    for label in &result.confirmed_general {
        notes.push(format!(
            "- Nota · #{};",
            q(&format!(
                "{label}: se confirmó como otra carga aunque su nombre parece de un motor; no aporta a la corriente de falla"
            ))
        ));
    }
    out.push_str("\n= Observaciones\n");
    if notes.is_empty() {
        out.push_str("Todos los tramos cumplen y no hay avisos.\n");
    } else {
        out.push_str(&notes.join("\n"));
        out.push('\n');
    }

    if let Some(study) = &result.fault {
        out.push_str("\n= Corriente de falla y capacidad interruptiva\n");
        out.push_str(&format!("#text(fill: gris)[Método conservador. El dato de la suministradora en baja tensión se usa tal cual; en media tensión, la red se representa con la impedancia que da esa corriente y se combina en cuadratura con la del transformador de la acometida (decisión 0029). Sin dato, por bus infinito: la red aguas arriba se toma sin impedancia. En cada tablero se descuentan sus alimentadores (método punto a punto, decisión 0031): resistencia y reactancia de la Tabla 9, con la resistencia corregida a {temp} °C con la Tabla 8, nota 2, combinadas en cuadratura con la impedancia de la fuente, cuya relación X/R no se conoce; un tramo sin longitud no se descuenta. Así cada valor sigue siendo una cota superior. Los motores de cada tensión aportan completos y los de otra tensión llegan a través de la impedancia de su transformador (decisión 0028). En el secundario de un transformador monofásico con derivación central (1F-3H) manda la falla de fase a neutro, estimada como {ln} veces la de fase a fase (máximo teórico del método punto a punto de Eaton Bussmann, decisión 0029); el dato de la suministradora no se multiplica. Un interruptor que alcanza la falla cumple; uno que no, queda no concluyente y requiere un estudio de cortocircuito.]\n", ln = study.line_to_neutral_factor, temp = study.conductor_temperature_c));
        out.push_str("\n== Punto de conexión\n");
        match (&study.source, &study.source_issue) {
            (Some(bus), _) => {
                steps(&mut out, &bus.steps);
                motor_table(&mut out, bus);
            }
            (None, Some(issue)) => {
                let _ = writeln!(
                    out,
                    "#text(fill: duda)[#{};]",
                    q(&format!("{}: {}.", issue_heading(issue.kind), issue.reason))
                );
            }
            (None, None) => {}
        }
        for panel in &result.panels {
            match (&panel.fault, &panel.fault_issue) {
                (Some(bus), _) => {
                    // Las barras con su propia falla: las de un transformador
                    // y las que descuentan sus alimentadores (decisión 0031).
                    if matches!(
                        bus.origin,
                        ieestudio_project::fault::FaultOrigin::Transformer { .. }
                    ) || bus.feeders.is_some()
                    {
                        let _ = writeln!(out, "\n== Barras de #{};", q(&panel.name));
                        steps(&mut out, &bus.steps);
                        motor_table(&mut out, bus);
                    }
                }
                // Lo que falta y lo que es inválido se escriben los dos, cada
                // uno con su nombre (H-11).
                (None, Some(issue))
                    if issue.kind != ieestudio_project::fault::IssueKind::OutOfScope =>
                {
                    let _ = writeln!(out, "\n== Barras de #{};", q(&panel.name));
                    let _ = writeln!(
                        out,
                        "#text(fill: duda)[#{};]",
                        q(&format!("{}: {}.", issue_heading(issue.kind), issue.reason))
                    );
                }
                _ => {}
            }
        }
        if !study.incomplete_motors.is_empty() {
            out.push_str("\n== Motores sin datos\n");
            out.push_str("#text(fill: gris)[Su aportación no se pudo calcular: la capacidad interruptiva de las barras a las que aportarían queda no concluyente.]\n");
            let rows: Vec<(&str, String)> = study
                .incomplete_motors
                .iter()
                .map(|m| (m.label.as_str(), capitalize(&m.missing)))
                .collect();
            data_table(&mut out, &rows);
        }
        let rows: Vec<(String, String)> = result
            .panels
            .iter()
            .filter_map(|p| {
                p.fault
                    .as_ref()
                    .map(|f| (p.name.clone(), format!("{:.2} kA", f.total_ka)))
            })
            .collect();
        out.push_str("\n== Falla en las barras de cada tablero\n");
        let rows: Vec<(&str, String)> = rows.iter().map(|(a, b)| (a.as_str(), b.clone())).collect();
        data_table(&mut out, &rows);
        // Una verificación por lugar, con sus interruptores.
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
            // Cómo se obtuvo: datos, hipótesis, lo que aporta y lo que falta.
            for (title, items) in group.trace.sections() {
                let _ = writeln!(
                    out,
                    "#text(size: 8.5pt, fill: gris, font: \"IBM Plex Sans SmBld\")[#{};]",
                    q(title)
                );
                for item in items {
                    let _ = writeln!(out, "#text(size: 8.5pt)[- #{};]", q(&item));
                }
            }
            let rows: Vec<(&str, String)> = group
                .breakers
                .iter()
                .map(|b| {
                    (
                        b.label.as_str(),
                        match b.ka {
                            Some(ka) => format!("{ka} kA"),
                            None => "Sin dato".to_string(),
                        },
                    )
                })
                .collect();
            data_table(&mut out, &rows);
        }
    }

    out.push_str("\n= Procedimiento de cálculo\n");
    out.push_str("#text(fill: gris)[Cada tramo muestra la fórmula, los valores sustituidos y la tabla o artículo de la norma. Los valores se presentan redondeados; el cálculo se hace sin redondear pasos intermedios.]\n");
    for panel in &result.panels {
        for (id, item) in panel_runs(panel) {
            let title = if id == "ALIM" {
                format!("Alimentador de {}", panel.name)
            } else if id == "SEC" {
                format!("Secundario del transformador de {}", panel.name)
            } else {
                format!("{id} · {}", item.name)
            };
            let _ = writeln!(
                out,
                "\n#block(breakable: false)[\n== #{};\n#estado({}) #h(6pt) #text(fill: gris, {})\n]",
                q(&title),
                q(item.status.label()),
                q(&item
                    .load_w
                    .map_or_else(|| "Sin potencia".to_string(), |w| format!("Carga de {w:.0} W")))
            );
            match &item.run {
                Some(run) => steps(&mut out, &run.steps),
                None => {
                    for check in &item.checks {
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

    signatures(&mut out, Some(&project.info));
    out
}

/// Texto Typst de la hoja de un cálculo rápido.
pub fn quick_source(input: &QuickInput, result: &QuickResult) -> String {
    let mut out = String::new();
    head(&mut out, "Hoja de cálculo · circuito", "nom-001-sede-2012");
    let _ = writeln!(
        out,
        "#text(18pt, font: \"IBM Plex Sans SmBld\", \"Hoja de cálculo de un circuito\")\n\n#text(fill: gris, {})",
        q(&format!(
            "Corriente, protección, conductor, tubería y caída de tensión con la NOM-001-SEDE-2012 · {}",
            today()
        ))
    );

    out.push_str("\n= Datos\n");
    let load = if input.load_in_amperes {
        format!("{} A, capturada como corriente", input.current_a)
    } else {
        format!("{} W", input.power_w)
    };
    let conductor = if input.conductors_per_phase > 1 {
        format!(
            "{} de {} por fase, {} {}",
            input.conductors_per_phase,
            size_label(&input.size),
            material_name(input.material),
            insulation_name(input.insulation)
        )
    } else {
        format!(
            "{} de {} {}",
            size_label(&input.size),
            material_name(input.material),
            insulation_name(input.insulation)
        )
    };
    data_table(
        &mut out,
        &[
            (
                "Sistema y conexión",
                format!(
                    "{}, {}",
                    system_label(&input.system),
                    kind_label(input.kind)
                ),
            ),
            ("Carga", load),
            ("Factor de potencia", format!("{:.2}", input.power_factor)),
            ("Carga continua", yes_no(input.continuous).to_string()),
            ("Longitud", format!("{} m", input.length_m)),
            ("Conductor de fase", conductor),
            ("Canalización", input.conduit.to_string()),
            ("Temperatura ambiente", format!("{} °C", input.ambient_c)),
            (
                "Límite de caída de tensión",
                format!("{} %", input.limit_percent),
            ),
        ],
    );

    out.push_str("\n= Resultado\n");
    let mut rows = vec![("Corriente nominal", format!("{:.2} A", result.current_a))];
    match &result.protection {
        Ok(p) => {
            rows.push(("Corriente de diseño", format!("{:.2} A", p.design_a)));
            rows.push(("Interruptor", format!("{}P-{:.0} A", p.poles, p.breaker_a)));
            rows.push((
                "Conductor de fase",
                format!(
                    "{}: {:.2} A permitidos, {}",
                    size_label(&input.size),
                    p.allowable_ampacity_a,
                    p.status.label().to_lowercase()
                ),
            ));
            if let Some(ground) = &p.grounding_size {
                rows.push(("Puesta a tierra", size_label(ground)));
            }
            if let Some(why) = &p.grounding_error {
                rows.push(("Puesta a tierra", format!("Sin evaluar: {why}")));
            }
            if let Some(conduit) = &p.conduit {
                rows.push(("Tubería", conduit.clone()));
            }
            if let Some(why) = &p.conduit_error {
                rows.push(("Tubería", format!("Sin evaluar: {why}")));
            }
        }
        Err(e) => {
            rows.push(("Protección y conductor", format!("Sin evaluar: {e}")));
        }
    }
    rows.push((
        "Caída de tensión",
        format!(
            "{:.2} V, {:.2} % de {:.0} V: {}",
            result.drop.drop_v,
            result.drop.drop_percent,
            result.drop.reference_voltage_v,
            result.status.label().to_lowercase()
        ),
    ));
    verdict_table(&mut out, &result.verdict(), "NOM-001-SEDE-2012");
    data_table(&mut out, &rows);
    for warning in &result.warnings {
        let _ = writeln!(
            out,
            "#text(fill: duda, font: \"IBM Plex Sans SmBld\")[Aviso] · #{};\n",
            q(warning)
        );
    }

    out.push_str("\n= Procedimiento\n");
    steps(&mut out, &result.steps);

    out.push_str("\n= Alternativas\n");
    for rec in &result.recommendations {
        let _ = writeln!(
            out,
            "- #text(font: \"IBM Plex Sans SmBld\", {}) · #mono({}) · #text(fill: gris, {})",
            q(&rec.title),
            q(&rec.value),
            q(&rec.detail)
        );
    }
    out.push_str("\n#text(8.5pt, fill: gris)[Supone lugar seco, carga lineal, tierra desnuda y, con conductores en paralelo, un juego por tubo.]\n");

    signatures(&mut out, None);
    out
}

fn compose(source: String) -> Result<PagedDocument, String> {
    let engine = TypstEngine::builder()
        .main_file(source)
        .fonts(FONTS)
        .build();
    engine
        .compile()
        .output
        .map_err(|e| format!("no se pudo componer el documento: {e}"))
}

fn render(source: String) -> Result<Vec<u8>, String> {
    Composed {
        document: compose(source)?,
    }
    .pdf()
}

/// Página rasterizada para mostrarla en pantalla: RGBA de 8 bits.
pub struct PageImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Una memoria ya compuesta. Componer es lo caro (Typst acomoda todo el
/// texto); con el documento a la mano, cada página se convierte en imagen
/// cuando hace falta, y el PDF sale de esta misma composición.
pub struct Composed {
    document: PagedDocument,
}

impl Composed {
    /// Número de páginas: el mismo que tendrá el PDF.
    pub fn page_count(&self) -> usize {
        self.document.pages().len()
    }

    /// Ancho y alto de una página, en puntos (1/72 de pulgada).
    pub fn page_size_pt(&self, index: usize) -> Option<(f64, f64)> {
        let size = self.document.pages().get(index)?.frame.size();
        Some((size.x.to_pt(), size.y.to_pt()))
    }

    /// Una sola página como imagen, a `pixels_per_point` píxeles por punto.
    pub fn render_page(&self, index: usize, pixels_per_point: f64) -> Option<PageImage> {
        let page = self.document.pages().get(index)?;
        let options = typst_render::RenderOptions {
            pixel_per_pt: typst_utils::Scalar::new(pixels_per_point),
            ..Default::default()
        };
        let pixmap = typst_render::render(page, &options);
        // Las páginas son opacas: el RGBA premultiplicado es igual al directo.
        Some(PageImage {
            width: pixmap.width(),
            height: pixmap.height(),
            rgba: pixmap.data().to_vec(),
        })
    }

    /// El PDF de esta misma composición.
    pub fn pdf(&self) -> Result<Vec<u8>, String> {
        typst_pdf::pdf(&self.document, &Default::default())
            .map_err(|e| format!("no se pudo generar el PDF: {e:?}"))
    }
}

/// Compone la memoria de un proyecto una vez, para verla página por página.
pub fn compose_project(project: &Project, result: &ProjectResult) -> Result<Composed, String> {
    compose(project_source(project, result)).map(|document| Composed { document })
}

/// Memoria de cálculo de un proyecto, en PDF.
pub fn project_pdf(project: &Project, result: &ProjectResult) -> Result<Vec<u8>, String> {
    render(project_source(project, result))
}

/// Hoja de un cálculo rápido, en PDF.
pub fn quick_pdf(input: &QuickInput, result: &QuickResult) -> Result<Vec<u8>, String> {
    render(quick_source(input, result))
}

/// Cómo se verificó la capacidad interruptiva, para los datos del proyecto.
fn interrupting_basis(profile: &Profile, study: &ieestudio_project::fault::FaultStudy) -> String {
    let mut text = match &study.source {
        Some(bus) => format!(
            "Verificada con la corriente de falla estimada {} ({}): {:.2} kA en el punto de conexión",
            bus.basis(),
            profile.clause(Rule::AvailableFault),
            bus.total_ka
        ),
        None => format!(
            "Verificada donde hay falla estimada ({})",
            profile.clause(Rule::AvailableFault)
        ),
    };
    text.push_str(". Es una cota superior; un interruptor que no la alcanza queda no concluyente y requiere estudio de cortocircuito");
    if !study.out_of_scope.is_empty() {
        text.push_str(&format!(
            ". Fuera de alcance en {}: falta la corriente de falla de la suministradora o los datos del transformador de la acometida",
            study.out_of_scope.join(", ")
        ));
    }
    text
}

/// Motores que aportan a unas barras: los de su tensión y lo que llega a
/// través de cada transformador.
fn motor_table(out: &mut String, bus: &ieestudio_project::fault::BusFault) {
    let Some(m) = &bus.motors else {
        return;
    };
    let mut rows: Vec<(String, String)> = m
        .motors
        .iter()
        .map(|x| {
            (
                x.label.clone(),
                format!("{:.2} A a plena carga", x.full_load_a),
            )
        })
        .collect();
    rows.extend(m.through.iter().map(|t| {
        (
            format!("Motores detrás del transformador de {}", t.panel),
            format!("{:.1} A en estas barras", t.contribution_a),
        )
    }));
    out.push_str("\n=== Motores que aportan a la falla\n");
    let rows: Vec<(&str, String)> = rows.iter().map(|(a, b)| (a.as_str(), b.clone())).collect();
    data_table(out, &rows);
}

/// «No concluyente» cuando hay interruptores con dato que no alcanzan la
/// falla estimada; «Sin evaluar» cuando solo faltan datos.
fn interrupting_label(group: &ieestudio_project::fault::InterruptingGroup) -> &'static str {
    group.label()
}

/// El resumen sin el «no concluyente» inicial, que ya va como etiqueta.
fn interrupting_detail(summary: &str) -> &str {
    summary.strip_prefix("no concluyente: ").unwrap_or(summary)
}

/// Carga en watts, o «—» si no se conoce (pendiente 19).
fn load_cell(load_w: Option<f64>) -> String {
    load_w.map_or_else(|| "—".to_string(), |w| format!("{w:.0}"))
}
