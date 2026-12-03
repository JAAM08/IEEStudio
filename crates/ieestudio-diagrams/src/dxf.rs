//! DXF R2010 del unifilar (decisión 0043): cada símbolo es un bloque con
//! atributos (identificador, interruptor, calibre, descripción, potencia)
//! que se pueden editar y extraer en AutoCAD; los trazos van como
//! polilíneas con grosor de línea, en capas con nombre, y las unidades son
//! milímetros.
//!
//! El archivo lleva lo que AutoCAD pide desde la versión 2000: handles y
//! dueño de cada objeto, la tabla de registros de bloques, los bloques del
//! espacio modelo y papel y el diccionario raíz. Desde la versión 2007 el
//! texto va en UTF-8.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::{block_tags, Anchor, Diagram, Element, Ink};

/// Capas: nombre, color ACI y grosor de línea (centésimas de milímetro).
const LAYERS: [(&str, i32, i32); 8] = [
    ("VF-TRAZOS", 7, 25),
    ("VF-BARRAS", 7, 50),
    ("VF-TABLEROS", 30, 25),
    ("VF-NOTAS", 8, 18),
    ("VF-CUMPLE", 3, 25),
    ("VF-NO-CUMPLE", 1, 25),
    ("VF-SIN-EVALUAR", 40, 25),
    ("VF-SIMBOLOS", 7, 25),
];

fn layer_of(ink: Ink, width: f64, unit: f64) -> &'static str {
    match ink {
        Ink::Complies => "VF-CUMPLE",
        Ink::Fails => "VF-NO-CUMPLE",
        Ink::NotEvaluated => "VF-SIN-EVALUAR",
        Ink::Accent => "VF-TABLEROS",
        Ink::Muted => "VF-NOTAS",
        Ink::Text if width >= 3.0 * unit => "VF-BARRAS",
        Ink::Text => "VF-TRAZOS",
    }
}

/// Grosor de línea de AutoCAD (centésimas de milímetro) para el grosor de
/// un trazo del diagrama.
fn lineweight(width: f64, unit: f64) -> i32 {
    let w = width / unit;
    if w >= 3.0 {
        50
    } else if w >= 1.2 {
        25
    } else {
        18
    }
}

struct Writer {
    out: String,
    handle: u32,
}

impl Writer {
    fn new(start: u32) -> Writer {
        Writer {
            out: String::new(),
            handle: start,
        }
    }

    fn pair(&mut self, code: i32, value: impl std::fmt::Display) {
        let _ = writeln!(self.out, "{code:>3}\n{value}");
    }

    fn num(&mut self, code: i32, value: f64) {
        self.pair(code, format!("{value:.4}"));
    }

    fn next(&mut self) -> String {
        self.handle += 1;
        format!("{:X}", self.handle)
    }
}

/// Un trazo, rectángulo o texto, ya en coordenadas DXF (Y hacia arriba).
fn entity(
    w: &mut Writer,
    owner: &str,
    layer: &str,
    element: &Element,
    to: &dyn Fn((f64, f64)) -> (f64, f64),
    unit: f64,
) {
    match element {
        Element::Path {
            points,
            width,
            dashed,
            ..
        } => polyline(
            w,
            owner,
            layer,
            &points.iter().map(|p| to(*p)).collect::<Vec<_>>(),
            false,
            *dashed,
            lineweight(*width, unit),
        ),
        Element::Rect {
            min, size, dashed, ..
        } => {
            let (x0, y0) = *min;
            let (x1, y1) = (x0 + size.0, y0 + size.1);
            let corners: Vec<(f64, f64)> = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
                .into_iter()
                .map(to)
                .collect();
            polyline(w, owner, layer, &corners, true, *dashed, 25);
        }
        Element::Text {
            pos,
            text,
            size,
            anchor,
            ..
        } => {
            let p = to(*pos);
            let handle = w.next();
            w.pair(0, "TEXT");
            w.pair(5, handle);
            w.pair(330, owner);
            w.pair(100, "AcDbEntity");
            w.pair(8, layer);
            w.pair(100, "AcDbText");
            w.num(10, p.0);
            w.num(20, p.1);
            w.num(30, 0.0);
            // La altura de las mayúsculas es cerca del 70 % del tamaño.
            w.num(40, size * 0.7);
            w.pair(1, one_line(text));
            w.pair(7, "IEESTUDIO");
            let justify = match anchor {
                Anchor::Start => 0,
                Anchor::Middle => 1,
                Anchor::End => 2,
            };
            if justify != 0 {
                w.pair(72, justify);
                w.num(11, p.0);
                w.num(21, p.1);
                w.num(31, 0.0);
            }
            w.pair(100, "AcDbText");
        }
    }
}

fn polyline(
    w: &mut Writer,
    owner: &str,
    layer: &str,
    points: &[(f64, f64)],
    closed: bool,
    dashed: bool,
    weight: i32,
) {
    let handle = w.next();
    w.pair(0, "LWPOLYLINE");
    w.pair(5, handle);
    w.pair(330, owner);
    w.pair(100, "AcDbEntity");
    w.pair(8, layer);
    if dashed {
        w.pair(6, "DASHED");
    }
    w.pair(370, weight);
    w.pair(100, "AcDbPolyline");
    w.pair(90, points.len());
    w.pair(70, i32::from(closed));
    w.num(43, 0.0);
    for (x, y) in points {
        w.num(10, *x);
        w.num(20, *y);
    }
}

/// Un texto de DXF va en un renglón: sin saltos ni caracteres de control.
fn one_line(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn table_head(w: &mut Writer, name: &str, count: usize) -> String {
    let handle = w.next();
    w.pair(0, "TABLE");
    w.pair(2, name);
    w.pair(5, &handle);
    w.pair(330, 0);
    w.pair(100, "AcDbSymbolTable");
    w.pair(70, count);
    handle
}

fn record_head(w: &mut Writer, kind: &str, table: &str, subclass: &str) -> String {
    let handle = w.next();
    w.pair(0, kind);
    w.pair(5, &handle);
    w.pair(330, table);
    w.pair(100, "AcDbSymbolTableRecord");
    w.pair(100, subclass);
    handle
}

impl Diagram {
    /// El diagrama en DXF R2010 con los símbolos como bloques con atributos
    /// (decisión 0043). Una unidad del dibujo es un milímetro: con hoja de
    /// papel, el plano se imprime a escala 1:1; sin ella, cada punto del
    /// diagrama es un milímetro. [`Diagram::to_dxf_r12`] da el formato
    /// anterior, sin bloques, para programas que no leen R2010.
    pub fn to_dxf(&self) -> Vec<u8> {
        let h = self.height;
        let to = |p: (f64, f64)| (p.0, h - p.1);
        // Unidad del diagrama: los grosores y las capas se juzgan en puntos.
        let unit = self.unit();

        // Bloques: la primera vez que aparece cada símbolo da su dibujo.
        let mut defs: BTreeMap<&'static str, usize> = BTreeMap::new();
        for (k, block) in self.blocks.iter().enumerate() {
            defs.entry(block.name).or_insert(k);
        }
        let mut in_block = vec![None; self.elements.len()];
        for (k, block) in self.blocks.iter().enumerate() {
            for i in block.range.clone() {
                if i < in_block.len() {
                    in_block[i] = Some(k);
                }
            }
        }

        let mut w = Writer::new(0x10);
        // ---- tablas
        let mut tables = Writer::new(0);
        std::mem::swap(&mut tables.out, &mut w.out);
        tables.handle = w.handle;
        let t = &mut tables;
        t.pair(0, "SECTION");
        t.pair(2, "TABLES");
        // VPORT
        let vport = table_head(t, "VPORT", 1);
        record_head(t, "VPORT", &vport, "AcDbViewportTableRecord");
        t.pair(2, "*ACTIVE");
        t.pair(70, 0);
        for (code, value) in [
            (10, 0.0),
            (20, 0.0),
            (11, 1.0),
            (21, 1.0),
            (12, self.width / 2.0),
            (22, self.height / 2.0),
            (13, 0.0),
            (23, 0.0),
            (14, 10.0),
            (24, 10.0),
            (15, 10.0),
            (25, 10.0),
            (16, 0.0),
            (26, 0.0),
            (36, 1.0),
            (17, 0.0),
            (27, 0.0),
            (37, 0.0),
            (40, self.height * 1.05),
            (41, (self.width / self.height).max(0.1)),
            (42, 50.0),
            (43, 0.0),
            (44, 0.0),
            (50, 0.0),
            (51, 0.0),
        ] {
            t.num(code, value);
        }
        for (code, value) in [
            (71, 0),
            (72, 1000),
            (73, 1),
            (74, 3),
            (75, 0),
            (76, 0),
            (77, 0),
            (78, 0),
        ] {
            t.pair(code, value);
        }
        t.pair(0, "ENDTAB");
        // LTYPE
        let ltype = table_head(t, "LTYPE", 4);
        for (name, description, pattern) in [
            ("ByBlock", "", &[][..]),
            ("ByLayer", "", &[][..]),
            ("Continuous", "Solid line", &[][..]),
            ("DASHED", "__ __ __", &[6.0, -4.0][..]),
        ] {
            record_head(t, "LTYPE", &ltype, "AcDbLinetypeTableRecord");
            t.pair(2, name);
            t.pair(70, 0);
            t.pair(3, description);
            t.pair(72, 65);
            t.pair(73, pattern.len());
            let total: f64 = pattern.iter().map(|x: &f64| x.abs()).sum();
            t.num(40, total * unit);
            for element in pattern {
                t.num(49, element * unit);
                t.pair(74, 0);
            }
        }
        t.pair(0, "ENDTAB");
        // LAYER
        let layer = table_head(t, "LAYER", LAYERS.len() + 1);
        for (name, color, weight) in [("0", 7, -3)].into_iter().chain(LAYERS) {
            record_head(t, "LAYER", &layer, "AcDbLayerTableRecord");
            t.pair(2, name);
            t.pair(70, 0);
            t.pair(62, color);
            t.pair(6, "Continuous");
            t.pair(370, weight);
        }
        t.pair(0, "ENDTAB");
        // STYLE: Arial, con acentos.
        let style = table_head(t, "STYLE", 2);
        for name in ["Standard", "IEESTUDIO"] {
            record_head(t, "STYLE", &style, "AcDbTextStyleTableRecord");
            t.pair(2, name);
            t.pair(70, 0);
            t.num(40, 0.0);
            t.num(41, 1.0);
            t.num(50, 0.0);
            t.pair(71, 0);
            t.num(42, 2.5);
            t.pair(3, "arial.ttf");
            t.pair(4, "");
        }
        t.pair(0, "ENDTAB");
        for name in ["VIEW", "UCS"] {
            table_head(t, name, 0);
            t.pair(0, "ENDTAB");
        }
        let appid = table_head(t, "APPID", 1);
        record_head(t, "APPID", &appid, "AcDbRegAppTableRecord");
        t.pair(2, "ACAD");
        t.pair(70, 0);
        t.pair(0, "ENDTAB");
        // DIMSTYLE: su tabla y sus registros usan otro código de handle.
        let dimstyle = t.next();
        t.pair(0, "TABLE");
        t.pair(2, "DIMSTYLE");
        t.pair(5, &dimstyle);
        t.pair(330, 0);
        t.pair(100, "AcDbSymbolTable");
        t.pair(70, 1);
        t.pair(100, "AcDbDimStyleTable");
        t.pair(71, 1);
        let standard = t.next();
        t.pair(340, &standard);
        t.pair(0, "DIMSTYLE");
        t.pair(105, &standard);
        t.pair(330, &dimstyle);
        t.pair(100, "AcDbSymbolTableRecord");
        t.pair(100, "AcDbDimStyleTableRecord");
        t.pair(2, "Standard");
        t.pair(70, 0);
        t.pair(0, "ENDTAB");
        // BLOCK_RECORD
        let names: Vec<&'static str> = defs.keys().copied().collect();
        let record_table = table_head(t, "BLOCK_RECORD", names.len() + 2);
        let mut records: BTreeMap<&str, String> = BTreeMap::new();
        for name in ["*Model_Space", "*Paper_Space"]
            .into_iter()
            .chain(names.iter().copied())
        {
            let handle = record_head(t, "BLOCK_RECORD", &record_table, "AcDbBlockTableRecord");
            t.pair(2, name);
            // Unidades del bloque: milímetros; se puede descomponer.
            t.pair(70, 4);
            t.pair(280, 1);
            t.pair(281, 0);
            records.insert(name, handle);
        }
        t.pair(0, "ENDTAB");
        t.pair(0, "ENDSEC");
        w.handle = t.handle;
        let tables = std::mem::take(&mut t.out);

        // ---- bloques
        w.pair(0, "SECTION");
        w.pair(2, "BLOCKS");
        let begin = |w: &mut Writer, name: &str, owner: &str, paper: bool, flags: i32| {
            let handle = w.next();
            w.pair(0, "BLOCK");
            w.pair(5, handle);
            w.pair(330, owner);
            w.pair(100, "AcDbEntity");
            if paper {
                w.pair(67, 1);
            }
            w.pair(8, "0");
            w.pair(100, "AcDbBlockBegin");
            w.pair(2, name);
            w.pair(70, flags);
            w.num(10, 0.0);
            w.num(20, 0.0);
            w.num(30, 0.0);
            w.pair(3, name);
            w.pair(1, "");
        };
        let end = |w: &mut Writer, owner: &str, paper: bool| {
            let handle = w.next();
            w.pair(0, "ENDBLK");
            w.pair(5, handle);
            w.pair(330, owner);
            w.pair(100, "AcDbEntity");
            if paper {
                w.pair(67, 1);
            }
            w.pair(8, "0");
            w.pair(100, "AcDbBlockEnd");
        };
        let model = records["*Model_Space"].clone();
        let paper = records["*Paper_Space"].clone();
        begin(&mut w, "*Model_Space", &model, false, 0);
        end(&mut w, &model, false);
        begin(&mut w, "*Paper_Space", &paper, true, 0);
        end(&mut w, &paper, true);
        let attribute_height = |unit: f64| 9.0 * 0.7 * 0.6 * unit;
        for (name, first) in &defs {
            let owner = records[name].clone();
            let tags = block_tags(name);
            begin(
                &mut w,
                name,
                &owner,
                false,
                if tags.is_empty() { 0 } else { 2 },
            );
            let block = &self.blocks[*first];
            let origin = block.origin;
            let local = |p: (f64, f64)| (p.0 - origin.0, origin.1 - p.1);
            for i in block.range.clone() {
                if let Some(element) = self.elements.get(i) {
                    // Dentro del bloque los trazos van en la capa 0: toman la
                    // de la inserción.
                    entity(&mut w, &owner, "0", element, &local, unit);
                }
            }
            // Atributos invisibles: datos del símbolo para editar y extraer.
            for (k, tag) in tags.iter().enumerate() {
                let handle = w.next();
                w.pair(0, "ATTDEF");
                w.pair(5, handle);
                w.pair(330, &owner);
                w.pair(100, "AcDbEntity");
                w.pair(8, "0");
                w.pair(100, "AcDbText");
                w.num(10, 0.0);
                w.num(20, -(k as f64) * 3.0 * unit);
                w.num(30, 0.0);
                w.num(40, attribute_height(unit));
                w.pair(1, "");
                w.pair(7, "IEESTUDIO");
                w.pair(100, "AcDbAttributeDefinition");
                w.pair(280, 0);
                w.pair(3, tag);
                w.pair(2, tag);
                w.pair(70, 1);
            }
            end(&mut w, &owner, false);
        }
        w.pair(0, "ENDSEC");

        // ---- entidades
        w.pair(0, "SECTION");
        w.pair(2, "ENTITIES");
        for (i, element) in self.elements.iter().enumerate() {
            match in_block[i] {
                Some(k) if self.blocks[k].range.start == i => {
                    let block = &self.blocks[k];
                    let tags = block_tags(block.name);
                    let has = tags
                        .iter()
                        .any(|t| block.attributes.iter().any(|(a, _)| a == t));
                    let insert = w.next();
                    let at = to(block.origin);
                    w.pair(0, "INSERT");
                    w.pair(5, &insert);
                    w.pair(330, &model);
                    w.pair(100, "AcDbEntity");
                    w.pair(8, "VF-SIMBOLOS");
                    w.pair(100, "AcDbBlockReference");
                    if has {
                        w.pair(66, 1);
                    }
                    w.pair(2, block.name);
                    w.num(10, at.0);
                    w.num(20, at.1);
                    w.num(30, 0.0);
                    if has {
                        for (k, tag) in tags.iter().enumerate() {
                            let value = block
                                .attributes
                                .iter()
                                .find(|(a, _)| a == tag)
                                .map_or("", |(_, v)| v.as_str());
                            let handle = w.next();
                            w.pair(0, "ATTRIB");
                            w.pair(5, handle);
                            w.pair(330, &insert);
                            w.pair(100, "AcDbEntity");
                            w.pair(8, "VF-SIMBOLOS");
                            w.pair(100, "AcDbText");
                            w.num(10, at.0);
                            w.num(20, at.1 - k as f64 * 3.0 * unit);
                            w.num(30, 0.0);
                            w.num(40, attribute_height(unit));
                            w.pair(1, one_line(value));
                            w.pair(7, "IEESTUDIO");
                            w.pair(100, "AcDbAttribute");
                            w.pair(280, 0);
                            w.pair(2, tag);
                            w.pair(70, 1);
                        }
                        let handle = w.next();
                        w.pair(0, "SEQEND");
                        w.pair(5, handle);
                        w.pair(330, &insert);
                        w.pair(100, "AcDbEntity");
                        w.pair(8, "VF-SIMBOLOS");
                    }
                }
                Some(_) => {}
                None => {
                    let (ink, width) = match element {
                        Element::Path { ink, width, .. } => (*ink, *width),
                        Element::Rect { ink, .. } => (*ink, unit),
                        Element::Text { ink, .. } => (*ink, unit),
                    };
                    entity(
                        &mut w,
                        &model,
                        layer_of(ink, width, unit),
                        element,
                        &to,
                        unit,
                    );
                }
            }
        }
        w.pair(0, "ENDSEC");

        // ---- objetos: el diccionario raíz y el de grupos.
        w.pair(0, "SECTION");
        w.pair(2, "OBJECTS");
        let root = w.next();
        let groups = w.next();
        w.pair(0, "DICTIONARY");
        w.pair(5, &root);
        w.pair(330, 0);
        w.pair(100, "AcDbDictionary");
        w.pair(281, 1);
        w.pair(3, "ACAD_GROUP");
        w.pair(350, &groups);
        w.pair(0, "DICTIONARY");
        w.pair(5, &groups);
        w.pair(330, &root);
        w.pair(100, "AcDbDictionary");
        w.pair(281, 1);
        w.pair(0, "ENDSEC");
        w.pair(0, "EOF");
        let body = std::mem::take(&mut w.out);

        // ---- encabezado, al final porque lleva el siguiente handle libre.
        let mut head = Writer::new(0);
        head.pair(0, "SECTION");
        head.pair(2, "HEADER");
        head.pair(9, "$ACADVER");
        head.pair(1, "AC1024");
        head.pair(9, "$DWGCODEPAGE");
        head.pair(3, "ANSI_1252");
        head.pair(9, "$INSBASE");
        head.num(10, 0.0);
        head.num(20, 0.0);
        head.num(30, 0.0);
        head.pair(9, "$EXTMIN");
        head.num(10, 0.0);
        head.num(20, 0.0);
        head.num(30, 0.0);
        head.pair(9, "$EXTMAX");
        head.num(10, self.width);
        head.num(20, self.height);
        head.num(30, 0.0);
        head.pair(9, "$LIMMIN");
        head.num(10, 0.0);
        head.num(20, 0.0);
        head.pair(9, "$LIMMAX");
        head.num(10, self.width);
        head.num(20, self.height);
        head.pair(9, "$INSUNITS");
        head.pair(70, 4);
        head.pair(9, "$MEASUREMENT");
        head.pair(70, 1);
        head.pair(9, "$LWDISPLAY");
        head.pair(290, 1);
        head.pair(9, "$HANDSEED");
        head.pair(5, format!("{:X}", w.handle + 1));
        head.pair(0, "ENDSEC");
        head.pair(0, "SECTION");
        head.pair(2, "CLASSES");
        head.pair(0, "ENDSEC");
        let mut out = head.out;
        out.push_str(&tables);
        out.push_str(&body);
        out.into_bytes()
    }
}
