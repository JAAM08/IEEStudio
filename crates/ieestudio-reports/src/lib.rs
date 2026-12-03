//! Memoria de cálculo en PDF.
//!
//! El documento se escribe como texto Typst a partir del proyecto y de su
//! resultado, y Typst lo compone. Todo el contenido sale del resultado ya
//! calculado: aquí no se calcula nada.

use std::fmt::Write as _;

mod memoria;

pub(crate) use ieestudio_project::plain;

use ieestudio_core::{CircuitKind, System};
use ieestudio_project::quick::{QuickInput, QuickResult};
use ieestudio_project::verdict::Verdict;
use ieestudio_project::{
    insulation_name, material_name, size_label, PanelResult, Project, ProjectInfo, ProjectResult,
    RunResult, Status, Step,
};
use ieestudio_rules::cite_all;
use typst_as_lib::TypstEngine;
use typst_layout::PagedDocument;

static FONTS: [&[u8]; 3] = [
    include_bytes!("../../../assets/fonts/IBMPlexSans-Regular.ttf"),
    include_bytes!("../../../assets/fonts/IBMPlexSans-SemiBold.ttf"),
    include_bytes!("../../../assets/fonts/IBMPlexMono-Regular.ttf"),
];

/// Estilo y funciones del documento.
pub(crate) const PREAMBLE: &str = r##"
#let azul = rgb("#1F497D")
#let cabecera = rgb("#DCE6F1")
#let tinta = rgb("#1b222c")
#let gris = rgb("#5d6877")
#let linea = rgb("#b8c2cf")
#let acento = azul
#let bien = rgb("#1E7B3A")
#let mal = rgb("#B3261E")
#let duda = rgb("#8A6100")

#set document(title: titulo, author: if empresa != "" { empresa } else { "IEEStudio" })
#set page(
  paper: "us-letter",
  margin: (x: 2.2cm, top: 2.6cm, bottom: 2.2cm),
  header: context {
    set text(8pt, fill: gris)
    grid(
      columns: (auto, 1fr, auto),
      column-gutter: 8pt,
      align: horizon,
      if logo != none { image(logo, height: 0.8cm) } else { [] },
      if empresa != "" { text(font: "IBM Plex Sans SmBld", fill: azul, empresa) } else { [] },
      titulo,
    )
    v(-4pt)
    line(length: 100%, stroke: 0.7pt + azul)
  },
  footer: context {
    set text(8pt, fill: gris)
    line(length: 100%, stroke: 0.4pt + linea)
    v(-4pt)
    grid(
      columns: (1fr, auto),
      if pie != "" { pie } else { titulo },
      [Página #counter(page).display() de #counter(page).final().first()],
    )
  },
)
#set text(font: "IBM Plex Sans", size: 9.5pt, fill: tinta, lang: "es")
#set par(leading: 0.6em, justify: true)
// En las tablas el texto va alineado a la izquierda: justificado, una
// columna angosta abre huecos entre palabras.
#show table.cell: set par(justify: false)
#set heading(numbering: "1.1.")
#show heading.where(level: 1): it => block(above: 1.8em, below: 0.9em, width: 100%, {
  text(14pt, font: "IBM Plex Sans SmBld", fill: azul, it)
  v(-6pt)
  line(length: 100%, stroke: 0.8pt + azul)
})
#show heading.where(level: 2): it => block(above: 1.4em, below: 0.7em, text(11pt, font: "IBM Plex Sans SmBld", fill: azul, it))
#show heading.where(level: 3): it => block(above: 1.2em, below: 0.5em, text(10pt, font: "IBM Plex Sans SmBld", it))
#show outline.entry.where(level: 1): it => { v(4pt); strong(it) }

#let mono(t) = text(font: "IBM Plex Mono", size: 8.5pt, t)
#let estado(e) = {
  let color = if e == "Cumple" { bien } else if e == "No cumple" { mal } else { duda }
  text(fill: color, font: "IBM Plex Sans SmBld", e)
}
#let rotulo(t) = text(7.5pt, font: "IBM Plex Sans SmBld", t)
#let referencia(t) = text(7.5pt, fill: gris, style: "italic", t)

#let datos(..pares) = table(
  columns: (5.6cm, 1fr),
  stroke: 0.5pt + linea,
  fill: (x, y) => if x == 0 { cabecera },
  inset: (x: 5pt, y: 4.5pt),
  ..pares.pos().enumerate().map(((i, c)) => if calc.even(i) { text(font: "IBM Plex Sans SmBld", c) } else { c })
)

#let criterio(nombre, texto) = block(above: 0.6em, below: 0.6em, grid(
  columns: (3.4cm, 1fr), column-gutter: 8pt,
  text(font: "IBM Plex Sans SmBld", fill: azul, nombre), texto,
))

#let paso(n, nombre, formula, sustitucion, nota, ref) = block(
  breakable: false,
  width: 100%,
  inset: (left: 0pt, y: 3pt),
  grid(
    columns: (0.7cm, 1fr),
    text(10.5pt, font: "IBM Plex Sans SmBld", fill: azul, str(n)),
    {
      text(font: "IBM Plex Sans SmBld", nombre)
      if formula != none { linebreak(); text(fill: gris, mono(formula)) }
      linebreak()
      mono(sustitucion)
      if nota != none { linebreak(); text(8.5pt, fill: gris, nota) }
      if ref != none { linebreak(); referencia(ref) }
    },
  ),
)

#let cuadro(..filas) = {
  set text(7.5pt)
  table(
    columns: (auto, 1fr, auto, auto, auto, auto, auto, auto, auto, auto, auto, auto),
    align: (x, y) => if x in (2, 3, 4, 9, 10) { right } else { left },
    stroke: 0.5pt + linea,
    fill: (x, y) => if y == 0 { cabecera },
    inset: (x: 3.5pt, y: 4pt),
    table.header(
      ..("ID", "Descripción", "Carga W", "I A", "L m", "Calibre", "Tierra", "Tubo", "ITM", "e %", "Σe %", "Estado").map(rotulo),
    ),
    ..filas.pos(),
  )
}
"##;

/// Texto como cadena de Typst, con comillas y diagonales invertidas escapadas.
pub(crate) fn q(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

fn opt(text: &Option<String>) -> String {
    text.as_deref().map_or("none".to_string(), q)
}

/// `220/127 V, 3F-4H, trifásico en estrella`. La topología es la declarada
/// (decisión 0030); sin ella, lo dice.
pub(crate) fn system_label(system: &System) -> String {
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

pub(crate) fn capitalize(text: &str) -> String {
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

pub(crate) fn today() -> String {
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
    out.push_str("#let empresa = \"\"\n#let pie = \"\"\n#let logo = none\n");
    out.push_str(PREAMBLE);
}

pub(crate) fn data_table(out: &mut String, rows: &[(&str, String)]) {
    out.push_str("#datos(\n");
    for (name, value) in rows {
        let _ = writeln!(out, "  {}, {},", q(name), q(value));
    }
    out.push_str(")\n");
}

pub(crate) fn steps(out: &mut String, steps: &[Step]) {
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
pub(crate) fn signatures(out: &mut String, info: Option<&ProjectInfo>) {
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
pub(crate) fn issue_heading(kind: ieestudio_project::fault::IssueKind) -> &'static str {
    match kind {
        ieestudio_project::fault::IssueKind::Invalid => "Dato inválido, sin falla estimada",
        _ => "Sin falla estimada",
    }
}

/// Cálculo, verificación normativa y aprobación profesional, en tres filas.
pub(crate) fn verdict_table(out: &mut String, verdict: &Verdict, code: &str) {
    out.push_str("#table(columns: (4.2cm, 3.4cm, 1fr), column-gutter: 6pt, stroke: (x, y) => (bottom: 0.5pt + linea), inset: (x: 0pt, y: 5pt), align: left,\n");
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
pub(crate) fn demand_table(out: &mut String, panel: &ieestudio_project::PanelResult) {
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

pub(crate) fn schedule_row(out: &mut String, id: &str, item: &RunResult) {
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

pub(crate) fn panel_runs(panel: &PanelResult) -> impl Iterator<Item = (String, &RunResult)> {
    std::iter::once(("ALIM".to_string(), &panel.feeder))
        .chain(panel.secondary.iter().map(|s| ("SEC".to_string(), s)))
        .chain(panel.circuits.iter().map(|c| (c.id.clone(), c)))
}

/// Texto Typst de la memoria de cálculo de un proyecto (decisión 0041).
pub fn project_source(project: &Project, result: &ProjectResult) -> String {
    memoria::project_source(project, result).0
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
        format!("{} A, dada como corriente", input.current_a)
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
    compose_with(source, &[])
}

/// Compone con archivos binarios que el texto pide por su nombre: el logo y
/// las imágenes de la memoria.
fn compose_with(source: String, files: &[(String, Vec<u8>)]) -> Result<PagedDocument, String> {
    let engine = TypstEngine::builder()
        .main_file(source)
        .fonts(FONTS)
        .with_static_file_resolver(
            files
                .iter()
                .map(|(name, bytes)| (name.as_str(), bytes.clone())),
        )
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
    let (source, files) = memoria::project_source(project, result);
    compose_with(source, &files).map(|document| Composed { document })
}

/// Memoria de cálculo de un proyecto, en PDF.
pub fn project_pdf(project: &Project, result: &ProjectResult) -> Result<Vec<u8>, String> {
    compose_project(project, result)?.pdf()
}

/// Hoja de un cálculo rápido, en PDF.
pub fn quick_pdf(input: &QuickInput, result: &QuickResult) -> Result<Vec<u8>, String> {
    render(quick_source(input, result))
}

/// Motores que aportan a unas barras: los de su tensión y lo que llega a
/// través de cada transformador.
pub(crate) fn motor_table(out: &mut String, bus: &ieestudio_project::fault::BusFault) {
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
pub(crate) fn interrupting_label(
    group: &ieestudio_project::fault::InterruptingGroup,
) -> &'static str {
    group.label()
}

/// El resumen sin el «no concluyente» inicial, que ya va como etiqueta.
pub(crate) fn interrupting_detail(summary: &str) -> &str {
    summary.strip_prefix("no concluyente: ").unwrap_or(summary)
}

/// Carga en watts, o «—» si no se conoce (pendiente 19).
fn load_cell(load_w: Option<f64>) -> String {
    load_w.map_or_else(|| "—".to_string(), |w| format!("{w:.0}"))
}
