# 0038. Corriente de la fase más cargada y datos inválidos de carga y área

**Estado:** propuesta (2 de diciembre de 2026). La fase más cargada salió al
comparar IEEStudio con el cuadro de cargas a mano de la Casa del Jubilado,
Silao; BT-01 y las superficies los encontró Antonio al revisar el código.

## Contexto

1. **Fase más cargada.** La corriente de un alimentador salía de la carga
   total entre la tensión: `I = S / V` en 1F-3H y `S / (√3 · V)` en
   trifásico. Eso supone fases balanceadas. Con cargas de fase a neutro
   desiguales, el conductor de la fase más cargada lleva más que el
   promedio. En el tablero «A» de la Casa del Jubilado (fase A 4,236 W, fase
   B 4,680 W, fp 0.9) daba 41.28 A; el cuadro a mano da 43.33 A
   (5,200 VA / 120 V). Con toda la carga en una fase el error llega a la
   mitad: 25 A en vez de 50 A. Era el único resultado del lado inseguro que
   se encontró.
2. **BT-01.** `Context::circuit_load()` convertía un factor de potencia
   inválido (cero, negativo, mayor que 1, no numérico) en 0 VA. El circuito
   sí lo rechazaba, pero el alimentador sumaba la carga sin él: resultados
   distintos entre el circuito y su alimentador, sobre todo con archivos
   externos, la línea de comandos o el MCP.
3. **Superficies.** Un área de 0 m² contaba como área capturada: la mínima
   de 220-12 salía de cero sin el aviso de «falta el área». Tampoco había
   forma de decir que un tablero no atiende superficie de piso (alumbrado
   exterior, bombas): quedaba «sin evaluar» para siempre.

## Decisión

1. **La corriente del alimentador es la de la fase más cargada.** Con la
   carga conectada por fase `S_i` (las cargas entre fases se reparten por
   igual entre sus fases, como ya se hacía para el desbalance):
   - `k_fases = n · S_máx / ΣS`, con `n` las fases del alimentador (2 en
     1F-3H, 3 en trifásico). Un alimentador de una fase no tiene factor.
   - La mínima por área de 220-12 no está en ninguna fase: lo que agrega se
     reparte por igual. Con `r` = carga calculada sin la mínima entre la
     carga calculada, el factor que se aplica es `k = 1 + (k_fases − 1) · r`.
   - La corriente nominal, la continua, la no continua y la de diseño se
     multiplican por `k`. El interruptor, el conductor, la tierra y la caída
     de tensión salen de esas corrientes.
   - El procedimiento muestra el paso «Fase más cargada» con la fórmula, la
     sustitución y la fase que manda; la corriente balanceada queda en su
     paso.
   - Con la caída con la carga capturada (decisión 0037), la caída usa esa
     carga con todo su desbalance: `I_bal · r · k_fases`.
   - No se aplica al primario de un transformador intermedio (su corriente
     sale de la potencia del transformador) ni todavía a su secundario.
2. **BT-01.** El factor de potencia se valida al agregar la carga, con la
   misma regla del cálculo del circuito (`ieestudio_core::validation`). Un
   circuito con factor inválido no se suma; el alimentador no se calcula y
   dice «el factor de potencia del circuito C-2 de A no es válido: debe ser
   mayor que 0 y no mayor que 1».
3. **Superficies.**
   - Un área con superficie no finita o no mayor que 0 m² es un **dato
     inválido**: la carga del alimentador queda «sin evaluar» con «la
     superficie del área «Local» no es válida», distinto de «falta el área».
   - Nuevo dato del tablero `no_floor_area` («No atiende superficie de
     piso»): sin áreas, la mínima por área **no aplica** y la verificación y
     el procedimiento lo dicen. Un área capturada manda sobre la marca. Solo
     se escribe encendido.
   - El campo de m² de la interfaz empieza en 0.1. «Repartir área» se niega
     con un área inválida y no le da área a un subtablero marcado.

## Pruebas

- `tests/phase_current.rs`: 1F-3H con el tablero «A» de la Casa del
  Jubilado (43.33 A), toda la carga en una fase (50 A), carga balanceada sin
  cambio, trifásico 3,000/2,000/1,000 W (k = 1.5), alimentador de una fase
  sin factor, y mínima de 220-12 repartida (53.75 A en vez de 82.5 A, caída
  con 25 A).
- `tests/project_cases.rs`: la casa de ejemplo (trifásica, 29.5 % de
  desbalance) pasa de 20.22 a 24.32 A, de 25 a 30 A y de 0.68 a 0.82 %,
  recalculados a mano.
- `tests/validacion_datos.rs`: factores de 0, −0.5, 1.2, NaN e infinito;
  superficies de 0, −10, NaN e infinito; área faltante; tablero sin
  superficie de piso; el dato solo se escribe encendido.
- `areas.rs`: el reparto se salta un subtablero marcado y se niega con un
  área inválida.

## Consecuencias

Los proyectos con alimentadores desbalanceados dan corrientes mayores que
antes, y algunos interruptores o calibres suben. Es la corrección de un
error del lado inseguro: no hay opción para volver al cálculo anterior.
