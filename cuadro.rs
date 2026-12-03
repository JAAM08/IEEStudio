//! Cuadro de cargas en el formato de entrega (decisión 0042): el de la memoria
//! de la Casa del Jubilado, Silao.
//!
//! Una hoja «RESUMEN» con la carga instalada por tipo, la demanda del
//! artículo 220, los alimentadores y la ruta crítica de caída de tensión, y
//! una hoja por tablero («TAB id») con su catálogo de cargas (piezas por
//! circuito y potencia unitaria), los tableros derivados, la potencia total y
//! por fase, tensión, corrientes, interruptor, factor de corrección,
//! conductores en mm², longitud, temperatura de terminales, caída de tensión
//! y tubo; al final el alimentador del tablero, el desbalance entre fases y
//! las notas.
//!
//! Los valores son los que calculó IEEStudio: el libro es un entregable, no
//! una hoja de cálculo paralela que pueda contradecir a la memoria.

use std::collections::BTreeMap;

use ieestudio_core::CircuitKind;
use ieestudio_project::connection::{bars_kind, bus_system, feeder_system, kind_phrase};
use ieestudio_project::positions::panel_positions;
use ieestudio_project::{
    size_label, LoadKind, Panel, PanelResult, Project, ProjectResult, Run, RunResult,
};
use ieestudio_rules::{Profile, Rule};
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook, Worksheet, XlsxError};

const NAVY: u32 = 0x1F3864;
const HEAD: u32 = 0xD9E1F2;
const TOTAL: u32 = 0xD9D9D9;
const LABEL: u32 = 0xF2F2F2;
const GRID: u32 = 0x7F7F7F;
const MUTED: u32 = 0x595959;

/// Nombre de la hoja de resumen.
pub const SUMMARY_SHEET: &str = "RESUMEN";

fn font(size: f64) -> Format {
    Format::new().set_font_name("Arial").set_font_size(size)
}

fn boxed(size: f64) -> Format {
    font(size)
        .set_border(FormatBorder::Thin)
        .set_border_color(Color::RGB(GRID))
        .set_align(FormatAlign::VerticalCenter)
        .set_text_wrap()
}

struct Styles {
    title: Format,
    subtitle: Format,
    label: Format,
    value: Format,
    /// Encabezado de grupo: azul marino con letra blanca.
    group: Format,
    /// Encabezado de columna: azul claro.
    head: Format,
    unit: Format,
    left: Format,
    center: Format,
    int: Format,
    dec: Format,
    pieces: Format,
    total_left: Format,
    total_center: Format,
    total_int: Format,
    total_dec: Format,
    bold: Format,
    percent: Format,
    note: Format,
    note_title: Format,
    section: Format,
    section_center: Format,
    summary_left: Format,
    summary_center: Format,
    summary_int: Format,
    summary_dec: Format,
    summary_total_left: Format,
    summary_total_center: Format,
    summary_total_int: Format,
    summary_total_dec: Format,
}

impl Styles {
    fn new() -> Styles {
        let center = boxed(9.0).set_align(FormatAlign::Center);
        let left = boxed(9.0).set_align(FormatAlign::Left).set_indent(1);
        let gray = |f: Format| f.set_bold().set_background_color(Color::RGB(TOTAL));
        let header = boxed(8.5).set_align(FormatAlign::Center).set_bold();
        Styles {
            title: font(13.0)
                .set_bold()
                .set_font_color(Color::RGB(NAVY))
                .set_align(FormatAlign::Left)
                .set_align(FormatAlign::VerticalCenter),
            subtitle: font(8.0)
                .set_italic()
                .set_font_color(Color::RGB(MUTED))
                .set_align(FormatAlign::Left)
                .set_align(FormatAlign::VerticalCenter)
                .set_text_wrap(),
            label: left
                .clone()
                .set_bold()
                .set_background_color(Color::RGB(LABEL)),
            value: left.clone(),
            group: header
                .clone()
                .set_font_color(Color::White)
                .set_background_color(Color::RGB(NAVY)),
            head: header.clone().set_background_color(Color::RGB(HEAD)),
            unit: header
                .set_background_color(Color::RGB(HEAD))
                .set_num_format("#,##0 \"W\""),
            int: center.clone().set_num_format("#,##0"),
            dec: center.clone().set_num_format("0.00"),
            pieces: center.clone().set_num_format("0;-0;;@"),
            total_left: gray(left.clone()),
            total_center: gray(center.clone()),
            total_int: gray(center.clone().set_num_format("#,##0")),
            total_dec: gray(center.clone().set_num_format("0.00")),
            bold: font(9.0).set_bold().set_align(FormatAlign::VerticalCenter),
            percent: font(9.0)
                .set_bold()
                .set_align(FormatAlign::Center)
                .set_num_format("0.0%"),
            note: font(8.0),
            note_title: font(8.0).set_bold(),
            section: boxed(9.0)
                .set_bold()
                .set_font_color(Color::White)
                .set_background_color(Color::RGB(NAVY))
                .set_align(FormatAlign::Left)
                .set_indent(1),
            section_center: boxed(9.0)
                .set_bold()
                .set_font_color(Color::White)
                .set_background_color(Color::RGB(NAVY))
                .set_align(FormatAlign::Center),
            summary_left: left.clone(),
            summary_center: center.clone(),
            summary_int: center.clone().set_num_format("#,##0"),
            summary_dec: center.clone().set_num_format("0.00"),
            summary_total_left: gray(left.clone()),
            summary_total_center: gray(center.clone()),
            summary_total_int: gray(center.clone().set_num_format("#,##0")),
            summary_total_dec: gray(center.clone().set_num_format("0.00")),
            left,
            center,
        }
    }
}

/// Nombre de hoja válido en Excel: sin `[]:*?/\` y de 31 caracteres o menos.
fn sheet_name(panel: &Panel, used: &mut Vec<String>) -> String {
    let clean: String = format!("TAB {}", panel.id)
        .chars()
        .map(|c| if "[]:*?/\\".contains(c) { '-' } else { c })
        .take(28)
        .collect();
    let mut name = clean.clone();
    let mut k = 2;
    while used.iter().any(|u| u.eq_ignore_ascii_case(&name)) {
        name = format!("{clean} {k}");
        k += 1;
    }
    used.push(name.clone());
    name
}

fn poles(kind: CircuitKind) -> usize {
    match kind {
        CircuitKind::LineToNeutral => 1,
        CircuitKind::LineToLine => 2,
        CircuitKind::ThreePhase => 3,
    }
}

/// Cláusulas de unas reglas, de `references.csv`: «220-12, Tabla 220-12;
/// 220-42, Tabla 220-42». Ningún artículo se escribe en el código.
fn clauses(rules: &[Rule]) -> String {
    let profile = Profile::nom_001_sede_2012();
    let mut out: Vec<String> = Vec::new();
    for rule in rules {
        if let Some(clause) = profile.reference(*rule).clause {
            if !out.contains(&clause) {
                out.push(clause);
            }
        }
    }
    out.join("; ")
}

/// Sección del calibre en mm² (de las propiedades de los conductores): la
/// del cuadro de entrega.
fn area_mm2(size: &ieestudio_core::Size) -> Option<f64> {
    Profile::nom_001_sede_2012()
        .conductor(size)
        .ok()
        .map(|c| c.area_mm2)
}

/// Escribe la hoja de resumen y una hoja por tablero.
pub(crate) fn write(
    book: &mut Workbook,
    project: &Project,
    result: &ProjectResult,
) -> Result<(), XlsxError> {
    let styles = Styles::new();
    let sheet = book.add_worksheet();
    sheet.set_name(SUMMARY_SHEET)?;
    summary(sheet, project, result, &styles)?;
    let mut used = vec![SUMMARY_SHEET.to_string()];
    for (index, panel) in project.panels.iter().enumerate() {
        let Some(panel_result) = result.panels.iter().find(|p| p.id == panel.id) else {
            continue;
        };
        let name = sheet_name(panel, &mut used);
        let sheet = book.add_worksheet();
        sheet.set_name(&name)?;
        board(sheet, project, result, index, panel_result, &styles)?;
    }
    Ok(())
}

fn project_line(project: &Project) -> String {
    let info = &project.info;
    let mut parts = vec![project.name.trim().to_string()];
    if !info.location.trim().is_empty() {
        parts.push(info.location.trim().to_string());
    }
    if !info.client.trim().is_empty() {
        parts.push(format!("Propietario: {}", info.client.trim()));
    }
    let by = if info.company.trim().is_empty() {
        info.prepared_by.trim()
    } else {
        info.company.trim()
    };
    if !by.is_empty() {
        parts.push(format!("Elaboró: {by}"));
    }
    parts.push(format!(
        "Sistema {}, 60 Hz",
        project.source.system.voltages_label()
    ));
    parts.retain(|p| !p.is_empty());
    parts.join(" · ")
}

/// Columnas de una hoja de tablero, en el orden del cuadro de entrega.
#[derive(Clone, Copy)]
struct Cols {
    /// Primera columna de cargas (catálogo y después tableros derivados).
    loads: u16,
    catalog: usize,
    children: usize,
    total: u16,
    /// Columnas de fase: 1 en un tablero de una fase («Fase»), 2 o 3.
    phases: usize,
    voltage: u16,
    nominal: u16,
    corrected: u16,
    breaker: u16,
    factor: u16,
    phase: u16,
    neutral: u16,
    ground: u16,
    length: u16,
    terminal: u16,
    drop: u16,
    conduit: u16,
}

impl Cols {
    fn new(catalog: usize, children: usize, phases: usize) -> Cols {
        let loads = 2u16;
        let total = loads + (catalog + children) as u16;
        let voltage = total + 1 + phases as u16;
        Cols {
            loads,
            catalog,
            children,
            total,
            phases,
            voltage,
            nominal: voltage + 1,
            corrected: voltage + 2,
            breaker: voltage + 3,
            factor: voltage + 4,
            phase: voltage + 5,
            neutral: voltage + 6,
            ground: voltage + 7,
            length: voltage + 8,
            terminal: voltage + 9,
            drop: voltage + 10,
            conduit: voltage + 11,
        }
    }

    fn last(&self) -> u16 {
        self.conduit
    }
}

/// Una fila del cuadro: un circuito o el alimentador de un tablero derivado.
struct Row<'a> {
    position: String,
    name: String,
    /// Piezas por columna de carga (catálogo y tableros derivados).
    pieces: Vec<u32>,
    load_w: Option<f64>,
    phase_w: Option<[f64; 3]>,
    voltage: Option<f64>,
    item: &'a RunResult,
    has_neutral: bool,
}

fn board(
    sheet: &mut Worksheet,
    project: &Project,
    result: &ProjectResult,
    index: usize,
    panel_result: &PanelResult,
    s: &Styles,
) -> Result<(), XlsxError> {
    let panel = &project.panels[index];
    let bus = bus_system(project, index);
    let phase_count = bars_kind(project, index)
        .map(poles)
        .unwrap_or_else(|_| poles(panel.kind));
    let children: Vec<(usize, &Panel, &PanelResult)> = project
        .panels
        .iter()
        .enumerate()
        .filter(|(_, p)| p.parent.as_deref() == Some(panel.id.as_str()))
        .filter_map(|(k, p)| {
            result
                .panels
                .iter()
                .find(|r| r.id == p.id)
                .map(|r| (k, p, r))
        })
        .collect();
    let cols = Cols::new(panel.catalog.len(), children.len(), phase_count);
    let last = cols.last();
    sheet.set_screen_gridlines(false);

    // ---- título y datos del tablero
    sheet.merge_range(
        0,
        0,
        0,
        last,
        &format!("CUADRO DE CARGAS — {}", board_title(&panel.name)),
        &s.title,
    )?;
    sheet.set_row_height(0, 22)?;
    // El renglón del proyecto se acomoda en dos si no cabe a lo ancho.
    let line = project_line(project);
    let width_chars = 7.0
        + 24.0
        + 12.5 * (cols.catalog + cols.children) as f64
        + 9.5 * (1 + cols.phases) as f64
        + 117.5;
    let lines = (line.chars().count() as f64 / (width_chars * 1.25))
        .ceil()
        .max(1.0);
    sheet.merge_range(1, 0, 1, last, &line, &s.subtitle)?;
    sheet.set_row_height(1, 12.0 * lines)?;
    let feeder = &panel_result.feeder;
    let from = match &panel.parent {
        Some(parent) => {
            let name = project
                .panels
                .iter()
                .find(|p| &p.id == parent)
                .map_or(parent.as_str(), |p| p.name.as_str());
            format!("Desde {}", board_phrase(name))
        }
        None => "Desde la acometida".to_string(),
    };
    let feed = match &feeder.run {
        Some(run) => format!("{from}, ITM {}x{:.0} A", run.poles, run.breaker_a),
        None => from,
    };
    let model = [panel.board.brand.trim(), panel.board.model.trim()]
        .iter()
        .filter(|t| !t.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(" ");
    let bars = panel
        .board
        .bus_a
        .map_or("—".to_string(), |a| format!("{a:.0} A"));
    let load = format!(
        "{} W instalados, {} W demandados",
        thousands(panel_result.connected_w),
        thousands(panel_result.demanded_w)
    );
    let info = [
        (
            ("Tablero", panel.name.clone()),
            (
                "Sistema",
                format!(
                    "{}, {}, 60 Hz",
                    bus.voltages_label(),
                    kind_phrase(panel.kind)
                ),
            ),
        ),
        (
            ("Barras", bars),
            (
                "Marca y modelo",
                if model.is_empty() {
                    "—".to_string()
                } else {
                    model
                },
            ),
        ),
        (("Carga", load), ("Alimentación", feed)),
    ];
    // Como el cuadro de entrega: etiqueta en dos columnas, su valor hasta la
    // mitad, la segunda etiqueta en tres columnas y su valor hasta el final.
    let half = (last / 2).max(4);
    for (k, ((l1, v1), (l2, v2))) in info.iter().enumerate() {
        let r = 3 + k as u32;
        sheet.merge_range(r, 0, r, 1, l1, &s.label)?;
        sheet.merge_range(r, 2, r, half - 1, v1, &s.value)?;
        sheet.merge_range(r, half, r, half + 2, l2, &s.label)?;
        sheet.merge_range(r, half + 3, r, last, v2, &s.value)?;
        sheet.set_row_height(r, 16)?;
    }

    // ---- encabezados (tres renglones)
    let h0 = 7u32;
    header(sheet, &cols, panel, &children, h0, s)?;

    // ---- filas
    let (circuit_positions, subpanel_positions) = panel_positions(project, index);
    let width = panel.catalog.len() + children.len();
    let mut rows: Vec<Row> = Vec::new();
    for (k, circuit) in panel.circuits.iter().enumerate() {
        let Some(item) = panel_result.circuits.get(k) else {
            continue;
        };
        let mut pieces: Vec<u32> = panel
            .catalog
            .iter()
            .map(|i| Panel::pieces_of(circuit, &i.name))
            .collect();
        pieces.resize(width, 0);
        let phase_w = item.load_w.and_then(|w| {
            let n = poles(circuit.kind);
            (circuit.phases.len() == n).then(|| {
                let mut out = [0.0; 3];
                for p in &circuit.phases {
                    out[*p as usize] += w / n as f64;
                }
                out
            })
        });
        rows.push(Row {
            position: circuit_positions
                .get(k)
                .cloned()
                .unwrap_or_else(|| circuit.id.clone()),
            name: circuit.name.clone(),
            pieces,
            load_w: item.load_w,
            phase_w,
            voltage: circuit.kind.reference_voltage(&bus).ok(),
            item,
            has_neutral: circuit.has_neutral || circuit.kind == CircuitKind::LineToNeutral,
        });
    }
    for (j, (child_index, child, child_result)) in children.iter().enumerate() {
        let mut pieces = vec![0; width];
        pieces[panel.catalog.len() + j] = 1;
        let va: f64 = child_result.phase_va.iter().sum();
        let phase_w = (va > 0.0).then(|| {
            child_result
                .phase_va
                .map(|v| child_result.connected_w * v / va)
        });
        rows.push(Row {
            position: subpanel_positions
                .get(j)
                .cloned()
                .unwrap_or_else(|| child.id.clone()),
            name: board_title_case(&child.name),
            pieces,
            load_w: Some(child_result.connected_w),
            phase_w,
            voltage: child
                .kind
                .reference_voltage(&feeder_system(project, *child_index))
                .ok(),
            item: &child_result.feeder,
            has_neutral: child.feeder.has_neutral,
        });
    }
    let r0 = h0 + 3;
    let mut r = r0;
    for row in &rows {
        write_row(sheet, &cols, r, row, s, false)?;
        sheet.set_row_height(r, 15)?;
        r += 1;
    }

    // ---- total del tablero y su alimentador
    let mut totals = Row {
        position: String::new(),
        name: "TOTAL DEL TABLERO / ALIMENTADOR".to_string(),
        pieces: (0..width)
            .map(|j| rows.iter().map(|row| row.pieces[j]).sum())
            .collect(),
        load_w: Some(panel_result.connected_w),
        phase_w: None,
        voltage: panel
            .kind
            .reference_voltage(&feeder_system(project, index))
            .ok(),
        item: feeder,
        has_neutral: panel.feeder.has_neutral,
    };
    if rows.iter().all(|row| row.phase_w.is_some()) {
        let mut sum = [0.0; 3];
        for row in &rows {
            for (k, w) in row.phase_w.unwrap_or_default().iter().enumerate() {
                sum[k] += w;
            }
        }
        totals.phase_w = Some(sum);
    }
    write_row(sheet, &cols, r, &totals, s, true)?;
    sheet.set_row_height(r, 18)?;
    let mut next = r + 1;
    if cols.phases > 1 {
        if let Some(imbalance) = panel_result.imbalance_percent {
            sheet.merge_range(next, 0, next, 1, "Desbalanceo entre fases:", &s.bold)?;
            sheet.write_number_with_format(next, 2, imbalance / 100.0, &s.percent)?;
            next += 1;
        }
    }

    // ---- notas
    next += 1;
    let mut notes = vec![
        format!(
            "In = W / (V × FP). Ic = Id / F.C.: corriente de diseño entre el factor de corrección de la ampacidad (NOM-001-SEDE-2012: {}).",
            clauses(&[
                Rule::DesignCurrent,
                Rule::MotorBranchConductor,
                Rule::TemperatureCorrection,
                Rule::Bundling
            ])
        ),
        format!(
            "Conductores de cobre en mm² ({}); ampacidad con la temperatura de terminales indicada ({}).",
            clauses(&[Rule::ConductorProperties]),
            clauses(&[Rule::Terminals])
        ),
        format!(
            "e (%): caída de tensión del tramo con la resistencia y reactancia del {}. La caída acumulada desde la fuente está en la hoja RESUMEN y en la memoria de cálculo.",
            clauses(&[Rule::Impedance])
        ),
        format!(
            "El alimentador se calcula con la carga demandada de {} W ({}); la columna «Total» es la carga instalada.",
            thousands(panel_result.demanded_w),
            clauses(&[Rule::FeederLoad])
        ),
    ];
    if panel.transformer.is_some() {
        notes.push(
            "El tablero se alimenta por un transformador: la fila del alimentador es su primario."
                .to_string(),
        );
    }
    sheet.write_string_with_format(next, 0, "NOTAS", &s.note_title)?;
    for (k, note) in notes.iter().enumerate() {
        sheet.write_string_with_format(
            next + 1 + k as u32,
            0,
            format!("{}. {note}", k + 1),
            &s.note,
        )?;
    }

    // ---- anchos e impresión, como el cuadro de entrega
    sheet.set_column_width(0, 7)?;
    sheet.set_column_width(1, 24)?;
    for j in 0..(cols.catalog + cols.children) as u16 {
        sheet.set_column_width(cols.loads + j, 12.5)?;
    }
    sheet.set_column_width(cols.total, 9.5)?;
    for k in 0..cols.phases as u16 {
        sheet.set_column_width(cols.total + 1 + k, 9.5)?;
    }
    for (c, w) in [
        (cols.voltage, 8.0),
        (cols.nominal, 9.0),
        (cols.corrected, 9.5),
        (cols.breaker, 10.0),
        (cols.factor, 9.5),
        (cols.phase, 7.5),
        (cols.neutral, 7.5),
        (cols.ground, 7.5),
        (cols.length, 9.0),
        (cols.terminal, 8.0),
        (cols.drop, 7.5),
        (cols.conduit, 8.5),
    ] {
        sheet.set_column_width(c, w)?;
    }
    sheet.set_freeze_panes(r0, 2)?;
    sheet.set_repeat_rows(h0, h0 + 2)?;
    sheet.set_landscape();
    sheet.set_paper_size(1);
    sheet.set_print_fit_to_pages(1, 0);
    sheet.set_print_center_horizontally(true);
    sheet.set_margins(0.4, 0.4, 0.75, 0.75, 0.3, 0.3);
    Ok(())
}

fn header(
    sheet: &mut Worksheet,
    cols: &Cols,
    panel: &Panel,
    children: &[(usize, &Panel, &PanelResult)],
    h0: u32,
    s: &Styles,
) -> Result<(), XlsxError> {
    // Fondo y bordes de los tres renglones antes de combinar.
    for r in h0..h0 + 3 {
        for c in 0..=cols.last() {
            sheet.write_blank(r, c, &s.head)?;
        }
    }
    let span = |sheet: &mut Worksheet, c1: u16, c2: u16, text: &str, f: &Format| {
        if c1 == c2 {
            sheet.write_string_with_format(h0, c1, text, f).map(|_| ())
        } else {
            sheet.merge_range(h0, c1, h0, c2, text, f).map(|_| ())
        }
    };
    let tall = |sheet: &mut Worksheet, c: u16, text: &str, f: &Format| {
        sheet.merge_range(h0, c, h0 + 2, c, text, f).map(|_| ())
    };
    let sub = |sheet: &mut Worksheet, c: u16, text: &str| {
        sheet
            .merge_range(h0 + 1, c, h0 + 2, c, text, &s.head)
            .map(|_| ())
    };
    tall(sheet, 0, "Circ.", &s.head)?;
    tall(sheet, 1, "Descripción", &s.head)?;
    if cols.catalog > 0 {
        let end = cols.loads + cols.catalog as u16 - 1;
        span(sheet, cols.loads, end, "CARGAS (PIEZAS)", &s.group)?;
        for (j, item) in panel.catalog.iter().enumerate() {
            let c = cols.loads + j as u16;
            sheet.write_string_with_format(h0 + 1, c, &item.name, &s.head)?;
            sheet.write_number_with_format(h0 + 2, c, item.watts, &s.unit)?;
        }
    }
    if cols.children > 0 {
        let first = cols.loads + cols.catalog as u16;
        let end = first + cols.children as u16 - 1;
        span(sheet, first, end, "TABLEROS DERIVADOS", &s.group)?;
        for (j, (_, child, child_result)) in children.iter().enumerate() {
            let c = first + j as u16;
            sheet.write_string_with_format(h0 + 1, c, board_title_case(&child.name), &s.head)?;
            sheet.write_number_with_format(h0 + 2, c, child_result.connected_w.round(), &s.unit)?;
        }
    }
    let power_end = cols.total + cols.phases as u16;
    span(sheet, cols.total, power_end, "POTENCIA (W)", &s.group)?;
    sub(sheet, cols.total, "Total")?;
    if cols.phases == 1 {
        sub(sheet, cols.total + 1, "Fase")?;
    } else {
        for k in 0..cols.phases {
            sub(
                sheet,
                cols.total + 1 + k as u16,
                ["Fase A", "Fase B", "Fase C"][k],
            )?;
        }
    }
    tall(sheet, cols.voltage, "Tensión\n(V)", &s.group)?;
    span(
        sheet,
        cols.nominal,
        cols.corrected,
        "CORRIENTE (A)",
        &s.group,
    )?;
    sub(sheet, cols.nominal, "Nominal\nIn")?;
    sub(sheet, cols.corrected, "Corregida\nIc")?;
    tall(sheet, cols.breaker, "ITM\n(polos × A)", &s.group)?;
    tall(sheet, cols.factor, "Factor de\ncorrección", &s.group)?;
    span(
        sheet,
        cols.phase,
        cols.ground,
        "CONDUCTORES Cu (mm²)",
        &s.group,
    )?;
    sub(sheet, cols.phase, "Fase")?;
    sub(sheet, cols.neutral, "Neutro")?;
    sub(sheet, cols.ground, "Tierra")?;
    tall(sheet, cols.length, "Longitud\n(m)", &s.group)?;
    span(
        sheet,
        cols.terminal,
        cols.drop,
        "CAÍDA DE TENSIÓN",
        &s.group,
    )?;
    sub(sheet, cols.terminal, "T. term.\n(°C)")?;
    sub(sheet, cols.drop, "e\n(%)")?;
    tall(sheet, cols.conduit, "Tubo\n(mm)", &s.group)?;
    sheet.set_row_height(h0, 18)?;
    sheet.set_row_height(h0 + 1, 42)?;
    sheet.set_row_height(h0 + 2, 15)?;
    Ok(())
}

fn write_row(
    sheet: &mut Worksheet,
    cols: &Cols,
    r: u32,
    row: &Row,
    s: &Styles,
    total: bool,
) -> Result<(), XlsxError> {
    let (left, center, int, dec, pieces) = if total {
        (
            &s.total_left,
            &s.total_center,
            &s.total_int,
            &s.total_dec,
            &s.total_int,
        )
    } else {
        (&s.left, &s.center, &s.int, &s.dec, &s.pieces)
    };
    if total {
        sheet.merge_range(r, 0, r, 1, &row.name, left)?;
    } else {
        sheet.write_string_with_format(r, 0, &row.position, center)?;
        sheet.write_string_with_format(r, 1, &row.name, left)?;
    }
    for (j, n) in row.pieces.iter().enumerate() {
        let c = cols.loads + j as u16;
        if *n > 0 || total {
            sheet.write_number_with_format(r, c, f64::from(*n), pieces)?;
        } else {
            sheet.write_blank(r, c, pieces)?;
        }
    }
    let num = |sheet: &mut Worksheet, c: u16, v: Option<f64>, f: &Format| match v {
        Some(v) => sheet.write_number_with_format(r, c, v, f).map(|_| ()),
        None => sheet
            .write_string_with_format(r, c, "—", center)
            .map(|_| ()),
    };
    let txt = |sheet: &mut Worksheet, c: u16, v: &str| {
        sheet.write_string_with_format(r, c, v, center).map(|_| ())
    };
    num(sheet, cols.total, row.load_w.map(f64::round), int)?;
    if cols.phases == 1 {
        num(sheet, cols.total + 1, row.load_w.map(f64::round), int)?;
    } else {
        for k in 0..cols.phases {
            let c = cols.total + 1 + k as u16;
            match row.phase_w {
                Some(w) if w[k] > 0.0 => {
                    sheet.write_number_with_format(r, c, w[k].round(), int)?;
                }
                Some(_) => {
                    sheet.write_blank(r, c, int)?;
                }
                None => txt(sheet, c, "—")?,
            }
        }
    }
    num(sheet, cols.voltage, row.voltage, int)?;
    match &row.item.run {
        Some(run) => {
            num(sheet, cols.nominal, Some(run.nominal_a), dec)?;
            let factor = if run.correction_factor > 0.0 {
                run.correction_factor
            } else {
                1.0
            };
            num(sheet, cols.corrected, Some(run.design_a / factor), dec)?;
            txt(
                sheet,
                cols.breaker,
                &format!("{}x{:.0}", run.poles, run.breaker_a),
            )?;
            num(sheet, cols.factor, Some(factor), dec)?;
            conductor(sheet, r, cols.phase, run, &run.size, center, dec)?;
            if row.has_neutral {
                conductor(sheet, r, cols.neutral, run, &run.size, center, dec)?;
            } else {
                txt(sheet, cols.neutral, "—")?;
            }
            match area_mm2(&run.grounding_size) {
                Some(a) => num(sheet, cols.ground, Some(a), dec)?,
                None => txt(sheet, cols.ground, &size_label(&run.grounding_size))?,
            }
            num(sheet, cols.length, Some(run.length_m), dec)?;
            num(sheet, cols.terminal, Some(run.terminal_c), int)?;
            num(sheet, cols.drop, Some(run.drop_percent), dec)?;
            match &run.conduit {
                Some(c) if c.count > 1 => txt(
                    sheet,
                    cols.conduit,
                    &format!("{}×{}", c.count, c.metric_designator),
                )?,
                Some(c) => num(
                    sheet,
                    cols.conduit,
                    Some(f64::from(c.metric_designator)),
                    int,
                )?,
                None => txt(sheet, cols.conduit, "—")?,
            }
        }
        None => {
            for c in cols.nominal..=cols.conduit {
                txt(sheet, c, "—")?;
            }
        }
    }
    Ok(())
}

/// Calibre en mm²; con conductores en paralelo, «2×67.43».
fn conductor(
    sheet: &mut Worksheet,
    r: u32,
    c: u16,
    run: &Run,
    size: &ieestudio_core::Size,
    center: &Format,
    dec: &Format,
) -> Result<(), XlsxError> {
    match (area_mm2(size), run.conductors_per_phase) {
        (Some(a), 1) => sheet.write_number_with_format(r, c, a, dec)?,
        (Some(a), n) => sheet.write_string_with_format(r, c, format!("{n}×{a:.2}"), center)?,
        (None, _) => sheet.write_string_with_format(r, c, size_label(size), center)?,
    };
    Ok(())
}

fn thousands(w: f64) -> String {
    let n = w.round() as i64;
    let digits = n.abs().to_string();
    let mut out = String::new();
    for (k, ch) in digits.chars().enumerate() {
        if k > 0 && (digits.len() - k).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

/// Carga instalada por tipo en todo el proyecto: la de cada pieza del
/// catálogo con su tipo y, sin piezas, la del circuito con el suyo.
pub fn installed_by_kind(project: &Project, result: &ProjectResult) -> Vec<(LoadKind, f64)> {
    let mut by: BTreeMap<u8, (LoadKind, f64)> = BTreeMap::new();
    let mut add = |kind: LoadKind, w: f64| {
        by.entry(kind as u8).or_insert((kind, 0.0)).1 += w;
    };
    for panel in &project.panels {
        let Some(pr) = result.panels.iter().find(|p| p.id == panel.id) else {
            continue;
        };
        for (k, circuit) in panel.circuits.iter().enumerate() {
            let catalog = panel.catalog_power(circuit);
            if catalog.is_none() {
                if let Some(w) = pr.circuits.get(k).and_then(|c| c.load_w) {
                    add(circuit.load.kind, w);
                }
                continue;
            }
            for p in &circuit.pieces {
                if let Some(item) = panel.catalog.iter().find(|i| i.name == p.item) {
                    add(item.kind, item.watts * f64::from(p.count));
                }
            }
        }
    }
    by.into_values().filter(|(_, w)| *w > 0.0).collect()
}

/// Criterio de cada tipo de carga: sus cláusulas de `references.csv` y qué
/// hacen, en palabras propias.
fn kind_rule(kind: LoadKind) -> String {
    let (rules, what): (&[Rule], &str) = match kind {
        LoadKind::Lighting => (
            &[Rule::LightingLoad, Rule::LightingDemand],
            "carga mínima por área y factores de demanda",
        ),
        LoadKind::Receptacles => (
            &[Rule::ReceptacleOutletLoad, Rule::ReceptacleDemand],
            "carga por salida y factores de demanda",
        ),
        LoadKind::Appliance => (
            &[Rule::ApplianceDemand],
            "factor de demanda de aparatos fijos",
        ),
        LoadKind::KitchenEquipment => (
            &[Rule::KitchenDemand],
            "factor de demanda del equipo de cocina",
        ),
        LoadKind::Motor => (
            &[Rule::MotorFeederConductor],
            "motores, con el adicional del motor mayor",
        ),
        LoadKind::AirConditioning => (&[Rule::CompressorConductor], "equipo de aire acondicionado"),
        LoadKind::General => (&[Rule::FeederLoad], "otras cargas, sin factor de demanda"),
    };
    format!("{}: {what}", clauses(rules))
}

/// La hoja RESUMEN: cuatro columnas (concepto, valor, unidad y criterio)
/// con secciones en azul marino, como el cuadro de entrega.
fn summary(
    sheet: &mut Worksheet,
    project: &Project,
    result: &ProjectResult,
    s: &Styles,
) -> Result<(), XlsxError> {
    sheet.set_screen_gridlines(false);
    for (c, w) in [52.0, 15.0, 12.0, 58.0].iter().enumerate() {
        sheet.set_column_width(c as u16, *w)?;
    }
    sheet.merge_range(
        0,
        0,
        0,
        3,
        "RESUMEN DE CARGAS, DEMANDA Y CAÍDA DE TENSIÓN",
        &s.title,
    )?;
    sheet.set_row_height(0, 22)?;
    sheet.merge_range(1, 0, 1, 3, &project_line(project), &s.subtitle)?;

    let section = |sheet: &mut Worksheet, r: u32, t: &str, b: &str, c: &str, d: &str| {
        sheet.write_string_with_format(r, 0, t, &s.section)?;
        sheet.write_string_with_format(r, 1, b, &s.section_center)?;
        sheet.write_string_with_format(r, 2, c, &s.section_center)?;
        sheet.write_string_with_format(r, 3, d, &s.section)?;
        sheet.set_row_height(r, 18).map(|_| ())
    };
    struct Line<'a> {
        label: String,
        value: Option<f64>,
        decimals: bool,
        unit: &'a str,
        comment: String,
        total: bool,
    }
    let line = |sheet: &mut Worksheet, r: u32, l: Line| -> Result<(), XlsxError> {
        let (left, center, int, dec) = if l.total {
            (
                &s.summary_total_left,
                &s.summary_total_center,
                &s.summary_total_int,
                &s.summary_total_dec,
            )
        } else {
            (
                &s.summary_left,
                &s.summary_center,
                &s.summary_int,
                &s.summary_dec,
            )
        };
        sheet.write_string_with_format(r, 0, &l.label, left)?;
        match l.value {
            Some(v) => {
                sheet.write_number_with_format(r, 1, v, if l.decimals { dec } else { int })?;
            }
            None => {
                sheet.write_string_with_format(r, 1, "—", center)?;
            }
        }
        sheet.write_string_with_format(r, 2, l.unit, center)?;
        sheet.write_string_with_format(r, 3, &l.comment, left)?;
        sheet.set_row_height(r, 16)?;
        Ok(())
    };

    // ---- carga instalada por tipo
    let mut r = 3u32;
    section(
        sheet,
        r,
        "CARGA INSTALADA POR TIPO",
        "W",
        "",
        "Criterio NOM-001-SEDE-2012",
    )?;
    r += 1;
    let kinds = installed_by_kind(project, result);
    let installed: f64 = kinds.iter().map(|(_, w)| w).sum();
    for (kind, w) in &kinds {
        line(
            sheet,
            r,
            Line {
                label: kind.label().to_string(),
                value: Some(w.round()),
                decimals: false,
                unit: "",
                comment: kind_rule(*kind),
                total: false,
            },
        )?;
        r += 1;
    }
    let roots: Vec<(usize, &Panel, &PanelResult)> = project
        .panels
        .iter()
        .enumerate()
        .filter(|(_, p)| p.parent.is_none())
        .filter_map(|(k, p)| {
            result
                .panels
                .iter()
                .find(|x| x.id == p.id)
                .map(|x| (k, p, x))
        })
        .collect();
    let at_roots: f64 = roots.iter().map(|(_, _, x)| x.connected_w).sum();
    line(
        sheet,
        r,
        Line {
            label: "TOTAL CARGA INSTALADA".into(),
            value: Some(installed.round()),
            decimals: false,
            unit: "",
            comment: if (installed - at_roots).abs() < 0.5 {
                "Coincide con la suma de los tableros".into()
            } else {
                format!("Tableros: {} W", thousands(at_roots))
            },
            total: true,
        },
    )?;
    r += 2;

    // ---- demanda de cada tablero que sale de la fuente
    for (_, panel, pr) in &roots {
        section(
            sheet,
            r,
            &format!("DEMANDA MÁXIMA — {}", board_title(&panel.name)),
            "VA",
            "",
            &format!("Cálculo ({})", clauses(&[Rule::FeederLoad])),
        )?;
        r += 1;
        for d in &pr.demand {
            line(
                sheet,
                r,
                Line {
                    label: d.label.clone(),
                    value: Some(d.demanded_va.round()),
                    decimals: false,
                    unit: "VA",
                    comment: d.detail.clone(),
                    total: false,
                },
            )?;
            r += 1;
        }
        line(
            sheet,
            r,
            Line {
                label: "DEMANDA TOTAL".into(),
                value: Some(pr.demanded_va.round()),
                decimals: false,
                unit: "VA",
                comment: format!("{} W", thousands(pr.demanded_w)),
                total: true,
            },
        )?;
        r += 1;
        if let Some(run) = &pr.feeder.run {
            line(
                sheet,
                r,
                Line {
                    label: "Corriente del alimentador".into(),
                    value: Some(run.nominal_a),
                    decimals: true,
                    unit: "A",
                    comment: format!(
                        "ITM {}x{:.0} A; conductor {}; tubo {}",
                        run.poles,
                        run.breaker_a,
                        size_label(&run.size),
                        run.conduit.as_ref().map_or("—".to_string(), |c| c.label())
                    ),
                    total: false,
                },
            )?;
            r += 1;
        }
        r += 1;
    }

    // ---- alimentadores de los tableros
    section(
        sheet,
        r,
        "ALIMENTADORES DE LOS TABLEROS",
        "In (A)",
        "",
        "Interruptor, conductor, caída y desbalance",
    )?;
    r += 1;
    for panel in &project.panels {
        let Some(pr) = result.panels.iter().find(|p| p.id == panel.id) else {
            continue;
        };
        let comment = match &pr.feeder.run {
            Some(run) => {
                let mut text = format!(
                    "ITM {}x{:.0} A · {} · e = {:.2} % (acumulada {:.2} %)",
                    run.poles,
                    run.breaker_a,
                    size_label(&run.size),
                    run.drop_percent,
                    run.cumulative_drop_percent
                );
                let phases = project
                    .panels
                    .iter()
                    .position(|p| p.id == panel.id)
                    .and_then(|k| bars_kind(project, k).ok())
                    .map_or(1, poles);
                if let (Some(imbalance), true) = (pr.imbalance_percent, phases > 1) {
                    text.push_str(&format!(" · desbalance {imbalance:.1} %"));
                }
                text
            }
            None => "—".into(),
        };
        line(
            sheet,
            r,
            Line {
                label: format!(
                    "{} ({} W instalados, {} W demandados)",
                    board_title_case(&panel.name),
                    thousands(pr.connected_w),
                    thousands(pr.demanded_w)
                ),
                value: pr.feeder.run.as_ref().map(|run| run.nominal_a),
                decimals: true,
                unit: "A",
                comment,
                total: false,
            },
        )?;
        r += 1;
    }
    r += 1;

    // ---- ruta crítica de caída de tensión
    if let Some(route) = critical_route(project, result) {
        let total = route
            .last()
            .map_or(0.0, |(_, run)| run.cumulative_drop_percent);
        section(
            sheet,
            r,
            "CAÍDA DE TENSIÓN — RUTA CRÍTICA",
            "e (%)",
            "",
            "Tramo",
        )?;
        r += 1;
        // La acometida, si se capturó (decisión 0045): lo que el primer
        // tramo trae de aguas arriba.
        if let (Some(sc), Some((_, first))) = (&project.source.service, route.first()) {
            let service = first.cumulative_drop_percent - first.drop_percent;
            if service > 1e-9 {
                line(
                    sheet,
                    r,
                    Line {
                        label: "Acometida".into(),
                        value: Some(service),
                        decimals: true,
                        unit: "%",
                        comment: format!(
                            "{}{} · {:.2} m",
                            if sc.conductors_per_phase > 1 {
                                format!("{}×", sc.conductors_per_phase)
                            } else {
                                String::new()
                            },
                            size_label(&sc.size),
                            sc.length_m
                        ),
                        total: false,
                    },
                )?;
                r += 1;
            }
        }
        for (label, run) in &route {
            line(
                sheet,
                r,
                Line {
                    label: label.clone(),
                    value: Some(run.drop_percent),
                    decimals: true,
                    unit: "%",
                    comment: format!(
                        "{} · {:.2} m · {:.2} A",
                        size_label(&run.size),
                        run.length_m,
                        run.nominal_a
                    ),
                    total: false,
                },
            )?;
            r += 1;
        }
        let limit = project.settings.total_drop_limit_percent;
        line(
            sheet,
            r,
            Line {
                label: "CAÍDA TOTAL DESDE LA FUENTE".into(),
                value: Some(total),
                decimals: true,
                unit: "%",
                comment: format!(
                    "Límite {limit:.0} % ({}): {}",
                    clauses(&[Rule::BranchDrop, Rule::FeederDrop]),
                    if total <= limit + 1e-9 {
                        "cumple"
                    } else {
                        "no cumple"
                    }
                ),
                total: true,
            },
        )?;
    }
    sheet.set_landscape();
    sheet.set_paper_size(1);
    sheet.set_print_fit_to_pages(1, 0);
    sheet.set_print_center_horizontally(true);
    Ok(())
}

/// Tramos de la fuente al circuito con la mayor caída acumulada.
fn critical_route<'a>(
    project: &Project,
    result: &'a ProjectResult,
) -> Option<Vec<(String, &'a Run)>> {
    let mut worst: Option<(usize, usize, &Run)> = None;
    for (pi, panel) in project.panels.iter().enumerate() {
        let Some(pr) = result.panels.iter().find(|p| p.id == panel.id) else {
            continue;
        };
        for (ci, item) in pr.circuits.iter().enumerate() {
            if let Some(run) = &item.run {
                if worst
                    .is_none_or(|(_, _, w)| run.cumulative_drop_percent > w.cumulative_drop_percent)
                {
                    worst = Some((pi, ci, run));
                }
            }
        }
    }
    let (pi, ci, run) = worst?;
    let mut route: Vec<(String, &Run)> = Vec::new();
    let circuit = &project.panels[pi].circuits[ci];
    route.push((format!("Circuito {} · {}", circuit.id, circuit.name), run));
    let mut current = Some(pi);
    while let Some(k) = current {
        let panel = &project.panels[k];
        let pr = result.panels.iter().find(|p| p.id == panel.id)?;
        if let Some(secondary) = pr.secondary.as_ref().and_then(|s| s.run.as_ref()) {
            route.push((
                format!(
                    "Secundario del transformador de {}",
                    board_title_case(&panel.name)
                ),
                secondary,
            ));
        }
        if let Some(feeder) = &pr.feeder.run {
            route.push((
                format!("Alimentador de {}", board_title_case(&panel.name)),
                feeder,
            ));
        }
        current = panel
            .parent
            .as_ref()
            .and_then(|id| project.panels.iter().position(|p| &p.id == id));
    }
    route.reverse();
    Some(route)
}

fn is_board_name(name: &str) -> bool {
    name.trim().to_lowercase().starts_with("tablero")
}

/// «Tablero "A"» → `TABLERO "A"`; «TG-1» → `TABLERO TG-1`.
fn board_title(name: &str) -> String {
    if is_board_name(name) {
        name.trim().to_uppercase()
    } else {
        format!("TABLERO {}", name.trim())
    }
}

/// Para una fila: el nombre tal cual si ya dice «Tablero».
fn board_title_case(name: &str) -> String {
    if is_board_name(name) {
        name.trim().to_string()
    } else {
        format!("Tablero {}", name.trim())
    }
}

/// «Desde el tablero general "G"».
fn board_phrase(name: &str) -> String {
    if is_board_name(name) {
        let rest: String = name.trim().chars().skip("tablero".len()).collect();
        format!("el tablero{rest}")
    } else {
        format!("el tablero {}", name.trim())
    }
}
