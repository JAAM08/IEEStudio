# 0037. Carga mínima de alumbrado con el área total y caída con la carga capturada

**Estado:** propuesta (1 de diciembre de 2026). La pidió el dueño del
proyecto al calcular un caso real (Casa del Jubilado, Silao: 330 m², un
tablero general y cinco subtableros); falta que la apruebe al revisar el PR.

## Contexto

La carga mínima de alumbrado de 220-12 se aplica por área: cada tablero
declara la superficie que atienden sus circuitos y las de sus subtableros se
suman (decisión 0012). Si un alimentador lleva alumbrado y no hay área, la
carga del alimentador queda «sin evaluar».

En la práctica casi nunca se conocen las zonas de cada subtablero: se conoce
el área del inmueble (30 × 11 m). Con el área total en el general, el general
se evalúa, pero cada subtablero queda «sin evaluar» y el proyecto no puede
llegar a «Conforme en lo evaluado» por un dato que el proyectista no tiene.

Repartir el área por su cuenta no es aceptable: se probó repartiendo los
330 m² en proporción al alumbrado y el alimentador del tablero C salió «no
cumple» (40.4 A de diseño con un interruptor de 40 A) porque C lleva el
alumbrado exterior, que no corresponde a superficie construida. Una
suposición escondida produce un «no cumple» falso o, peor, un «cumple» falso.

Además, la caída de tensión del alimentador se calculaba con la carga
calculada, que incluye lo que agrega la mínima de 220-12. En el mismo caso la
mínima agrega 4,091 VA de alumbrado que no existe; la caída del general subió
de 1.23 % a 1.47 % y dos circuitos pasaron de 4.8 % a 5.0–5.1 % acumulado.
La mínima es un criterio de dimensionamiento; la caída depende de la
corriente que de verdad circula. El límite de caída está en notas de 210-19 y
215-2, que no dicen con qué carga se calcula.

## Decisión

1. **Dónde se aplica la mínima** (`settings.minimum_lighting`), por proyecto:
   - **En cada tablero** (por omisión, como hasta ahora).
   - **Con el área total en el general**: los alimentadores que salen de la
     fuente aplican la mínima con todas las áreas de su rama. Un subtablero
     **sin área** se calcula con su carga capturada; su verificación «Carga
     del alimentador» lo dice y puede cumplir. Un subtablero **con área** la
     sigue usando: nunca se ignora un dato capturado.
   - El dictamen lo anota con los tableros afectados («Carga mínima de
     alumbrado por tablero … por criterio del proyecto se verificó con el área
     total en el alimentador general; A y B se calcularon con su carga
     capturada»). La memoria lo dice en sus criterios de diseño.
   - Si el general tiene área propia y algún subtablero también, se suman,
     como siempre, y se avisa para que nadie cuente dos veces.
2. **Repartir área** (botón en «Áreas que atiende» de un tablero con
   subtableros): propone el área de cada subtablero en proporción al
   alumbrado general capturado de su rama y **la escribe en el modelo**,
   editable, con la descripción «(parte del Tablero G, por alumbrado)». Es una
   propuesta del usuario, no del cálculo: el cálculo nunca reparte. Se niega
   si un subtablero ya tiene área o si a un circuito de alumbrado le falta la
   potencia.
3. **Caída con la carga capturada** (`settings.drop_with_installed_load`),
   por proyecto, apagado por omisión: en los alimentadores, la corriente de la
   caída es la nominal por la razón entre la carga calculada sin la mínima por
   área y la carga calculada con ella. La mínima sigue dimensionando el
   conductor, el interruptor y la tierra. El procedimiento muestra la
   corriente usada y de dónde sale. Si la mínima no agrega carga, nada
   cambia.

Los dos ajustes vienen como hasta ahora y solo se escriben en el archivo
cuando cambian: un proyecto ya firmado da los mismos resultados al abrirlo
otra vez, y una versión anterior que no los entiende calcula como antes, que
es revisar más, no menos.

## Pruebas

`crates/ieestudio-project/tests/minimum_lighting.rs` (calculadas a mano):
mínima en cada tablero sin cambio; subtablero sin área evaluado con su carga
capturada y anotado; subtablero con área que conserva su mínima y aviso de
doble conteo; caída proporcional a la carga capturada con el mismo
dimensionamiento (12.50 A de 41.25 A); sin cambio cuando la mínima no manda;
los ajustes solo se escriben cuando cambian. `areas.rs` prueba el reparto
proporcional, las negativas y la parte del tablero de origen.

## Pendiente de decidir

- Si alguno de los dos ajustes debe venir encendido en los proyectos nuevos.
- Si el reparto debe ofrecer otros criterios además del alumbrado (carga
  conectada, a mano).
