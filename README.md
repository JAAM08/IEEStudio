# Registro de decisiones

Cada archivo registra una decisión: el contexto, lo que se decidió y sus
consecuencias. Una decisión no se cambia editando su archivo: se escribe una
nueva que la sustituye y se marca la anterior como «Sustituida por».

| Núm. | Decisión | Estado |
| --- | --- | --- |
| 0001 | [Rust y motor independiente de la interfaz](0001-rust-y-arquitectura.md) | Aceptada |
| 0002 | [Interfaz con egui](0002-interfaz-egui.md) | Aceptada |
| 0003 | [Proyecto en un archivo JSON](0003-archivo-json.md) | Aceptada |
| 0004 | [Licencia doble MIT o Apache-2.0](0004-licencia.md) | Aceptada |
| 0005 | [Criterios de cálculo](0005-criterios-de-calculo.md) | Aceptada |
| 0006 | [Memoria en PDF con Typst](0006-memoria-typst.md) | Aceptada |
| 0007 | [Unifilar como trazos independientes del dibujo](0007-unifilar.md) | Aceptada; ampliada por 0022 |
| 0008 | [Reglas y referencias normativas separadas](0008-referencias-normativas.md) | Aceptada |
| 0009 | [Veredicto en tres niveles](0009-veredicto.md) | Aceptada |
| 0010 | [Interfaz por paneles acoplables y espacios de trabajo](0010-interfaz-profesional.md) | Sustituida por 0034 |
| 0011 | [Motores y motocompresores](0011-motores.md) | Aceptada |
| 0012 | [Carga de los alimentadores según el artículo 220](0012-carga-articulo-220.md) | Aceptada |
| 0013 | [Cortocircuito y capacidad interruptiva](0013-cortocircuito.md) | Sustituida por 0018 |
| 0014 | [Cuadro de cargas de ida y vuelta con Excel](0014-excel.md) | Aceptada |
| 0015 | [Conductores en paralelo propuestos por el programa](0015-paralelos.md) | Aceptada |
| 0016 | [Transformadores dentro del proyecto](0016-transformador.md) | Aceptada; cortocircuito retirado por 0018 |
| 0017 | [La aplicación en el navegador](0017-version-web.md) | Aceptada |
| 0018 | [El cortocircuito sale de IEEStudio y pasa a la suite](0018-cortocircuito-fuera-de-alcance.md) | Aceptada; ampliada por 0023 |
| 0019 | [Rediseño de la interfaz, fase 1: escritorio](0019-rediseno-fase-1.md) | Antecedente de 0034 |
| 0020 | [Vista guiada en cinco pasos](0020-flujo-guiado.md) | Sustituida por 0034 |
| 0021 | [Agregar un circuito eligiendo primero qué se conecta](0021-agregar-por-tipo-de-carga.md) | Aceptada |
| 0022 | [El unifilar con el formato de un plano eléctrico](0022-unifilar-como-plano.md) | Aceptada |
| 0023 | [Capacidad interruptiva con la falla estimada por bus infinito](0023-falla-por-bus-infinito.md) | Aceptada; motores y datos incompletos corregidos por 0028 |
| 0024 | [El sistema decide qué conexiones existen](0024-sistema-y-conexion.md) | Aceptada |
| 0025 | [El estado de un circuito es el de su cálculo; la capacidad interruptiva se revisa por tablero](0025-estado-propio-y-capacidad-interruptiva-por-tablero.md) | Aceptada |
| 0026 | [Fuente única de datos eléctricos y propagación por la topología](0026-fuente-unica-y-topologia.md) | Aceptada |
| 0027 | [Estados de evaluación, resultados parciales y trazabilidad](0027-estados-y-trazabilidad.md) | Aceptada; por ahora en el estudio de falla |
| 0028 | [Contribución de motores y propagación de la corriente de falla](0028-motores-y-propagacion-de-la-falla.md) | Aceptada; aclarada por 0029 |
| 0029 | [Alcance y criterios de la revisión de capacidad interruptiva (D-1 a D-8)](0029-alcance-y-criterios-de-la-capacidad-interruptiva.md) | Aceptada; se implementa en la etapa 1 |
| 0030 | [Topología declarada y coherencia de conexiones (H-04, H-05)](0030-topologia-declarada-y-coherencia-de-conexiones.md) | Aceptada; N-1 a N-3 en pausa |
| 0031 | [Falla en cada tablero descontando los conductores (punto a punto)](0031-falla-en-cada-tablero-punto-a-punto.md) | Aceptada; implementada en la etapa 1F |
| 0032 | [Cálculo de cortocircuito opcional por proyecto](0032-calculo-de-cortocircuito-opcional.md) | Aceptada |
| 0033 | [Conexión del secundario, datos de captura y estados de los tramos (pendientes 17, 19 y 20)](0033-secundario-captura-y-estados.md) | Aceptada; 17 y 19 implementados, 20 diferido al rediseño |
| 0034 | [Un solo marco adaptativo para escritorio, tableta y teléfono](0034-marco-unico-adaptativo.md) | Aceptada; implementada en el rediseño 2026 (R1 a R7) |
| 0035 | [Tubería compartida con conductores de otros circuitos](0035-tuberia-compartida.md) | Aceptada; implementada en la fase 0.1 |
| 0036 | [Rediseño de ieestudio.com: sitio estático, escena 3D propia y solo imágenes reales](0036-sitio-web-rediseno.md) | Aceptada; implementada en el PR #33 |
| 0037 | [Carga mínima de alumbrado con el área total y caída con la carga capturada](0037-minima-de-alumbrado-y-caida-con-carga-capturada.md) | Aceptada; implementada en el PR #35 |
| 0038 | [Corriente de la fase más cargada y datos inválidos de carga y área](0038-fase-mas-cargada-y-datos-invalidos.md) | Propuesta |
| 0039 | [Terminales marcadas para 75 °C](0039-terminales-de-75c.md) | Propuesta |
| 0040 | [Barras, base de 250-122(b), secundarios y neutro en 1F-3H](0040-etapa-calculo-beta.md) | Propuesta |
| 0041 | [Memoria más profesional: portada, índice, membrete e imágenes](0041-memoria-profesional.md) | Propuesta |
| 0042 | [Cuadro de cargas con catálogo por tablero](0042-cuadro-de-cargas-con-catalogo.md) | Propuesta |
| 0043 | [Unifilar en hoja de papel, textos sin cortar y DXF R2010 con bloques](0043-unifilar-hoja-y-bloques.md) | Propuesta |
| 0044 | [Motores sin placa: caída con la corriente de operación y relevador como ajuste en obra](0044-motores-sin-placa.md) | Propuesta |
| 0045 | [Caída con la acometida y con la resistencia a la temperatura de las terminales](0045-acometida-y-resistencia-por-terminales.md) | Propuesta |

El estado del proyecto y lo pendiente están en `../roadmap.md`. Las auditorías del
PR #11 están en `../auditoria-modelo-y-falla.md` (Opus) y
`../auditoria-fable-pr11.md` (Fable); el análisis de las decisiones D-1 a D-8,
en `../decisiones-pendientes-d1-d8.md` (resueltas en la 0029).
