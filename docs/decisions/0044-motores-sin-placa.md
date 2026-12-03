# 0044. Motores sin placa: caída con la corriente de operación y relevador como ajuste en obra

**Estado:** propuesta (3 de diciembre de 2026). Salió de la prueba de la
Casa del Jubilado: las bombas E-1 y E-2 (½ hp, sin placa) llegaban a 5.03 %
de caída acumulada con la corriente de tabla y su relevador de sobrecarga
salía «sin evaluar» por falta de la corriente de placa.

## Problema

En un proyecto nuevo o una remodelación casi nunca se tiene la placa del
motor: el equipo no se ha comprado o no se conoce el modelo. A veces sí se
tiene un dato del fabricante (la corriente o los watts de una ficha
técnica). El programa trataba igual las dos cosas:

- la caída de tensión se calculaba siempre con la corriente de la Tabla
  430-248/430-250, que para la caída es pesimista;
- el relevador de sobrecarga quedaba como «falta la corriente de placa»,
  como si fuera un dato que se olvidó capturar.

## Decisión

1. **Conductor y protección, con la tabla.** Como manda 430-6(a)(1), la
   corriente, el conductor, el interruptor y la carga del alimentador
   siguen con la corriente de tabla por hp. Esto no cambia.
2. **Caída con la corriente de operación, si se da.** El motor tiene tres
   datos opcionales: `running_a` (corriente de operación), `running_w`
   (potencia eléctrica de entrada, si no se tiene la corriente; I = W /
   (V · fp), con √3 en trifásico) y `running_source` (de dónde sale: «ficha
   técnica de la bomba»). Con uno de ellos:
   - la caída del circuito del motor se calcula con esa corriente; el
     procedimiento dice de dónde salió y que el conductor y la protección
     siguen con la de tabla;
   - la caída de los alimentadores que llevan ese motor se calcula con la
     carga calculada menos lo que baja el motor (VA de tabla menos VA de
     operación). Se combina con la caída sin la mínima de 220-12 (0037) y
     con la fase más cargada (0038 y 0040).
   Un dato no positivo es inválido: el circuito no se calcula como motor y
   lo dice. Sin dato, todo sigue como antes, con la corriente de tabla.
3. **El relevador sin placa es un ajuste en obra.** La verificación
   «Sobrecarga» sigue sin evaluar (nada se marca conforme sin la
   verificación), pero su detalle es una indicación de instalación: «ajuste
   en obra: el relevador se ajusta con la corriente de placa del motor
   instalado, hasta 115 % de ella (125 % con factor de servicio de 1.15 o
   más)», con los factores de `profile.csv`. El procedimiento lleva el paso
   «Relevador de sobrecarga» con lo mismo.
4. **El dictamen las cuenta aparte.** `Verdict.on_site_checks` cuenta los
   ajustes en obra; no entran en `pending_checks`, pero el dictamen no es
   conforme mientras existan: «Evaluación incompleta: 2 ajustes que se
   hacen en obra con la placa del equipo instalado». La memoria los pone en
   Observaciones como «Ajuste en obra», y su conclusión los separa de los
   tramos a los que les falta un dato. Revisar los lista entre los
   pendientes; el resumen del proyecto los muestra como «en obra».
5. **En la aplicación.** El motor tiene la sección «Operación (para la caída
   de tensión)» con la corriente de operación, o la potencia de entrada, y
   de dónde sale.

## Consecuencias

- La Casa del Jubilado con 750 W de entrada por bomba (dato de ejemplo):
  E-1 y E-2 bajan de 5.03 % a 4.26 % de caída acumulada y el dictamen queda
  «Evaluación incompleta: 2 ajustes que se hacen en obra». Las bombas
  sumergibles toman casi la corriente de tabla: el dato debe salir de la
  ficha del equipo, no suponerse.
- Un archivo sin estos datos no cambia.
- Pruebas: `ieestudio-project/tests/motores_operacion.rs` y
  `el_relevador_sin_placa_es_un_ajuste_en_obra` en
  `ieestudio-reports/tests/memoria_formato.rs`.
