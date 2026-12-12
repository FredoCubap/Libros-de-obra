# Proposal

## Why

El MVP actual de libro-obra genera un PDF y un visor HTML a partir de un `obra.json` estático, pero tiene limitaciones críticas para uso real en obras de construcción: (1) el formulario web no se conecta al servidor, el usuario debe copiar archivos manualmente; (2) no hay forma visual de ordenar páginas del libro, todo se hace editando JSON; (3) no soporta múltiples obras separadas, toda la información se mezcla en un solo archivo; (4) no hay flujo de aprobación, se genera el flip-book sin revisar primero el PDF.

## What Changes

- Modelo de datos multiobrac en SQLite: tabla `obras` para N obras separadas, cada una con sus propias entradas de bitácora, configuración y archivos generados.
- Formulario web conectado al servidor Axum: en lugar de exportar un `obra.json` estático, el formulario envía los datos directamente a la API REST y recibe los libros generados.
- Editor visual de montaje de páginas: interfaz web para arrastrar y soltar páginas, definir el orden del libro y editar títulos, sin tocar JSON.
- Flujo de aprobación con estados de máquina: `borrador` → `pdf_generado` → `aprobado` → `flipbook_creado`. El flip-book solo se habilita tras aprobación del PDF.
- API REST completa en Axum para gestionar obras, entradas, generación de libros y tokens de acceso.

## Capabilities

### New Capabilities

- `multiobrac-sqlite`: Múltiples obras separadas en base de datos SQLite, cada una con sus propias entradas, configuración y archivos generados, sin mezcla de información.
- `formulario-servidor-conectado`: Formulario web que envía datos directamente al servidor Axum en lugar de generar un JSON estático para copiar manualmente.
- `editor-paginas-visual`: Interfaz web para montar el orden de páginas del libro (arrastrar y soltar, editar títulos) sin editar JSON a mano.
- `flujo-aprobacion-flipbook`: Máquina de estados por obra (borrador, pdf_generado, aprobado, flipbook_creado, archivado) que controla cuándo se puede generar el flip-book.

### Modified Capabilities

- Ninguna (cambio de especificación para la versión 1.0.0).

## Impact

- `Cargo.toml`: ya tiene `axum`, `tokio`, `rusqlite`, `uuid`, `chrono` (agregados en Fase 2).
- `src/modelo.rs`: agregar `Obra`, `EstadoObra`, `ConfigObra`, `ArchivoGenerado`; `EntradaBitacora` gana `obra_id` y `orden`.
- `src/backend/db.rs`: nuevas tablas `obras`, `config_obra`, `archivos_generados`; `entradas` gana `obra_id` y `orden`.
- `src/backend/server.rs`: nuevas rutas para obras, entradas, generación de libros, aprobación, flip-book, descarga por token.
- `src/backend/generador.rs`: adaptar para trabajar con `obra_id` y orden de páginas desde BD.
- `src/cli.rs`: agregar subcomandos `obra listar`, `obra crear`, `obra aprobar <id>`, `obra flipbook <id>`.
- `web/formulario/index.html`: convertir en selector de obra + formulario de entrada + editor de páginas + visor conectado al servidor.
- `plantillas/visor.html`: mantener como archivo autocontenido para distribución final; agregar vista de servidor que consuma la API.