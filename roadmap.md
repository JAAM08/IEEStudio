# Estado y pendientes

## Hecho

- Tablas de la NOM-001-SEDE-2012 en CSV, validadas y cotejadas contra una
  captura independiente; referencias y parámetros del perfil en datos.
- Motor: corriente, caída de tensión, conductor, interruptor, puesta a tierra
  y tubería, con pruebas matemáticas, de referencia y normativas, y casos de
  ingeniería en `fixtures/`.
- Proyecto con subtableros, cuadro de cargas, caída acumulada, procedimiento
  paso a paso con referencias y veredicto en tres niveles.
- Cálculo rápido de un circuito con recomendaciones.
- Diagrama unifilar automático.
- Memoria de cálculo y hoja de cálculo rápido en PDF.
- Aplicación de escritorio con paneles acoplables, espacios de trabajo,
  navegador del proyecto, propiedades en Datos / Resultados / Normativa,
  vista previa de la memoria y preferencias guardadas; línea de comandos con
  salida JSON.
- Integración continua en Windows y Linux que publica los ejecutables.
- Motores y motocompresores (artículos 430 y 440): corriente por tabla,
  conductor, interruptor, sobrecarga, placa de equipos de aire acondicionado y
  alimentadores con motores (ver la decisión 0011). También en el cálculo
  rápido. Interruptor fijado por el usuario en cualquier tramo.
- Carga de los alimentadores según el artículo 220: tipo de inmueble, áreas
  por tablero, mínimas de alumbrado y de contactos, y factores de demanda por
  grupo (ver la decisión 0012).
- Cortocircuito retirado del programa (decisión 0018): la capacidad
  interruptiva queda fuera de alcance y el veredicto lo dice como «Conforme
  en lo evaluado».
- Datos de la obra en la memoria (cliente, ubicación, revisión, responsable
  y cédula) y cuadro de cargas de ida y vuelta con Excel (decisión 0014).
- Transformadores de 600 V o menos dentro del proyecto: tensión por tablero,
  primario y secundario dimensionados con la capacidad del transformador,
  protección de la Tabla 450-3(b) y caída desde el secundario (decisión 0016).
- Conductor al electrodo de puesta a tierra de la acometida (Tabla 250-66,
  con el área equivalente de los paralelos) y balanceo automático de fases
  por tablero (todas las combinaciones hasta 10 circuitos; búsqueda local
  arriba de eso), que se puede deshacer.
- Servidor MCP para agentes de IA (`ieestudio mcp`): proyecto de ejemplo,
  cálculo de proyecto y de un circuito, memoria, Excel, DXF y reglas.
- Unifilar en DXF (R12, en capas) y botón para pasar un cálculo rápido al
  tablero seleccionado.
- Deshacer y rehacer (Ctrl+Z, Ctrl+Y). Conductores en paralelo propuestos
  por el programa, un juego por tubo (decisión 0015).
- Instalador de Windows (Inno Setup) con ícono, accesos directos y la
  extensión `.iees`; una etiqueta `v*` publica la versión en GitHub. El
  programa abre el último proyecto usado y recuerda los recientes.
- La aplicación completa en el navegador (WebAssembly), instalable como PWA y
  sin internet, y la página de ieestudio.com que la publica en `/app`
  (decisión 0017). El programa avisa en pantalla si no puede arrancar, en
  escritorio y en el navegador.

- Rediseño de la interfaz, fase 1 (decisión 0019): pantalla de inicio,
  encabezado del tablero, barra contextual, trazabilidad visible en
  Resultados, valores heredados en gris y paleta de comandos (Ctrl+K).
- Vista guiada en cinco pasos como vista de omisión (decisión 0020):
  Proyecto, Tableros, Circuitos, Revisar y Memoria; la vista avanzada con
  paneles queda a un clic.
- Agregar circuito por tipo de carga (decisión 0021): «¿Qué vas a
  conectar?» con motor y aire acondicionado a la vista, ficha que pide
  primero los datos del equipo, símbolos por tipo y aviso en Revisar cuando
  un circuito parece motor o aire acondicionado.
- Unifilar con el formato de un plano (decisión 0022): bloques de acometida,
  transformador, alimentadores y protecciones, recuadro y encabezado de cada
  tablero, símbolos por carga, subtableros abajo, filas, y modos Revisión y
  Plano con simbología, notas y cajetín.
- Capacidad interruptiva con la falla estimada por bus infinito (decisión
  0023): dato de la suministradora o subestación, tolerancia de la
  impedancia, aportación de motores a la vista, «cumple con un método
  conservador» o «no concluyente»; datos de catálogo de acometida,
  subestación, transformadores, tableros e interruptores, y posiciones
  propuestas en el tablero.
- Sistema y conexión coherentes (decisión 0024): el sistema decide qué
  conexiones existen, el cálculo rechaza las imposibles, la interfaz solo
  ofrece las que hay con su tensión, las fases se eligen con botones y no se
  preguntan cuando están determinadas, y los proyectos guardados con una
  combinación imposible se corrigen con un botón.
- Estados claros (decisión 0025): el estado de cada circuito es el de su
  cálculo, la capacidad interruptiva es una verificación por tablero con su
  dato a la mano, y el número de pendientes es el mismo en todas las
  pantallas. La tabla de circuitos y la barra de pasos caben sin cortarse.
- Unifilar a pantalla completa en la vista guiada, desde Revisar y Memoria,
  con Revisión / Plano y exportar; el dibujo se guarda entre cuadros y solo
  se rehace cuando el proyecto cambia.
- Auditoría del motor de falla (decisiones 0026, 0027 y 0028): cada dato en su
  nivel y sin valores supuestos; estados Válido, No concluyente, Sin evaluar
  y Dato inválido con «Cómo se obtuvo»; motores según su ubicación, a través
  de la impedancia de su transformador; estudio por partes; avisos de
  transformador capturado dos veces con confirmación. Informe en
  `auditoria-modelo-y-falla.md`.
- Pendientes de esa auditoría (decisión 0033): la conexión del secundario
  sale de su topología declarada (17); circuitos y alimentadores nuevos
  nacen sin potencia ni longitud y 0 m es dato inválido, formato 6 (19). Los
  cuatro estados en cada verificación de los tramos (20) quedan para el
  rediseño de interfaz.
- Auditoría independiente de Fable (`auditoria-fable-pr11.md`): aprobado con
  observaciones H-01 a H-18. Plan de trabajo hacia la 1.0 en `plan-1.0.md`.
- Etapa 0 del plan: cada hallazgo de las dos auditorías tiene un caso
  reproducible (`tools/auditoria.sh`, `etapa-0-linea-base.md`) y las
  decisiones D-1 a D-8, analizadas en `decisiones-pendientes-d1-d8.md`, quedaron
  aprobadas en la decisión 0029.
- Rediseño 2026, etapa R1 (`rediseno-2026-r1-linea-base.md`): Revisar ya no
  se cierra en ventanas angostas y los paneles de los pasos pasan abajo
  cuando no caben; la versión web nueva llega completa y avisa para recargar;
  capturas en cinco tamaños (`tools/capturas.sh`) y mediciones de la vista
  previa de la memoria y del teclado del teléfono.
- Rediseño 2026, etapa R2 (`rediseno-2026-r2-sistema-visual.md`): sistema
  visual nuevo con amarillo eléctrico, azul técnico y morado lavanda sobre
  obsidiana y grafito, en tema oscuro y claro; etiquetas de estado uniformes
  y esquinas en tres medidas. Sin cambios de cálculo.
- Rediseño 2026, etapa R3 (`rediseno-2026-r3-marco-unico.md`): un solo
  marco en escritorio, sin modo guiado ni avanzado: barra superior con las
  cinco vistas, navegador e inspector fijos, procedimiento en un panel
  inferior, cálculo rápido flotante y «Siguiente» en la barra de estado.
- Rediseño 2026, etapa R4 (`rediseno-2026-r4-captura-unificada.md`): vista
  Proyecto con resumen, tabla de tableros y cuatro bloques de captura; un
  cuadro con juegos «Esencial» y «Completo» y filtro «Pendientes»; un árbol
  con «Agregar»; una ficha con lo que no cumple, su arreglo y los ajustes
  manuales; verificación de capacidad interruptiva con confirmación;
  importación de Excel en tres pasos.
- Rediseño 2026, etapa R4.5 (`rediseno-2026-r4-5-lenguaje-visual.md` y
  `sistema-visual.md`): lenguaje visual para todo IEEStudio con escala
  tipográfica de cinco tamaños, retícula de 4 y 8 px, tres superficies con
  sombra solo en lo flotante, barra de vistas en cápsula, navegador integrado
  al cromo, ficha en grupos de campos y barra de estado discreta. Obligatorio
  para R5, R6 y R7.
- Rediseño 2026, etapa R5 (`rediseno-2026-r5-unifilar-y-memoria.md`):
  Memoria convierte en imagen solo las páginas a la vista (seis como mucho),
  así el proyecto de 522 páginas abre con 553 MiB en vez de más de 5.4 GB;
  ficha de Memoria a la derecha con firma, «Antes de entregar» y
  exportaciones en grupos de campos; unifilar con controles flotantes en
  cápsula, zoom con Ctrl y la rueda o pellizco sobre el cursor, arrastre, y
  sin dibujar lo que queda fuera de la ventana.
- Rediseño 2026, etapa R6 (`rediseno-2026-r6-tablet-y-telefono.md`):
  pantalla de inicio con dos experiencias, «Proyecto completo» y «Cálculo
  rápido» (esta en su propia pantalla, sin proyecto); teléfono con barra
  inferior, listas de tableros y circuitos, ficha a pantalla completa y hoja
  inferior en el unifilar; tableta con el cuadro completo y cajones para el
  navegador y la ficha; modo táctil de 44 px. Navegación y desplazamiento
  validados con toques en Chromium con un teléfono emulado.
- Rediseño 2026, etapa R7 (`rediseno-2026-r7-retiro-y-cierre.md` y decisión
  0034): Revisar rehecha con la ficha al lado (cajón en tableta, pantalla
  completa en teléfono), contadores y lista armada una vez por cambio; se
  retiran `guided.rs`, `egui_dock`, las opciones de línea de comandos de
  antes y el aviso de «pantallas grandes»; repaso final del sistema visual;
  capturas y texto nuevos de la guía del sitio; tabla final de rendimiento.
  Con esto termina el rediseño 2026.
- Rediseño de ieestudio.com (decisión 0036): portada con un tablero en 3D
  del proyecto de ejemplo y su simbología, presentación del programa con
  capturas reales nuevas en escritorio y teléfono, herramientas con dibujo
  propio, flujo de trabajo, hojas reales de la memoria, documentación,
  comunidad con versiones y cambios de GitHub, y descarga. Sin fotografías de
  stock. Sin cambios en la aplicación ni en el cálculo.
- Mantenimiento después del rediseño del sitio: capturas del README al día
  (escritorio y teléfono), código sin uso retirado (dos funciones públicas que
  nadie llamaba, la rama de la vista guiada que quedaba en la ficha del
  circuito, un parámetro y un campo de preferencias de etapas anteriores) y
  `.gitattributes` para que GitHub cuente solo el Rust del programa. Sin
  cambios en el cálculo ni en lo que muestra la interfaz.

- Mínima de alumbrado con el área total en el general, reparto de área por
  alumbrado y caída de tensión con la carga capturada (decisión 0037, PR #35).
- Corrección de cálculo y datos de diciembre de 2026 (decisión 0038):
  corriente de la fase más cargada en alimentadores desbalanceados de dos y
  tres fases; factor de potencia inválido rechazado antes de sumar la carga
  (BT-01); superficie de 0 m², negativa o no numérica tratada como dato
  inválido y no como área capturada, y tableros marcados «No atiende
  superficie de piso». Casos de `fixtures/` revisados por Juan Antonio
  Aguilar Martínez (48 de 48).
- Etapa de cálculo antes de la beta (decisión 0040): capacidad de barras
  contra el interruptor que protege el tablero (408-36); base de 250-122(b)
  sin la caída de tensión (la base ya era correcta, salvo cuando ningún
  calibre cumplía la caída); fase más cargada en el secundario de los
  transformadores; caída de 1F-3H con la corriente del neutro.
- Terminales marcadas para 75 °C en circuitos de 100 A o menos
  (110-14(c)(1)(a)(4), decisión 0039): por proyecto, por tramo y en el
  cálculo rápido; el procedimiento y la memoria lo dicen.
- Memoria más profesional (decisión 0041): portada, índice, capítulos
  numerados y anexos; membrete, logo e imágenes guardados en el `.iees`;
  referencias en gris; un ejemplo desarrollado por tipo de tramo y el
  procedimiento completo como anexo opcional (Casa del Jubilado: de 55 a
  22 páginas con membrete, croquis y anexo de falla).
- Cuadro de cargas con catálogo por tablero (decisión 0042): tipos de carga
  con su potencia por pieza, piezas por circuito y potencia sumada; Excel
  en formato de entrega con resumen y una hoja por tablero.
- Unifilar fase 3 (decisión 0043): hoja de papel (carta, doble carta,
  90 × 60, 120 × 90, A1, A0) con marco y cajetín «sin escala»; cajetín y
  nombres en varios renglones; DXF R2010 con bloques y atributos (R12 sigue
  con `--r12`).
- Motores sin placa (decisión 0044): caída con la corriente de operación de
  una ficha técnica (corriente o watts) y relevador de sobrecarga como
  ajuste en obra, contado aparte en el dictamen.
- Caída con la acometida y con la resistencia a la temperatura de las
  terminales de cada tramo (decisión 0045), como la hoja de caída de
  Antonio.

## Pendiente, en orden

Estado real de las auditorías (línea base en `etapa-0-linea-base.md`): de la
de Fable, H-01, H-02, H-03, H-04, H-07, H-08 a H-18 y la conexión de H-05
están corregidos; **H-06 sigue en pausa por decisión** (D-5) y **H-05
conserva pendiente el cotejo de impedancias** con la NMX-J-116-ANCE-2017.
No se vuelve a programar una corrección de esa lista sin demostrar antes con
una prueba que el defecto existe hoy.

### Requisitos para la beta

La beta es la primera versión cuyo cálculo se puede usar para un proyecto
real con revisión normal del ingeniero. Requiere:

0. Alcance de cálculo congelado: el de la versión 1.0 (abajo). Desde la beta
   solo entran correcciones y lo que ya está en esta lista; un cálculo nuevo
   (fotovoltaico, media tensión) espera a la 1.0.
1. Casos de `fixtures/` revisados por un ingeniero (`reviewed_by`). **Hecho**:
   48 de 48.
2. Ningún error conocido del lado inseguro en el alcance de la 1.0. **Hecho**
   con la decisión 0038; cualquier hallazgo nuevo de ese tipo la detiene.
3. Prueba con un proyecto real contra su memoria original. **Hecho** con la
   Casa del Jubilado, Silao (diciembre de 2026): coincidieron cargas por
   fase y caídas de los circuitos derivados; las diferencias se explicaron y
   llevaron a las decisiones 0037 y 0038.
4. Cotejo de la tabla de impedancias de transformadores con la
   NMX-J-116-ANCE-2017 (H-05). **Pendiente**: la fuente sigue provisional;
   mientras tanto la capacidad interruptiva lo dice en la memoria.
5. Este documento al día y las notas de la versión publicadas cuando Antonio
   lo autorice.

### Cálculo

- Caída de tensión con la corriente del neutro en sistemas trifásicos
  desbalanceados (1F-3H ya la considera, decisión 0040).
- Decidir si la 0037 debe venir encendida en los proyectos nuevos.

### Rendimiento

- Composición de la memoria en segundo plano: Typst se compone hoy desde el
  dibujo de la interfaz (`panels/report.rs`) y bloquea la ventana 1.3 s en
  escritorio y 2.9 s en el navegador con 522 páginas. No se recompone en
  cada tecla, pero sigue bloqueando mientras compone. Importará más con
  memorias más complejas; no detiene el módulo fotovoltaico.
- Tamaño del `.wasm` (50.8 MB).

### Unifilar

- Diagramas grandes en varias hojas con referencias de continuidad; PDF del
  plano independiente. Abrir el DXF R2010 en AutoCAD (decisión 0043).
- Detalle de la fuente: apartarrayos, cortacircuitos, tipo de transformador,
  base de medición, interruptor general y conductor de acometida.
- Confirmar con la NMX-J-136-ANCE-2019 los símbolos (cotejados con la
  edición 2007). Agregar la tabla de transformadores tipo pedestal
  (NMX-J-285).

### Interfaz y publicación

- Unifilar en el navegador y cadena de publicación (versión visible,
  actualización del service worker, imágenes del sitio).
- Probar la interfaz en un teléfono y una tableta reales, iOS Safari incluido
  (lista en la sección 9 de `rediseno-2026-r7-retiro-y-cierre.md`).
- Rehacer el video de la guía del sitio con la interfaz nueva.
- Por decidir: editar celdas directo en la tabla y plantillas de circuito.

Alcance de la versión 1.0: instalaciones residenciales, comerciales e
industriales en baja tensión, con motores.

## Después de la 1.0

Acometida y transformadores en media tensión (Tabla 450-3(a)); lo que
falta del artículo 220 (estufas y secadoras, calefacción, neutro del
alimentador, métodos opcionales); charola; sistemas fotovoltaicos y otros
perfiles normativos.

## Suite eléctrica

Programas aparte, reimplementados desde las normas públicas (decisión 0018):

- **Cortocircuito**: falla trifásica y de fase a tierra, coordinación de
  protecciones. Al existir, IEEStudio importará la corriente de falla de cada
  tablero para volver a verificar la capacidad interruptiva (110-9).
- **Malla de tierras**: sistemas de tierra y potenciales de paso y contacto.
