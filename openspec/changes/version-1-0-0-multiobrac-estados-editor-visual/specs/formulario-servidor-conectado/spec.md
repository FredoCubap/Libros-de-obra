# Spec Delta

## Purpose

Permitir que el formulario web local (`web/formulario/index.html`) se conecte directamente al servidor Axum en lugar de generar un `obra.json` estático que deba copiarse manualmente.

## ADDED Requirements

### Requirement: Formulario envía datos al servidor
El sistema SHALL permitir que el formulario web envíe datos de la obra y entradas de bitácora directamente a la API REST del servidor Axum mediante HTTP POST.

#### Scenario: Guardar datos de obra desde el formulario
- **WHEN** el usuario llena el formulario y hace clic en "Guardar"
- **THEN** los datos se envían al servidor y se almacenan en SQLite, no se genera un archivo JSON local

### Requirement: Formulario se conecta a servidor existente
El sistema SHALL permitir configurar la URL del servidor Axum en el formulario para conectarse a una instancia local o remota.

#### Scenario: Conectar a servidor en puerto 3000
- **WHEN** el usuario configura la URL `http://127.0.0.1:3000` en el formulario
- **THEN** el formulario puede crear obras y entradas en ese servidor

### Requirement: Descargar libros generados desde el formulario
El sistema SHALL permitir al formulario solicitar la generación de un PDF o flip-book al servidor y descargar el archivo resultante.

#### Scenario: Descargar PDF generado por el servidor
- **WHEN** el usuario hace clic en "Generar PDF" en el formulario
- **THEN** el servidor genera el PDF y el formulario lo descarga automáticamente

## REMOVED Requirements

### Requirement: Exportar obra.json como archivo suelto
**Reason**: El formulario ya no genera un archivo JSON para copiar manualmente; se comunica directamente con el servidor.
**Migration**: Los usuarios existentes deben importar sus datos al servidor mediante el formulario o importación JSON.