# Spec Delta

## Purpose

Implementar un flujo de aprobación con estados de máquina para controlar cuándo se puede generar el flip-book, asegurando que el PDF sea revisado y aprobado primero.

## ADDED Requirements

### Requirement: Estados de máquina por obra
El sistema SHALL asignar un estado a cada obra: `borrador`, `pdf_generado`, `aprobado`, `flipbook_creado`, `archivado`.

#### scenario: Obra nueva tiene estado borrador
- **WHEN** se crea una obra nueva
- **THEN** su estado inicial es `borrador`

### Requirement: Generar PDF cambia estado
El sistema SHALL cambiar el estado de la obra a `pdf_generado` cuando se genera un PDF exitosamente.

#### Scenario: PDF generado cambia estado
- **WHEN** se genera el PDF de una obra en estado `borrador`
- **THEN** el estado de la obra pasa a `pdf_generado`

### Requirement: Aprobar PDF habilita flip-book
El sistema SHALL cambiar el estado a `aprobado` cuando el usuario aprueba el PDF, y solo entonces permitir generar el flip-book.

#### Scenario: Aprobar PDF habilita flip-book
- **WHEN** el usuario aprueba el PDF de una obra en estado `pdf_generado`
- **THEN** el estado pasa a `aprobado` y se habilita el botón "Crear Flip-book"

### Requirement: Flip-book solo si aprobado
El sistema SHALL rechazar la generación de flip-book si la obra no está en estado `aprobado`.

#### Scenario: Intentar flip-book sin aprobar
- **WHEN** se intenta generar flip-book de una obra en estado `pdf_generado` (no aprobado)
- **THEN** el sistema rechaza con error 403/409 indicando que primero se debe aprobar el PDF

### Requirement: Estado flipbook_creado tras generar flip-book
El sistema SHALL cambiar el estado a `flipbook_creado` cuando se genera el flip-book exitosamente.

#### Scenario: Flip-book generado cambia estado
- **WHEN** se genera el flip-book de una obra en estado `aprobado`
- **THEN** el estado pasa a `flipbook_creado`