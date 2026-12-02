# 0042. Cuadro de cargas con catálogo por tablero

**Estado:** propuesta (2 de diciembre de 2026). Punto 8 de la lista
«Pendientes antes de FV» de Antonio, tercera etapa (cálculo, memoria,
**cuadro**, unifilar). Antonio eligió «Catálogo por tablero».

## Problema

El cuadro de cargas que se entrega en obra lleva una columna por tipo de
luminaria o contacto, con su potencia unitaria, y en cada circuito el número
de piezas. El programa solo guardaba la potencia total del circuito, y su
libro de Excel era de captura (una fila por circuito con sus datos) y de
resultados, no un cuadro para entregar.

## Decisión

1. **Catálogo por tablero.** `Panel.catalog` es la lista de tipos de carga
   del tablero: nombre, potencia por pieza (W) y tipo (alumbrado, contactos,
   motor…). `Circuit.pieces` dice cuántas piezas lleva de cada tipo, por su
   nombre.
2. **La potencia sale de las piezas.** Un circuito con piezas tiene como
   potencia la suma de las suyas; se recalcula al cambiar el catálogo o las
   piezas, al abrir el archivo y al importar de Excel, aunque el archivo o
   el libro traigan otra. Sin piezas la potencia se captura como antes (y
   al quitar todas, vuelve a quedar vacía: no se supone). Las piezas de un
   tipo que no está en el catálogo no suman; si ninguna lo está (un
   circuito copiado de otro tablero), el circuito conserva su potencia.
3. **El tipo de cada circuito sigue mandando en la demanda.** La demanda
   del artículo 220 se calcula con el tipo de carga del circuito, como
   hasta ahora. El tipo del catálogo sirve para el resumen de carga
   instalada por tipo.
4. **Excel en formato de entrega: el cuadro de la Casa del Jubilado.**
   Con el proyecto calculado, el libro empieza con el mismo formato del
   cuadro que se entregó para la Casa del Jubilado, Silao (revisado por
   Antonio):
   - «RESUMEN»: cuatro columnas (concepto, valor, unidad y criterio) con
     secciones en azul marino: carga instalada por tipo con su criterio de
     la norma, demanda máxima de cada tablero que sale de la fuente con el
     cálculo del artículo 220 y la corriente de su alimentador, los
     alimentadores de todos los tableros y la ruta crítica de caída de
     tensión con la caída total contra el límite.
   - Una hoja por tablero («TAB id»): título, renglón del proyecto, datos
     del tablero (sistema, barras, marca y modelo, carga, alimentación) y
     el cuadro con encabezados agrupados en tres renglones: «CARGAS
     (PIEZAS)» con cada tipo y su potencia por pieza, «TABLEROS DERIVADOS»
     con cada subtablero y su carga, potencia total y por fase (una
     columna «Fase» en un tablero de una fase), tensión, corriente nominal
     y corregida (Ic = Id / F.C.), ITM en «polos × A», factor de
     corrección, conductores de cobre en mm² (fase, neutro y tierra),
     longitud, temperatura de terminales, caída del tramo y tubo. La
     columna «Circ.» lleva la posición en el tablero. Al final, el total
     con el alimentador, el desbalance entre fases y las notas.
   - Arial, azul marino con letra blanca en los grupos, azul claro en las
     columnas, gris en los totales, bordes en todas las celdas, hoja
     horizontal tamaño carta ajustada al ancho y encabezados que se
     repiten al imprimir.
   - Las hojas de captura («Tableros», «Cuadro de cargas») y «Resultados»
     van después con el mismo estilo y se pueden volver a importar.

   Los valores son los que calculó el programa, no fórmulas: el libro es el
   entregable, no un cálculo paralelo que pueda contradecir a la memoria.
   Para eso `Run` guarda ahora el factor de corrección de la ampacidad y
   la temperatura de terminales.
5. **En la aplicación.** La ficha del tablero tiene la sección «Catálogo de
   cargas» (nombre, W, tipo; agregar y quitar; al cambiar un nombre se
   cambian las piezas). La ficha del circuito muestra «Piezas del catálogo»
   y la potencia como suma, sin editarla.
6. **MCP y línea de comandos.** El formato `.iees` lleva `catalog` y
   `pieces`; `exportar_excel` y `ieestudio excel` escriben el libro nuevo.

## Lo que el plan 1.0 pedía decidir

- **Convivencia con la captura directa en watts:** conviven. Un circuito
  sin piezas se captura en watts como siempre; con piezas, manda el
  catálogo.
- **Unidad de los conductores:** AWG/kcmil, la de todo el programa.
- **Regla de 180 VA por salida (220-14(i)):** el catálogo no la aplica; la
  potencia de cada pieza es la que se captura. El campo «Salidas» de los
  circuitos de contactos sigue igual.

## Consecuencias

- Un proyecto sin catálogo escribe el mismo archivo que antes (los campos
  vacíos no se escriben) y su cuadro de Excel no lleva columnas de piezas.
- La importación de Excel no lee las piezas: se capturan en la aplicación
  o en el `.iees`. Queda pendiente si se necesita.
- La memoria no cambia: su cuadro sigue por circuito.
- Pruebas: `ieestudio-project/tests/catalogo_cargas.rs` y
  `el_cuadro_de_entrega_lleva_el_catalogo_y_lo_calculado` en
  `ieestudio-exchange/tests/excel_cases.rs`.
