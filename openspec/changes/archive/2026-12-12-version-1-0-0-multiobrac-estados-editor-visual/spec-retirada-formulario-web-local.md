<!-- Copia de openspec/specs/formulario-web-local/spec.md tal como estaba antes de
     retirarla al archivar este cambio (2026-12-12). openspec/specs no está en git
     (lo ignora el .gitignore global), así que esta es la única copia. -->

# formulario-web-local Specification

## Purpose
Permitir al usuario cargar entradas de bitácora a través de una interfaz web local (sin servidor) y exportar un `obra.json` compatible con el CLI de Rust para generar el Libro de Obra.

## Requirements

### Requirement: Formulario de datos de la obra
El sistema SHALL mostrar un formulario para editar los campos de `config` y `obra` (título de portada, subtítulo, ubicación, propietario, contratista, director de obra, autor, fecha de emisión).

#### Scenario: Usuario completa datos de la obra
- **WHEN** el usuario llena el formulario de datos de la obra y hace clic en "Guardar configuración"
- **THEN** los valores se almacenan en localStorage y se reflejan al exportar

### Requirement: Formulario de entrada de bitácora
El sistema SHALL mostrar un formulario para agregar una entrada de bitácora con los campos: fecha, clima, personal en obra, trabajos realizados, materiales, incidencias, observaciones, firmado por.

#### Scenario: Usuario agrega una entrada de bitácora
- **WHEN** el usuario llena el formulario de entrada y hace clic en "Agregar entrada"
- **THEN** la entrada se agrega a la lista de entradas y se muestra en la tabla

### Requirement: Listado de entradas cargadas
El sistema SHALL mostrar una tabla con todas las entradas de bitácora cargadas, con opción de editar o eliminar cada una.

#### Scenario: Usuario elimina una entrada
- **WHEN** el usuario hace clic en "Eliminar" en una entrada de la tabla
- **THEN** la entrada se elimina de la lista y de localStorage

### Requirement: Exportar obra.json
El sistema SHALL generar un archivo `obra.json` con la estructura completa (config, obra, entradas_bitacora, contenido) y ofrecerlo para descarga.

#### Scenario: Usuario exporta obra.json
- **WHEN** el usuario hace clic en "Exportar obra.json"
- **THEN** se descarga un archivo JSON válido que puede ser usado con `libro-obra generar obra.json --salida ./dist`

### Requirement: Funcionamiento sin servidor
El sistema SHALL funcionar completamente en el navegador sin servidor backend, usando localStorage para persistencia local.

#### Scenario: Abrir el formulario sin servidor
- **WHEN** el usuario abre `index.html` directamente en el navegador (file://)
- **THEN** la aplicación carga y funciona sin errores de red
