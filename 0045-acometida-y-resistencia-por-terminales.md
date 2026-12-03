# 0045. Caída con la acometida y con la resistencia a la temperatura de las terminales

**Estado:** propuesta (3 de diciembre de 2026). Salió de comparar la app con
el cálculo a mano de la Casa del Jubilado, que sigue el criterio de la hoja
de caída de tensión de Antonio.

## Problema

A mano, la caída de cada tramo se calcula con la resistencia de la Tabla 9
ajustada a la temperatura de sus terminales (110-14(c)): 60 °C hasta 100 A
y 75 °C arriba. La app solo permitía una temperatura para todo el
proyecto, o la Tabla 9 tal cual (75 °C), y daba cerca de 5 % más caída en
los tramos de 100 A o menos. Además, la caída acumulada empezaba en el
tablero principal: los conductores de la acometida (en la Casa del
Jubilado, 4 m de 1/0 AWG, 0.14 %) no entraban.

## Decisión

1. **Resistencia por terminales.** `settings.resistance_at_terminals`
   (apagado por omisión; «Resistencia a la temperatura de las terminales»
   en los ajustes del proyecto). Encendido, cada tramo ajusta R con la
   misma temperatura de terminales con que se elige su columna de
   ampacidad: 60 °C si su interruptor (o la corriente de diseño de un
   motor) es de 100 A o menos, 75 °C arriba, 75 °C si el equipo está
   marcado así (0039), y nunca más que su aislamiento. El ajuste es el de
   la Tabla 8, nota 2: R2 = R1 · [1 + α · (T2 − 75)], igual a la fórmula
   (T + 234.5)/(75 + 234.5) de la hoja de Antonio. El procedimiento dice la
   temperatura y cita 110-14(c). Manda sobre `resistance_temperature_c`.
2. **Acometida.** `source.service` guarda el calibre, los conductores por
   fase y la longitud de la acometida (material y canalización del
   proyecto). La acometida lleva la misma corriente para la caída que el
   alimentador del tablero principal, con su factor de potencia y la
   temperatura de terminales de ese alimentador; su caída se suma a la
   acumulada de ese tramo y de todo lo que cuelga de él. El alimentador
   lleva el paso «Caída de la acometida». Una longitud negativa o un
   calibre fuera de las tablas deja el alimentador sin calcular con su
   causa. Se captura en la acometida («Incluir la acometida en la caída de
   tensión»).
3. **Conductor al electrodo.** Con la acometida capturada, el conductor al
   electrodo de puesta a tierra (Tabla 250-66) se elige por la acometida,
   que es lo que pide la tabla; sin ella, por el alimentador principal como
   hasta ahora.
4. **Salidas.** La memoria pone ambos criterios en «Datos del suministro y
   criterios de diseño»; la ruta crítica del Excel empieza con la
   acometida.

## Consecuencias

- La Casa del Jubilado, con la resistencia por terminales, la acometida y
  las bombas con los 500 W del plano (0044), da lo mismo que a mano en los
  circuitos (C-8 2.21 %, A-2 1.52 %, A-1 1.26 %) y la ruta crítica queda en
  4.88 % contra 4.99 % a mano. Lo que queda distinto es a propósito:
  - el alimentador general se calcula con la carga después de los
    factores de demanda del artículo 220 (1.33 % contra 1.46 % a mano, que
    usó toda la carga conectada);
  - los alimentadores de subtablero suman la caída del neutro por el
    desbalance (0040): C 1.22 % contra 1.18 %.
- Un archivo sin estas opciones no cambia.
- Con una sola fuente, la acometida se calcula con el alimentador de cada
  tablero que sale de ella; con varios tableros principales, cada uno la
  toma con su propia corriente (simplificación anotada).
- Pruebas: `ieestudio-project/tests/acometida_y_terminales.rs`.
