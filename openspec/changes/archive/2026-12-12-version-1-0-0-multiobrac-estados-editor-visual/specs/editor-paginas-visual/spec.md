# Spec Delta

## Purpose

Permitir al usuario montar visualmente el orden de páginas del libro de obra (portada, índice, entradas, fotos, textos) mediante una interfaz web de arrastrar y soltar, sin editar JSON a mano.

## ADDED Requirements

### Requirement: Lista visual de páginas
El sistema SHALL mostrar en el formulario web una lista de páginas (miniatura o tarjeta) que representan cada bloque de contenido del libro.

#### Scenario: Ver páginas en orden
- **WHEN** el usuario abre el editor de páginas
- **THEN** se muestran todas las páginas agregadas en el orden actual

### Requirement: Reordenar páginas por arrastrar y soltar
El sistema SHALL permitir al usuario cambiar el orden de las páginas arrastrándolas y soltándolas en la posición deseada.

#### Scenario: Cambiar orden de páginas
- **WHEN** el usuario arrastra una página de posición 3 a posición 1
- **THEN** el orden de páginas se actualiza y se refleja en el PDF generado

### Requirement: Editar título de cada página
El sistema SHALL permitir al usuario editar el título mostrado en cada página del libro.

#### Scenario: Editar título de página
- **WHEN** el usuario cambia el título de una página de "Foto 1" a "Cimiento zapatas"
- **THEN** el nuevo título se muestra en el índice y en el PDF generado

### Requirement: Asignar tipo a cada página
El sistema SHALL permitir asignar un tipo a cada página (portada, índice, entrada_bitacora, foto, texto_suelto) para renderizado correcto en Typst.

#### scenario: Asignar tipo a página
- **WHEN** el usuario asigna tipo "foto" a una página
- **THEN** la página se renderiza con imagen centrada y texto informativo en el PDF

### Requirement: Guardar orden y generar PDF
El sistema SHALL guardar el orden de páginas definido por el usuario y generar el PDF respetando ese orden.

#### Scenario: Generar PDF con orden personalizado
- **WHEN** el usuario guarda el orden de páginas y genera el PDF
- **THEN** el PDF muestra las páginas en el orden definido por el usuario