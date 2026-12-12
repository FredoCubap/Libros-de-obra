# Tasks

## 1. Modelo de datos multiobrac (src/modelo.rs, src/backend/db.rs)

- [ ] 1.1 Agregar estructuras `Obra`, `EstadoObra`, `ConfigObra`, `ArchivoGenerado` a `src/modelo.rs`. Verificación: `cargo build` compila.
- [ ] 1.2 Agregar campos `obra_id` y `orden` a `EntradaBitacora`. Verificación: `cargo build` compila.
- [ ] 1.3 Crear tablas `obras`, `config_obra`, `archivos_generados` en `src/backend/db.rs`. Verificación: `cargo build` compila.
- [ ] 1.4 Implementar funciones CRUD para obras: `crear_obra`, `listar_obras`, `obtener_obra`, `actualizar_obra`, `eliminar_obra`. Verificación: `cargo build` compila.

## 2. Backend: API de obras y entradas (src/backend/server.rs)

- [ ] 2.1 Agregar ruta `POST /api/v1/obras` para crear obra. Verificación: `curl` devuelve 201 con ID de obra.
- [ ] 2.2 Agregar ruta `GET /api/v1/obras` para listar obras. Verificación: `curl` devuelve array de obras.
- [ ] 2.3 Agregar ruta `GET /api/v1/obras/{id}` para obtener detalle de obra. Verificación: `curl` devuelve 200 o 404.
- [ ] 2.4 Agregar ruta `PUT /api/v1/obras/{id}` para actualizar obra. Verificación: `curl` devuelve 200.
- [ ] 2.5 Agregar ruta `POST /api/v1/obras/{id}/entradas` para crear entrada asociada a obra. Verificación: `curl` devuelve 201 con ID.
- [ ] 2.6 Agregar ruta `GET /api/v1/obras/{id}/entradas` para listar entradas de una obra. Verificación: `curl` devuelve array de entradas.

## 3. Backend: Generación de libros desde BD (src/backend/generador.rs)

- [ ] 3.1 Adaptar `generar_libro_desde_bd` para leer entradas de una `obra_id` específica. Verificación: `cargo build` compila.
- [ ] 3.2 Generar PDF respetando el orden de páginas definido en `contenido[]`. Verificación: se genera PDF con páginas en orden correcto.
- [ ] 3.3 Generar HTML autocontenido desde entradas de BD. Verificación: se genera HTML válido.
- [ ] 3.4 Registrar archivo generado en tabla `archivos_generados` con token UUID. Verificación: se puede consultar por token.

## 4. Backend: Flujo de aprobación y flip-book (src/backend/server.rs)

- [ ] 4.1 Agregar ruta `POST /api/v1/obras/{id}/pdf` para generar PDF y cambiar estado a `pdf_generado`. Verificación: `curl` devuelve 201 y estado cambia.
- [ ] 4.2 Agregar ruta `POST /api/v1/obras/{id}/aprobar` para cambiar estado a `aprobado`. Verificación: `curl` devuelve 200 y estado cambia.
- [ ] 4.3 Agregar ruta `POST /api/v1/obras/{id}/flipbook` que rechace si no está `aprobado` y genere flip-book si lo está. Verificación: sin aprobación devuelve 403/409; con aprobación devuelve 201.
- [ ] 4.4 Agregar ruta `GET /api/v1/obras/{id}/libro/{tipo}` para descargar PDF o HTML por token. Verificación: `curl` devuelve archivo binario.

## 5. CLI: subcomandos de gestión de obras (src/cli.rs, src/main.rs)

- [ ] 5.1 Agregar subcomando `obra listar` para listar obras con estado. Verificación: `cargo run -- obra listar` muestra tabla.
- [ ] 5.2 Agregar subcomando `obra crear` para crear obra desde CLI. Verificación: `cargo run -- obra crear --nombre "Obra 1"` devuelve ID.
- [ ] 5.3 Agregar subcomando `obra aprobar <id>` para aprobar PDF de una obra. Verificación: `cargo run -- obra aprobar 1` cambia estado.
- [ ] 5.4 Agregar subcomando `obra flipbook <id>` para generar flip-book de una obra aprobada. Verificación: `cargo run -- obra flipbook 1` genera flip-book o error si no aprobado.

## 6. Formulario web conectado al servidor (web/formulario/index.html)

- [ ] 6.1 Agregar selector de obra existente / crear obra nueva en el formulario. Verificación: se puede seleccionar o crear obra.
- [ ] 6.2 Conectar formulario de entrada al servidor: enviar datos a `POST /api/v1/obras/{id}/entradas`. Verificación: se puede agregar entrada desde el formulario.
- [ ] 6.3 Agregar editor visual de páginas: lista de páginas con arrastrar y soltar para reordenar. Verificación: se puede reordenar y guardar.
- [ ] 6.4 Agregar botón "Generar PDF" que llame al servidor y descargue el resultado. Verificación: se descarga PDF generado.
- [ ] 6.5 Agregar botón "Aprobar PDF" y "Crear Flip-book" con lógica de estados. Verificación: flip-book solo se habilita tras aprobación.

## 7. Verificación end-to-end

- [ ] 7.1 Ejecutar `cargo test` y verificar todos pasan. Verificación: 0 fallos.
- [ ] 7.2 Ejecutar `cargo run -- servir` y probar todos los endpoints con `curl`. Verificación: todos responden correctamente.
- [ ] 7.3 Abrir formulario web en navegador y crear obra completa: agregar entradas, ordenar páginas, generar PDF, aprobar, generar flip-book. Verificación: flujo completo funciona sin errores.
- [ ] 7.4 Verificar que dos obras separadas no mezclan información. Verificación: crear dos obras, agregar entradas a cada una, confirmar que son independientes.

## Workflow follow-up

- Archive la prueba cuando los requisitos de revisión del proyecto queden satisfechos.
- Verificar el resultado archivado.