# Spec Delta

## Purpose

Permitir gestionar múltiples obras de construcción de forma separada en una base de datos SQLite, evitando que la información de una obra se mezcle con otra.

## ADDED Requirements

### Requirement: Tabla de obras separadas
El sistema SHALL crear una tabla `obras` en SQLite con campos para nombre, ubicación, propietario, contratista, director de obra, estado y fecha de creación.

#### Scenario: Crear dos obras distintas
- **WHEN** se crean dos obras con nombres diferentes
- **THEN** cada obra tiene su propio ID y sus datos no se mezclan

### Requirement: Entradas de bitácora asociadas a una obra
El sistema SHALL almacenar cada entrada de bitácora con una referencia `obra_id` que la vincule a una obra específica.

#### Scenario: Consultar entradas de una obra
- **WHEN** se consulta la tabla `entradas_bitacora` filtrando por `obra_id`
- **THEN** solo se devuelven las entradas de esa obra específica

### Requirement: Configuración independiente por obra
El sistema SHALL almacenar configuración de portada, índice, flipbook y otros datos por obra en una tabla `config_obra`.

#### Scenario: Obra A y Obra B tienen configuración diferente
- **WHEN** se consulta la configuración de la obra A
- **THEN** se devuelve solo la configuración de la obra A, no la de la obra B

### Requirement: Archivos generados asociados a una obra
El sistema SHALL registrar cada PDF, HTML o flip-book generado con su `obra_id` y un token de acceso único.

#### Scenario: Descargar PDF de una obra específica
- **WHEN** se solicita descargar el PDF de una obra por su token
- **THEN** se devuelve solo el archivo generado para esa obra

## REMOVED Requirements

### Requirement: Obra única en JSON estático
**Reason**: El modelo de un solo `obra.json` no soporta múltiples obras separadas.
**Migration**: Los datos se migran a la tabla `obras` de SQLite con migración manual o script de importación.