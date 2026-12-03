# IEEStudio

Cálculo de instalaciones eléctricas de baja tensión, de código abierto.

IEEStudio modela una instalación una sola vez y de ese modelo deriva los
cálculos, el cuadro de cargas, el diagrama unifilar y la memoria de cálculo.
El perfil normativo inicial es la NOM-001-SEDE-2012.

> **Estado: alfa.** Hay motor de cálculo, aplicación de escritorio con
> instalador para Windows, línea de comandos, unifilar y memoria en PDF. Los
> casos de referencia aún no los revisa un ingeniero. Ver
> [`docs/roadmap.md`](docs/roadmap.md).

## Qué funciona hoy

| Cálculo | Detalle |
| --- | --- |
| Corriente nominal | Una, dos y tres fases, a partir de potencia y factor de potencia |
| Corriente de diseño | 125 % de la carga continua más 100 % de la no continua |
| Caída de tensión | Por impedancia con la Tabla 9, conductores en paralelo, ajuste opcional de resistencia por temperatura y comprobación con la fórmula exacta |
| Longitud máxima | Longitud con la que un tramo cumple un límite de caída |
| Conductor | Menor calibre que cumple terminales, temperatura ambiente, agrupamiento, protección y, si se pide, un límite de caída de tensión; indica qué criterio lo determinó. Si uno solo no sirve, propone conductores en paralelo, un juego por tubo |
| Interruptor | Capacidad normalizada inmediata superior a la corriente de diseño, o el que fije el usuario, verificado |
| Motores | Corriente por las tablas 430-248 y 430-250, conductor al 125 %, interruptor por la Tabla 430-52, relevador de sobrecarga y alimentadores con el 25 % del motor mayor (430-24) |
| Carga del alimentador | Artículo 220: tipo de inmueble y áreas de cada tablero, carga mínima de alumbrado por m² (Tabla 220-12), 180 VA por salida de contacto, factores de demanda de alumbrado (220-42), contactos (220-44), aparatos fijos de vivienda (220-53) y equipo de cocina (220-56), con el detalle de cada grupo. La mínima de alumbrado puede aplicarse con el área total en el tablero general y el área se puede repartir entre subtableros por su alumbrado (decisión 0037) |
| Aire acondicionado | Con la ampacidad mínima y la protección máxima de la placa, o con la corriente de carga nominal del compresor (artículo 440) |
| Puesta a tierra | Tabla 250-122, con el incremento proporcional cuando el conductor de fase se sobredimensiona; conductor al electrodo de la acometida por la Tabla 250-66 |
| Transformadores | Un tablero puede alimentarse por un transformador de 600 V o menos: primario y secundario dimensionados con su capacidad, protección de la Tabla 450-3(b), tensión propia del tablero y caída desde el secundario |
| Balanceo de fases | Un botón reparte las fases de los circuitos de un tablero para dejarlo lo más balanceado posible |
| Tubería conduit | EMT, IMC, RMC y PVC cédula 40 y 80; ocupación de 53, 31 y 40 % según el número de conductores, niples al 60 % y verificación de atascamiento. Si la tubería lleva conductores de otros circuitos, la ocupación queda sin evaluar y no se propone diámetro (decisión 0035) |
| Capacidad interruptiva | Revisión de seguridad por tablero, no un estudio de cortocircuito: con los datos de la fuente, la falla se estima como cota superior punto a punto, descontando los alimentadores y sumando la aportación de motores. Se puede apagar por proyecto; entonces queda anotada como fuera de alcance (decisiones 0031 y 0032) |
| Proyecto | Fuente, tableros y subtableros, circuitos y cargas en un archivo JSON |
| Cuadro de cargas | Cada circuito y alimentador con su estado, carga por fase, desbalance y caída de tensión acumulada desde la fuente |
| Interfaz gráfica | Un solo marco con cinco vistas (Proyecto, Tableros y circuitos, Unifilar, Revisar, Memoria), con lo que no cumple explicado en palabras y su arreglo a un clic; navegador del proyecto y ficha del elemento fijos a los lados, procedimiento en un panel inferior, dos vistas a la vez en ventanas anchas; cuadro de cargas con filtros y columnas configurables; propiedades separadas en Datos, Resultados y Normativa, con el artículo que respalda cada resultado a la vista; barra contextual del circuito seleccionado; pantalla de inicio; paleta de comandos (Ctrl+K); vista previa de la memoria. Recalcula con cada cambio y recuerda la vista en la que quedaste. En tableta y teléfono la misma aplicación cambia de forma: barra inferior con las cinco vistas, listas que se tocan y la ficha a pantalla completa (decisión 0034) |
| Procedimiento | Cada circuito y alimentador del proyecto muestra su procedimiento paso a paso: fórmula, valores sustituidos y la tabla o artículo de la norma |
| Diagrama unifilar | Se dibuja solo a partir del proyecto: fuente, alimentadores, tableros, subtableros y circuitos con interruptor, conductores, tubería y caída de tensión. En la pestaña Unifilar, en la memoria y en DXF para AutoCAD u otro programa de CAD (`ieestudio dxf`) |
| Excel | El cuadro de cargas se exporta a un libro con tableros, circuitos y resultados, y se importa de vuelta: agrega o actualiza por ID, informa las filas con errores y se puede deshacer. Desde el menú Archivo o con `ieestudio excel` y `ieestudio importar` |
| Memoria de cálculo | PDF con datos de la obra (cliente, ubicación, revisión, responsable y cédula), datos y criterios, cuadro de cargas, diagrama unifilar, observaciones, el procedimiento de cada tramo y espacio para firmas; también la hoja de un cálculo rápido. Desde el menú Archivo o con `ieestudio memoria` |
| Cálculo rápido | Un solo circuito, sin proyecto: corriente nominal y de diseño, interruptor, verificación del conductor, puesta a tierra, tubería y caída de tensión; fórmula y procedimiento con los valores sustituidos, comprobación exacta y, si no cumple, alternativas ya calculadas (calibre mayor, conductores en paralelo, longitud máxima) que se aplican con un clic |

![Cuadro de cargas del proyecto de ejemplo con la ficha del circuito C-04](docs/pantalla-principal.png)

![Cálculo rápido de un circuito](docs/calculo-rapido.png)

![Diagrama unifilar](docs/unifilar.png)

![Vista previa de la memoria](docs/memoria.png)

![La aplicación en el teléfono: circuitos, revisión y unifilar](docs/telefono.png)

Cada verificación queda como **cumple**, **no cumple** o **sin evaluar**, y
nada se marca conforme si falta un dato. El proyecto completo queda como
«Conforme en lo evaluado» o «No conforme en lo evaluado»; la aprobación
profesional siempre queda pendiente, porque es de quien firma. 

Lo siguiente en el plan está en [docs/roadmap.md](docs/roadmap.md).

## Probarlo

Requiere [Rust](https://rustup.rs) 1.95 o posterior (1.80 basta para el
motor de cálculo).

```
cargo test                                     # ejecuta los casos de referencia
cargo run -p ieestudio-cli -- ejemplo casa.iees   # escribe un proyecto de ejemplo
cargo run -p ieestudio-cli -- calcular casa.iees  # muestra su cuadro de cargas
cargo run -p ieestudio-cli -- memoria casa.iees   # escribe casa.pdf, la memoria de cálculo
cargo run -p ieestudio-app -- casa.iees           # abre la interfaz gráfica
cargo run -p ieestudio-cli -- excel casa.iees     # cuadro de cargas en Excel, en formato de entrega
cargo run -p ieestudio-cli -- dxf casa.iees       # unifilar en DXF R2010 con bloques (--r12: formato anterior)
```

Sin instalar Rust: en la página *Releases* del repositorio está el instalador
de Windows de cada versión. Además, cada compilación publica los ejecutables
`ieestudio` (línea de comandos) y `ieestudio-app` (interfaz gráfica) para
Windows y Linux, y el instalador, en la pestaña *Actions*, dentro de la
ejecución más reciente, en la sección *Artifacts*.

**En el navegador.** La misma aplicación corre en el navegador, sin instalar
nada, y se puede instalar como aplicación (PWA). Los proyectos se guardan en
el propio navegador y se descargan como `.iees`; nada se sube a un servidor.
`tools/sitio-web.sh` arma la página de ieestudio.com con la aplicación en
`/app`, y cada versión la adjunta como `IEEStudio-<versión>-sitio-web.zip`.
Ver [la decisión 0017](docs/decisions/0017-version-web.md).

Los proyectos se guardan con la extensión `.iees`. Por dentro son JSON
legible; también se pueden abrir archivos `.json` de versiones anteriores.

## Agentes de IA

`ieestudio mcp` es un servidor MCP (Model Context Protocol) por entrada y
salida estándar. Un agente puede pedir el proyecto de ejemplo, calcular un
proyecto o un circuito, escribir la memoria, el Excel o el DXF y consultar las
reglas con su cláusula. El instalador de Windows lo deja como
`ieestudio-cli.exe` en `%LOCALAPPDATA%\Programs\IEEStudio`; la configuración
del cliente (por ejemplo Claude Desktop) es, con tu usuario:

```json
{
  "mcpServers": {
    "ieestudio": {
      "command": "C:\\Users\\TU_USUARIO\\AppData\\Local\\Programs\\IEEStudio\\ieestudio-cli.exe",
      "args": ["mcp"]
    }
  }
}
```

El servidor nunca aprueba un proyecto: cada resultado lleva el veredicto en
tres niveles y la aprobación profesional queda pendiente.

## Organización

```
crates/ieestudio-core/         tipos, unidades, errores y validación; sin dependencias obligatorias
crates/ieestudio-rules/        perfiles normativos: tablas, parámetros y referencias
crates/ieestudio-electrical/   fórmulas: corriente, caída, conductor, protección, tierra, tubería
crates/ieestudio-project/      proyecto, cuadro de cargas, procedimiento, cálculo rápido, veredicto
crates/ieestudio-diagrams/     diagrama unifilar y DXF
crates/ieestudio-reports/      memoria de cálculo en PDF (Typst)
crates/ieestudio-exchange/     cuadro de cargas de ida y vuelta con Excel
crates/ieestudio-cli/          línea de comandos y servidor MCP
crates/ieestudio-app/          aplicación (egui) para escritorio y navegador
data/nom-001-sede-2012/        tablas, parámetros y cláusulas de la norma en CSV
fixtures/                      casos de referencia en CSV y proyectos de las auditorías
docs/                          arquitectura, metodología, fuentes normativas, decisiones y plan
assets/                        tipografía IBM Plex de la interfaz y de la memoria, e ícono
website/                       sitio ieestudio.com (HTML estático; ver website/README.md)
installer/                     instalador de Windows (Inno Setup)
tools/                         tablas de la norma, capturas, sitio, escena 3D y video
```

Detalles en [`docs/architecture.md`](docs/architecture.md). Para contribuir,
[`CONTRIBUTING.md`](CONTRIBUTING.md).

El motor no depende de ninguna interfaz, calcula con precisión completa y no
redondea pasos intermedios. Cuando una tabla no cubre un caso, devuelve un
error que explica qué falta en lugar de suponer un valor.

## Verificación

- Las tablas se validan por consistencia interna y se cotejaron contra una
  captura independiente. Ver [`data/nom-001-sede-2012/README.md`](data/nom-001-sede-2012/README.md).
- Cada cálculo tiene pruebas matemáticas, de referencia y normativas, y los
  casos de [`fixtures/engineering-cases/`](fixtures/engineering-cases/) se
  pueden revisar en una hoja de cálculo. Ver
  [`docs/engineering-methodology.md`](docs/engineering-methodology.md).
- Cada paso del procedimiento cita la cláusula de la norma; en el repositorio
  no hay texto de normas. Ver [`docs/normative-sources.md`](docs/normative-sources.md).
- El programa separa cálculo, verificación normativa y aprobación
  profesional, y nunca da la tercera.

## Code signing policy / Firma de código

Free code signing provided by [SignPath.io](https://about.signpath.io),
certificate by [SignPath Foundation](https://signpath.org). *(Solicitud en
trámite: mientras no se apruebe, los instaladores se publican sin firmar y
Windows muestra «Windows protegió su PC».)*

- Los instaladores de [Releases](https://github.com/JAAM08/IEEStudio/releases)
  se compilan en GitHub Actions a partir del código público de este
  repositorio; ningún binario se compila ni se sube a mano.
- Committers and approvers: [Juan Antonio Aguilar Martínez](https://github.com/JAAM08)
  (autor y responsable de aprobar cada versión firmada).
- Privacy policy: this program will not transfer any information to other
  networked systems unless specifically requested by the user or the person
  installing or operating it. IEEStudio no se conecta a internet ni recopila
  datos; los proyectos quedan solo en los archivos que guarda el usuario.

## Responsabilidad profesional

IEEStudio asiste el cálculo; no sustituye el criterio ni la firma de un
ingeniero. El programa distingue entre un cálculo matemático, una comprobación
normativa y una aprobación profesional, y esta última siempre es de quien
firma el proyecto. Las tablas incluidas son una transcripción de trabajo: la
fuente con validez oficial es la norma publicada en el Diario Oficial de la
Federación.

## Agradecimientos

Al Ing. Juan Carlos Vega Mendoza, cuyas hojas de cálculo de caída de tensión y
de tubería sirvieron como referencia de lógica y como casos de prueba.

## Licencia

Doble licencia, a tu elección: [MIT](LICENSE-MIT) o [Apache-2.0](LICENSE-APACHE).
