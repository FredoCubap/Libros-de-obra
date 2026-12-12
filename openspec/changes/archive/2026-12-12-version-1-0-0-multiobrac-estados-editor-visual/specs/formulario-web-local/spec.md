# Spec Delta

## REMOVED Requirements

### Requirement: Formulario de datos de la obra
**Reason**: El formulario ya no guarda los datos de la obra en localStorage: los envía al servidor, que los almacena por obra.
**Migration**: Ver la capacidad `formulario-servidor-conectado` (requisito "Formulario envía datos al servidor").

### Requirement: Formulario de entrada de bitácora
**Reason**: Las entradas ya no se agregan a una lista local: se envían al servidor asociadas a una obra.
**Migration**: Ver `formulario-servidor-conectado` ("Formulario envía datos al servidor") y `multiobrac-sqlite` ("Entradas de bitácora asociadas a una obra").

### Requirement: Listado de entradas cargadas
**Reason**: El listado local con edición y borrado desaparece: las entradas viven en el servidor y no se editan ni se borran, porque la bitácora encadena un hash por entrada.
**Migration**: El formulario muestra las entradas de la obra leídas del servidor, de solo lectura.

### Requirement: Exportar obra.json
**Reason**: El formulario ya no genera un archivo JSON para copiar a mano; el servidor genera el PDF y el flip-book.
**Migration**: Usar "Generar PDF" en el formulario (`formulario-servidor-conectado`). Un `obra.json` existente se importa al servidor desde el formulario; el CLI `generar` lo sigue aceptando.

### Requirement: Funcionamiento sin servidor
**Reason**: El formulario depende de la API del servidor, que además lo sirve.
**Migration**: Levantar el servidor (`libro-obra servir`) y abrir su URL en el navegador.
