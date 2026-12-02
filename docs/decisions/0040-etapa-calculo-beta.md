# 0040. Barras, base de 250-122(b), secundarios y neutro en 1F-3H

**Estado:** propuesta (2 de diciembre de 2026). Etapa de cálculo antes de la
beta, en el orden que pidió Antonio (puntos 2 a 5 y 7 de su lista).

## 1. Capacidad de barras (BT-07, 408-36)

408-36 pide que cada tablero esté protegido del lado de alimentación por un
dispositivo de capacidad no mayor que la de sus barras. El modelo guardaba
`board.bus_a` y solo lo usaba en la falla.

- Nueva verificación «Capacidad de barras» con la regla `panelboard_protection`
  (408-36). Sin transformador la hace el alimentador del tablero con su
  interruptor; con transformador, el secundario con el suyo (si el
  secundario no tiene protección ya lo marca la verificación del
  transformador).
- Interruptor mayor que las barras: «No cumple», con lo que hay que cambiar.
  El detalle avisa que la excepción del equipo de acometida con varios
  medios de desconexión se revisa aparte.
- Sin el dato de las barras no se verifica ni se pide: no es un dato
  obligatorio.

## 2. Base del incremento de 250-122(b) (BT-05)

Al revisar se encontró que la base **ya era correcta**: el menor calibre que
cumple ampacidad **y** protección con el interruptor (`select_conductor`,
rango de protección). En el alimentador general de la Casa del Jubilado (2/0
con 125 A) la base es 2 AWG y la cuenta exacta, 13.30 · 67.43 / 33.62 =
26.675 mm², pasa apenas los 26.67 mm² del 3 AWG: la tierra de 2 AWG que daba
el programa es correcta. La observación anterior que pedía 3 AWG redondeaba
de más.

Sí había un caso borde: con el calibre forzado, la base salía de la
selección completa, que incluye la caída de tensión. Si ningún calibre
cumplía la caída, la selección fallaba y la base era el calibre forzado: la
tierra no crecía. Ahora la base sale de `sizing::grounding_base`, que busca el
menor calibre con ampacidad y protección sin la caída.

## 3. Fase más cargada en el secundario de un transformador

La decisión 0038 la aplicaba solo a los alimentadores sin transformador. En
el secundario, la corriente de diseño es la mayor entre la de la carga y el
125 % de la nominal del transformador (450-3); ahora la parte de la carga
lleva la fase más cargada, con el mismo paso del procedimiento, y la parte
del transformador sigue balanceada.

## 4. Caída de tensión con el neutro en 1F-3H

Con cargas de fase a neutro desiguales, el neutro de un alimentador 1F-3H
lleva `I_A − I_B`, y la caída que ve una carga de 120 V de la fase más
cargada es la de su fase más la del neutro:

`ΔV_AN = (I_A + (I_A − I_B)) · Z · L = (2·I_A − I_B) · Z · L`

Con `I_A = I·k` e `I_B = I·(2 − k)`, la corriente equivalente para la
fórmula del lazo de 120 V es `I·(3k − 2)`. Balanceado (`k = 1`) no cambia;
con toda la carga en una fase (`k = 2`) la caída es el doble de la que
daba el lazo sin neutro, que es lo físico: la corriente va por la fase y
regresa completa por el neutro. Se aplica a alimentadores 1F-3H con neutro;
se supone el neutro del mismo calibre que las fases y el mismo factor de
potencia en las dos. El neutro de los sistemas trifásicos queda pendiente.

## Pruebas

`tests/etapa_beta.rs`, calculadas a mano: barras menores, iguales y mayores
que el interruptor, sin dato, y detrás de un transformador; caída con neutro
(50 A equivalentes, el doble de la balanceada) y sin cambio si está
balanceada o es trifásica; secundario de 5 kVA con 33.33 A por la fase más
cargada y de 25 kVA donde manda el transformador; tierra con el calibre
forzado sin calibre que cumpla la caída y la base de 2 AWG del alimentador
de la Casa del Jubilado.
