# 0043. Unifilar en hoja de papel, textos sin cortar y DXF R2010 con bloques

**Estado:** propuesta (2 de diciembre de 2026). Punto 6 de la lista
«Pendientes antes de FV» de Antonio («Hoja, escala, referencias multilínea y
bloques DXF»), cuarta etapa. Es la «fase 3» del unifilar en el plan 1.0.

## Decisión

1. **Hoja de papel.** `info.plan_sheet` elige la hoja del plano, siempre
   horizontal: carta, doble carta, 90 × 60 cm, 120 × 90 cm, A1 o A0. Sin
   elegir, el plano mide lo que el dibujo, como hasta ahora. Con hoja, el
   dibujo completo (diagrama, simbología, notas y cajetín) se escala por
   igual, se centra y lleva el marco a 10 mm del borde; las unidades quedan
   en milímetros de la hoja, el SVG mide lo que la hoja y el DXF se imprime
   a 1:1. Se elige en la ficha de la memoria («Plano unifilar»).
2. **Escala.** Un unifilar no tiene escala de medida: el cajetín dice
   «ESCALA: SIN ESCALA» y, con hoja, «HOJA: Doble carta (432 × 279 mm)».
   Si en la hoja elegida el texto más chico queda de menos de 1.5 mm de
   alto, la exportación lo avisa y pide una hoja mayor (aplicación, línea de
   comandos y MCP).
3. **Textos sin cortar.** El cajetín acomoda cada dato en los renglones que
   necesite (antes se cortaba a 36 caracteres) y el nombre de cada circuito
   o subtablero va en dos renglones de 24 caracteres antes de recortarse.
4. **DXF R2010 con bloques.** `Diagram::to_dxf` escribe AC1024 con:
   - Cada símbolo como bloque: `IEE-ITM` (interruptor), `IEE-TABLERO`,
     `IEE-TRANSFORMADOR`, `IEE-MEDIDOR`, `IEE-ALUMBRADO`, `IEE-CONTACTO`,
     `IEE-MOTOR`, `IEE-AIRE`, `IEE-APARATO`, `IEE-COCINA` e `IEE-CARGA`,
     insertados en la capa `VF-SIMBOLOS`.
   - Atributos invisibles que se editan con ATRED/EATTEDIT y se extraen con
     EXTRAERDATOS: en los interruptores ID, ITM y CALIBRE; en las cargas ID,
     DESCRIPCION y POTENCIA; en los subtableros ID, NOMBRE y CARGA; en los
     transformadores KVA. Los textos visibles del diagrama siguen como
     textos: los atributos son los datos del símbolo, no su rótulo.
   - Trazos como polilíneas con grosor de línea por capa (barras 0.50 mm,
     trazos 0.25 mm, notas 0.18 mm), texto en UTF-8 con estilo Arial,
     unidades en milímetros (`$INSUNITS` 4) y límites de la hoja.
   - `Diagram::to_dxf_r12` conserva el formato anterior (R12, sin bloques)
     para programas que no leen R2010: `ieestudio dxf … --r12` y `version:
     "R12"` en el MCP.
5. **Validación.** Los DXF se revisaron con ezdxf 1.4 (auditoría sin errores
   ni correcciones) y se dibujaron con su motor para verlos. Falta abrirlos
   en AutoCAD: lo hace Antonio antes de aceptar esta decisión.

## Pendiente

- Diagramas grandes en varias hojas con referencias de continuidad: hoy un
  proyecto con muchos subtableros queda alto y en una hoja horizontal chica
  su texto no se lee (lo avisa).
- PDF del plano independiente de la memoria.
- Detalle de la fuente (apartarrayos, cortacircuitos, base de medición,
  interruptor general, conductor de acometida) y el cotejo de símbolos con
  la NMX-J-136-ANCE-2019.
