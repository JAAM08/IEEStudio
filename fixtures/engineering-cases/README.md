# Casos de ingeniería

Casos de referencia en archivos CSV, uno por cálculo y por perfil normativo.
Un ingeniero puede revisarlos y ampliarlos en una hoja de cálculo sin leer
Rust; las pruebas de `ieestudio-electrical` (`tests/engineering_cases.rs`)
los ejecutan todos.

| Archivo | Qué verifica |
| --- | --- |
| `voltage_drop.csv` | Caída de tensión en volts y en porciento |
| `conductor_sizing.csv` | Corriente de diseño, interruptor, calibre, ampacidad permitida y puesta a tierra |
| `conduit.csv` | Área de conductores, ocupación permitida y tamaño del tubo |
| `motors.csv` | Corriente de motores y motocompresores, conductor, interruptor y calibre |
| `fault_current.csv` | Corriente nominal de un transformador y corriente de falla por bus infinito, con la tolerancia de la impedancia (decisión 0023) |
| `fault_transfer.csv` | Corriente nominal de un transformador intermedio con conexión de una, dos o tres fases, y aportación de los motores de su secundario a través de él, en cuadratura (decisiones 0028 y 0029, D-4). Los ejecuta `ieestudio-project` (prueba `transfer_reference_cases` de `src/fault.rs`) |
| `feeder_load.csv` | Carga del alimentador según el artículo 220: mínimas por área y factores de demanda. Las cargas de varios circuitos se separan con `;`. Los ejecuta `ieestudio-project` (`tests/engineering_cases.rs`) |

Columnas comunes:

- `source`: de dónde sale el valor esperado (hoja de referencia, cálculo a mano).
- `reviewed_by`: nombre y cédula de quien revisó el caso. **Vacío significa
  que el caso aún no tiene revisión de un ingeniero**; la prueba lo ejecuta,
  pero no cuenta como validado. Los 48 casos de `nom-001-sede-2012/` los
  revisó Juan Antonio Aguilar Martínez (diciembre de 2026). Un caso nuevo
  entra vacío hasta su revisión; nunca se llena sin revisar.

Un valor esperado vacío no se compara. Las tolerancias están en la unidad del
valor mostrado.

Para agregar un caso: una fila nueva con un `id` único, el cálculo hecho a mano
con su fuente y, cuando se revise, el nombre de quien lo revisó.
