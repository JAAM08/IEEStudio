//! Línea de comandos de IEEStudio.

use std::process::ExitCode;

mod mcp;

use ieestudio_project::{calculate, example, PanelResult, Project, ProjectResult, RunResult};

const HELP: &str = "\
IEEStudio: cálculo de instalaciones eléctricas de baja tensión

Uso:
  ieestudio ejemplo [archivo.iees]     escribe un proyecto de ejemplo
  ieestudio calcular <archivo.iees>    calcula un proyecto y muestra el cuadro de cargas
  ieestudio calcular <archivo> --json  entrega el resultado completo en JSON
  ieestudio memoria <archivo.iees> [salida.pdf]
                                       escribe la memoria de cálculo en PDF
  ieestudio dxf <archivo.iees> [salida.dxf] [--r12]
                                       exporta el diagrama unifilar a DXF R2010 con
                                       bloques; --r12 lo escribe en el formato anterior
  ieestudio excel <archivo.iees> [salida.xlsx]
                                       cuadro de cargas de entrega (resumen y una hoja
                                       por tablero) y las hojas de captura y resultados
  ieestudio importar <archivo.iees> <libro.xlsx>
                                       agrega o actualiza tableros y circuitos desde
                                       Excel y guarda el proyecto
  ieestudio mcp                        servidor MCP para agentes de IA (entrada y salida estándar)
  ieestudio ayuda                      muestra esta ayuda
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let outcome = match args.first().map(String::as_str) {
        Some("ejemplo") => write_example(args.get(1).map(String::as_str)),
        Some("calcular") => match args.get(1) {
            Some(path) => compute(path, args.iter().any(|a| a == "--json")),
            None => Err("falta el archivo del proyecto".to_string()),
        },
        Some("memoria") => match args.get(1) {
            Some(path) => report(path, args.get(2).map(String::as_str)),
            None => Err("falta el archivo del proyecto".to_string()),
        },
        Some("dxf") => match args.get(1) {
            Some(path) => {
                let r12 = args.iter().any(|a| a == "--r12");
                let rest: Vec<&String> = args.iter().skip(2).filter(|a| *a != "--r12").collect();
                dxf(path, rest.first().map(|s| s.as_str()), r12)
            }
            None => Err("falta el archivo del proyecto".to_string()),
        },
        Some("excel") => match args.get(1) {
            Some(path) => excel(path, args.get(2).map(String::as_str)),
            None => Err("falta el archivo del proyecto".to_string()),
        },
        Some("importar") => match (args.get(1), args.get(2)) {
            (Some(path), Some(book)) => import(path, book),
            _ => Err("faltan el archivo del proyecto y el libro de Excel".to_string()),
        },
        Some("mcp") => mcp::serve(),
        Some("ayuda" | "--help" | "-h") | None => {
            print!("{HELP}");
            Ok(())
        }
        Some(other) => Err(format!("comando desconocido: «{other}»\n\n{HELP}")),
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("Error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn write_example(path: Option<&str>) -> Result<(), String> {
    let json = example::house().to_json();
    match path {
        Some(path) => {
            std::fs::write(path, json).map_err(|e| format!("no se pudo escribir {path}: {e}"))?;
            println!("Proyecto de ejemplo escrito en {path}");
        }
        None => println!("{json}"),
    }
    Ok(())
}

fn compute(path: &str, as_json: bool) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("no se pudo leer {path}: {e}"))?;
    let project = Project::from_json(&text)?;
    let result = calculate(&project)?;
    if as_json {
        let json = serde_json::to_string_pretty(&result).map_err(|e| e.to_string())?;
        println!("{json}");
    } else {
        print_report(&result);
    }
    Ok(())
}

fn report(path: &str, output: Option<&str>) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("no se pudo leer {path}: {e}"))?;
    let project = Project::from_json(&text)?;
    let result = calculate(&project)?;
    let pdf = ieestudio_reports::project_pdf(&project, &result)?;
    let output = match output {
        Some(output) => std::path::PathBuf::from(output),
        None => std::path::Path::new(path).with_extension("pdf"),
    };
    std::fs::write(&output, pdf)
        .map_err(|e| format!("no se pudo escribir {}: {e}", output.display()))?;
    println!("Memoria de cálculo escrita en {}", output.display());
    Ok(())
}

fn dxf(path: &str, output: Option<&str>, r12: bool) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("no se pudo leer {path}: {e}"))?;
    let project = Project::from_json(&text)?;
    let result = calculate(&project)?;
    let diagram = ieestudio_diagrams::plan(&project, &result);
    for warning in &diagram.warnings {
        eprintln!("Aviso: {warning}");
    }
    let bytes = if r12 {
        diagram.to_dxf_r12()
    } else {
        diagram.to_dxf()
    };
    let output = match output {
        Some(output) => std::path::PathBuf::from(output),
        None => std::path::Path::new(path).with_extension("dxf"),
    };
    std::fs::write(&output, bytes)
        .map_err(|e| format!("no se pudo escribir {}: {e}", output.display()))?;
    println!("Diagrama unifilar escrito en {}", output.display());
    Ok(())
}

fn excel(path: &str, output: Option<&str>) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("no se pudo leer {path}: {e}"))?;
    let project = Project::from_json(&text)?;
    let result = calculate(&project).ok();
    let bytes = ieestudio_exchange::export_xlsx(&project, result.as_ref())?;
    let output = match output {
        Some(output) => std::path::PathBuf::from(output),
        None => std::path::Path::new(path).with_extension("xlsx"),
    };
    std::fs::write(&output, bytes)
        .map_err(|e| format!("no se pudo escribir {}: {e}", output.display()))?;
    println!("Cuadro de cargas escrito en {}", output.display());
    Ok(())
}

fn import(path: &str, book: &str) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("no se pudo leer {path}: {e}"))?;
    let mut project = Project::from_json(&text)?;
    let bytes = std::fs::read(book).map_err(|e| format!("no se pudo leer {book}: {e}"))?;
    let report = ieestudio_exchange::import_xlsx(&mut project, &bytes)?;
    for error in &report.errors {
        eprintln!("Aviso: {error}");
    }
    std::fs::write(path, project.to_json())
        .map_err(|e| format!("no se pudo escribir {path}: {e}"))?;
    println!("{}. Proyecto guardado en {path}", report.summary());
    Ok(())
}

fn print_report(result: &ProjectResult) {
    println!("{}", result.project);
    println!("Perfil: {}", result.profile);
    for panel in &result.panels {
        print_panel(panel);
    }
    println!(
        "\nResumen: {} cumplen, {} no cumplen, {} sin evaluar",
        result.complies, result.fails, result.not_evaluated
    );
    if let Some(g) = &result.grounding_electrode {
        println!(
            "Conductor al electrodo de puesta a tierra: {} de cobre (Tabla 250-66, acometida de {})",
            ieestudio_project::size_label(&g.size),
            g.service
        );
    }
    // La falla y la capacidad interruptiva, una vez por lugar.
    if let Some(study) = &result.fault {
        if let Some(issue) = &study.source_issue {
            match issue.kind {
                ieestudio_project::fault::IssueKind::Invalid => println!(
                    "Falla en el punto de conexión, dato inválido: {}",
                    issue.reason
                ),
                _ => println!(
                    "Falla en el punto de conexión sin estimar: {}",
                    issue.reason
                ),
            }
        }
        for motor in &study.incomplete_motors {
            println!(
                "Motor sin datos, fuera de la aportación a la falla: {} ({})",
                motor.label, motor.missing
            );
        }
    }
    for group in result.fault.iter().flat_map(|f| &f.groups) {
        if group.status != ieestudio_project::Status::Complies {
            let summary = group.summary();
            // El estado ya va entre paréntesis: no se repite al inicio.
            let label = group.label().to_lowercase();
            let without_estimate = ["dato inválido en ", "sin evaluar en "]
                .iter()
                .find_map(|prefix| summary.strip_prefix(prefix))
                .and_then(|rest| rest.split_once(": "));
            match without_estimate {
                Some((place, why)) => {
                    println!("Capacidad interruptiva en {place} ({label}): {why}")
                }
                None => println!(
                    "Capacidad interruptiva ({label}): {}",
                    summary.strip_prefix("no concluyente: ").unwrap_or(&summary)
                ),
            }
            for item in &group.trace.missing {
                println!("  Falta: {item}");
            }
            for item in &group.trace.problems {
                println!("  Problema: {item}");
            }
        }
    }
    for warning in &result.warnings {
        println!("Aviso: {warning}");
    }
    for hint in &result.kind_hints {
        println!("Aviso: {}", hint.text());
    }
    for label in &result.confirmed_general {
        println!("Nota: {label} se confirmó como otra carga; no aporta a la corriente de falla");
    }
    for flag in &result.duplicate_flags {
        println!("Aviso: {}", flag.text());
    }
    println!();
    for (level, _, detail) in result.verdict.lines("la norma") {
        println!("{level}: {detail}");
    }
    // Conforme ya lo dice en su línea; en los demás casos se aclara aparte.
    if result.verdict.compliance != ieestudio_project::verdict::Compliance::Conforms {
        if let Some(note) = result.verdict.out_of_scope_text() {
            println!("{note}");
        }
    }
}

fn print_panel(panel: &PanelResult) {
    println!("\n{}", panel.name);
    // Sin la potencia de algún circuito la suma sería parcial: no se da.
    if let Some(why) = &panel.load_unknown {
        println!("  Carga: sin conocer ({why})");
    } else {
        println!(
            "  Carga conectada {:.0} W, calculada {:.0} VA = {:.0} W (factor resultante {:.2}), fp {:.2}",
            panel.connected_w, panel.demanded_va, panel.demanded_w, panel.demand_factor, panel.power_factor
        );
        for line in &panel.demand {
            println!(
                "    {:<30} {:>10.0} VA → {:>10.0} VA  {}",
                line.label, line.connected_va, line.demanded_va, line.detail
            );
        }
        let [a, b, c] = panel.phase_va;
        match panel.imbalance_percent {
            Some(imbalance) => {
                println!(
                    "  Fases: A {a:.0} VA, B {b:.0} VA, C {c:.0} VA, desbalance {imbalance:.1} %"
                )
            }
            None => println!("  Fases: sin asignar en todos los circuitos"),
        }
    }
    println!("\n  ID     Descripción                      W     I A   L m  Calibre Tierra Tubo   ITM          e %   Σe %  Estado");
    print_row(&panel.feeder, "ALIM");
    if let Some(secondary) = &panel.secondary {
        print_row(secondary, "SEC");
    }
    for circuit in &panel.circuits {
        print_row(circuit, &circuit.id);
    }
    for item in panel.runs() {
        for check in item
            .checks
            .iter()
            .filter(|c| c.status != ieestudio_project::Status::Complies)
        {
            println!(
                "  {} {}: {} ({})",
                item.id,
                check.name,
                check.status.label().to_lowercase(),
                check.detail
            );
        }
        if let Some(run) = &item.run {
            if let (true, Some(recommended)) = (run.forced, &run.recommended_size) {
                if recommended != &run.size {
                    println!(
                        "  {} Recomendación: calibre {} en lugar del {} fijado",
                        item.id, recommended.0, run.size.0
                    );
                }
            }
        }
    }
}

fn print_row(item: &RunResult, id: &str) {
    let name: String = item.name.chars().take(25).collect();
    match &item.run {
        Some(run) => {
            let size = if run.conductors_per_phase > 1 {
                format!("{}×{}", run.conductors_per_phase, run.size.0)
            } else {
                run.size.0.clone()
            };
            let conduit = run
                .conduit
                .as_ref()
                .map_or("-".to_string(), |c| c.short_label());
            println!(
                "  {:<7}{:<26}{:>8}{:>8.2}{:>6.0}  {:<8}{:<7}{:<7}{:<9}{:>7.2}{:>7.2}  {}",
                id,
                name,
                load_cell(item.load_w),
                run.nominal_a,
                run.length_m,
                size,
                run.grounding_size.0,
                conduit,
                format!("{}P-{:.0}", run.poles, run.breaker_a),
                run.drop_percent,
                run.cumulative_drop_percent,
                item.status.label()
            );
        }
        None => println!(
            "  {:<7}{:<26}{:>8}  {}",
            id,
            name,
            load_cell(item.load_w),
            item.status.label()
        ),
    }
}

/// Carga en watts, o «-» si no se conoce (pendiente 19).
fn load_cell(load_w: Option<f64>) -> String {
    load_w.map_or_else(|| "-".to_string(), |w| format!("{w:.0}"))
}
