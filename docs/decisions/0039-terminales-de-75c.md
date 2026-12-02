# 0039. Terminales marcadas para 75 °C

**Estado:** propuesta (2 de diciembre de 2026). La pidió Antonio después de
que el circuito de salida del inversor de la Casa del Jubilado, Silao (48 A
continuos, 60 A de diseño), saliera con 4 AWG en vez del 6 AWG del proyecto.

## Contexto

110-14(c)(1) pide, en circuitos de 100 A o menos y calibres de 14 a 1 AWG,
la columna de 60 °C de la Tabla 310-15(b)(16), salvo que el equipo esté
marcado para conductores de mayor temperatura; 110-14(c)(1)(a)(4) permite la
de 75 °C cuando el equipo está listado e identificado para ella. Casi todos
los interruptores termomagnéticos y muchos equipos actuales lo están.

El motor ya aceptaba la temperatura de terminales como dato
(`SizingInput::terminal_rating`), pero el proyecto y el cálculo rápido
siempre le pasaban `None`: no había forma de declararlo. El resultado es
conservador, pero obliga a subir calibres que la norma permite conservar: el
6 AWG del inversor (65 A a 75 °C) salía «no cumple» por 55 A a 60 °C.

## Decisión

- **Por proyecto** (`settings.terminals_75c`, «Equipo con terminales de
  75 °C» en Criterios de diseño): todos los tramos de 100 A o menos usan la
  columna de 75 °C. Apagado por omisión: la regla de siempre.
- **Por tramo** (`overrides.terminals_75c`, «Terminales» en la ficha del
  circuito o del alimentador): «Las del proyecto», «Regla de 110-14(c)» o
  «Marcadas para 75 °C». Sirve para el caso contrario también: un proyecto
  en 75 °C con un equipo viejo marcado solo para 60 °C.
- **Cálculo rápido** (`terminals_75c` en `QuickInput`, casilla en la
  pantalla y campo del MCP).
- Nunca se pasa del aislamiento: con TW (60 °C) sigue la columna de 60 °C.
  Arriba de 100 A no cambia nada: ya es 75 °C.
- El procedimiento de «Ampacidad del conductor» dice que las terminales de
  75 °C las declaró el usuario y que hay que verificarlo en la placa del
  interruptor y del equipo de los dos extremos. La memoria lo dice en sus
  criterios de diseño.
- Los ajustes solo se escriben cuando cambian.

## Pruebas

`tests/terminals_75c.rs` (Tabla 310-15(b)(16), cobre): 60 A de diseño con
6 AWG pasa de 4 AWG (regla) a 6 AWG (65 A a 75 °C); el tramo manda sobre el
proyecto en los dos sentidos; TW sigue en 60 °C; arriba de 100 A sin cambio;
cálculo rápido de 55 A a 65 A; los ajustes solo se escriben cuando cambian.
