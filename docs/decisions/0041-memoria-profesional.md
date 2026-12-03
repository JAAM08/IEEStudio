# 0041. Memoria más profesional: portada, índice, membrete e imágenes

**Estado:** propuesta (2 de diciembre de 2026). Puntos 9 a 12 de la lista
«Pendientes antes de FV» de Antonio, segunda etapa (Cálculo, **memoria**,
cuadro, unifilar).

## Problema

La memoria de la Casa del Jubilado salía de 55 páginas contra unas 24 de la
memoria hecha a mano; las referencias a la norma iban en amarillo y se
confundían con advertencias; no había portada, índice, membrete ni forma de
agregar imágenes, y el documento traía notas sobre lo que el programa hace o
no hace que no son del proyecto.

## Decisión

1. **Estructura de memoria de cálculo.** Portada (logo, título, datos de la
   obra, responsable, lugar y fecha), hoja de la empresa si hay membrete,
   índice y capítulos numerados: Introducción (descripción, objetivo,
   normatividad aplicable, datos del suministro y criterios), Cálculo de la
   carga, Conductores, protecciones y canalizaciones, Caída de tensión,
   Puesta a tierra, Corriente de falla y capacidad interruptiva (si se
   calcula), Conclusiones con el dictamen y las firmas. Después, anexos con
   letra: diagrama unifilar, imágenes, cálculo de la corriente de falla y,
   si se pide, el procedimiento de cada tramo.
2. **Extensión «como la memoria hecha a mano».** Tablas resumen y **un
   ejemplo desarrollado por tipo de tramo** (alimentador principal,
   alimentador de subtablero, circuito derivado con la mayor caída
   acumulada y motor). El procedimiento de todos los tramos pasa a un anexo
   opcional (`info.full_procedure`, «Procedimiento de cada tramo como
   anexo»). La Casa del Jubilado baja de 55 a 22 páginas, con su membrete,
   un croquis y el anexo de falla.
3. **Anexo de la corriente de falla, compacto.** Siempre que se calcula: el
   método, el punto de conexión y cada barra, sin repetir los pasos que son
   iguales a los de otra barra (la misma fuente, el mismo transformador). De
   cada verificación de capacidad interruptiva queda el resultado y lo que
   falta por resolver; los datos, hipótesis y la lista de interruptores van
   solo con el procedimiento completo.
4. **Colores.** Azul institucional (#1F497D) para títulos y encabezados de
   tabla, verde/rojo/ámbar solo para los estados (cumple, no cumple, revisar).
   Las referencias a la norma van en gris itálica: ya no parecen avisos.
5. **Membrete y logo dentro del `.iees`.** `ProjectInfo` suma empresa,
   domicilio, contacto, descripción, logo e imágenes. Las imágenes se guardan
   en base64 en el archivo (PNG o JPEG, hasta 1.5 MB cada una) para que el
   proyecto viaje completo. Los campos vacíos no se escriben: un proyecto sin
   membrete guarda el mismo archivo que antes y los archivos anteriores abren
   igual (no cambia `format_version`).
6. **Imágenes en anexos.** Croquis, planos o fotos con su título, una por
   página. Typst las lee de memoria por nombre (`logo.png`, `imagen-N.jpg`):
   no se escriben archivos temporales ni se recomprimen; el costo es solo el
   del tamaño de la imagen.
7. **Solo el proyecto.** La memoria deja fuera las notas sobre el alcance del
   programa. Lo que no se revisó aparece como observación del proyecto (por
   ejemplo, la capacidad interruptiva cuando el cortocircuito está apagado,
   decisión 0032) y no como explicación de cómo trabaja la aplicación.
   El dictamen de tres niveles (0038) y los avisos de cargas que parecen
   motor (H-03) se conservan en Conclusiones.

8. **Voz de documento del proyecto (revisión de Antonio).** La memoria la
   entrega y la firma el ingeniero: no se dirige a quien captura ni habla
   del programa. Los textos de los pasos y avisos que antes decían «Fijado
   por ti», «carga capturada», «Propuesto por IEEStudio», «mínimo del
   usuario» o «el programa no la emite» se escriben como hechos del
   proyecto («Interruptor indicado en el proyecto», «carga conectada»,
   «Se usan conductores en paralelo», «mínimo del proyecto»). Estos
   textos también se ven así en la aplicación. En la memoria, además, se
   quitan las citas a decisiones de diseño («(decisión 0031)») y los avisos
   de datos pendientes se dicen sin imperativos («falta confirmar su
   tipo» en lugar de «confirma que es otra carga o cámbiala de tipo»). El
   pie de página sin membrete lleva el título de la memoria, no el nombre
   del programa.

## Consecuencias

- La ficha del proyecto tiene las secciones «Empresa y membrete»,
  «Contenido» e «Imágenes de los anexos».
- La línea de comandos y el MCP generan la misma memoria; las pruebas de
  auditoría (`auditoria_salidas.rs`, `fase0_salidas.rs`) siguen pasando con
  el cálculo de falla en su anexo.
- `pdf_cases.rs` ya no espera el procedimiento de C-02 en la memoria corta,
  sino en la que pide el anexo completo.
- Pruebas nuevas: `ieestudio-project/tests/memoria_datos.rs` y
  `ieestudio-reports/tests/memoria_formato.rs`.
- Pendiente: composición de Typst en segundo plano (sin cambio) y la
  plantilla de cuadro de cargas (etapa 3).
