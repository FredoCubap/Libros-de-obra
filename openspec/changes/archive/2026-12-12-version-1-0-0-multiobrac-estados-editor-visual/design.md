# Design

## Context

El proyecto libro-obra tiene un MVP funcional con CLI en Rust, Typst para PDF, visor HTML, formulario web estático y backend Axum + SQLite (Fase 2). Ahora se necesita evolucionar a versión 1.0.0 con multiobrac, editor visual de páginas, formulario conectado al servidor y flujo de aprobación.

## Goals / Non-Goals

**Goals:**
- Múltiples obras separadas en SQLite sin mezcla de información.
- Formulario web conectado al servidor Axum (no JSON estático).
- Editor visual de páginas para ordenar y montar el libro.
- Flujo de aprobación: PDF → aprobado → flip-book.
- CLI actualizado para gestionar obras desde terminal.

**Non-Goals:**
- Autenticación de usuarios (solo un usuario local).
- Servidor HTTPS (solo HTTP local).
- Editor visual tipo Canva con edición de contenido rico (solo ordenar páginas y editar títulos).
- Sincronización con la nube.

## Decisions

### 1. Base de datos: una sola base SQLite con múltiples obras
Usar una sola base `libros.db` con tabla `obras` para separar lógicamente cada obra por `obra_id`.
- **Alternativa considerada:** Una base SQLite por obra. Rechazado: más complejo de gestionar y respaldar.

### 2. Formulario web conectado al servidor
El formulario (`web/formulario/index.html`) envía datos directamente a la API REST de Axum en lugar de exportar JSON estático.
- **Alternativa considerada:** Mantener exportación JSON como fallback. Rechazado: agrega complejidad innecesaria para v1.0.0.

### 3. Editor visual de páginas: arrastrar y soltar simple
Interfaz HTML/JS puro para reordenar páginas y editar títulos. No se edita contenido rico, solo el orden y metadatos.
- **Alternativa considerada:** Editor tipo Canva con edición de imágenes y texto. Rechazado: fuera de alcance para v1.0.0.

### 4. Estados de máquina en la obra
La tabla `obras` tiene campo `estado` con valores: borrador, pdf_generado, aprobado, flipbook_creado, archivado.
- **Alternativa considerada:** Estados en tabla separada. Rechazado: campo en la misma tabla es más simple y rápido de consultar.

### 5. CLI para gestión de obras
Agregar subcomandos `obra listar`, `obra crear`, `obra aprobar <id>`, `obra flipbook <id>` para operar desde terminal sin servidor.
- **Alternativa considerada:** Solo servidor web. Rechazado: el CLI sigue siendo útil para operaciones rápidas y scripting.

## Risks / Trade-offs

- [Risk] El formulario web y el servidor deben estar en la misma red para comunicarse. → Mitigación: documentar que se usa localhost o IP local.
- [Risk] El editor visual de páginas es solo para ordenar, no para editar contenido de entradas. → Mitigación: el contenido de entradas se edita por separado en el formulario de entradas.
- [Trade-off] No hay autenticación de usuario. → Aceptable para uso local de un solo usuario.

## Migration Plan

Los usuarios del MVP actual tienen sus `obra.json` sueltos. Se debe proporcionar un script o función de importación para cargar esos JSON en la nueva base de datos multiobrac.

## Open Questions

- ¿El `libro.html` distribuible sigue siendo autocontenido para entrega al cliente? (Sí, para entrega final; el servidor se usa solo internamente para generar)
- ¿Se guarda el orden de páginas en la tabla `entradas_bitacora` con campo `orden`? (Sí, para preservar el orden definido en el editor visual)