Tareas a arreglar (agrupadas por commit)
Grupo 1 — Integridad disco/Borrado (server.rs)
T1. eliminar_foto: borrar archivo en disco ANTES que la fila de BD
- Estado actual: borra fila BD (línea 381) y luego el archivo (línea 382). Si el borrado de disco falla, el registro ya desapareció y el archivo queda huérfano sin poder reintentar.
- Cambio: remove_file primero; si falla con error distinto a NotFound, devolver error sin tocar la BD. Si el archivo se borró (o no existía), entonces eliminar la fila de BD. Así el cliente puede reintentar.
T2. eliminar_obra: no abortar el bucle de borrado de fotos al primer fallo
- Estado actual: return Err(...) dentro del for (línea 217) deja las fotos siguientes huérfanas en disco.
- Cambio: seguir borrando el resto de archivos aunque uno falle; acumular los errores y reportarlos (log por consola del servidor), pero devolver 204 si la obra se eliminó de BD correctamente.
Grupo 2 — Capa de datos (db.rs)
T3. dir_fotos(): no depender del CWD del proceso
- Estado actual: devuelve fotos/ relativo al working directory. Si el servidor arranca desde otro lado, las fotos se escriben en sitio equivocado.
- Cambio: leer variable de entorno LIBRO_OBRA_FOTOS_DIR. Si está definida, usarla. Si no, comportamiento actual (fotos/ relativo a CWD) para no romper nada. Documentar que en producción se define esta variable apuntando a la carpeta junto a libros.db.
T4. insertar_foto: validar que obra_id exista antes del INSERT
- Estado actual: no verifica la obra; depende enteramente de PRAGMA foreign_keys = ON en cada conexión.
- Cambio: llamar obtener_obra(conn, obra_id)? antes del INSERT; si no existe, devolver error claro. Protege la función de bajo nivel por sí misma.
Grupo 3 — Generador del libro (generador.rs)
T5. Limpiar fotos copiadas a dist/<token>/fotos/ si falla la generación después del paso 5b
- Estado actual: si falla typst, compilación o renombrado del PDF tras copiar las fotos, quedan archivos huérfanos en dist/.
- Cambio: envolver los pasos posteriores a la copia de fotos en un bloque que, ante error, borre salida_path (o al menos salida_path/fotos) antes de propagar el error.
T6. referencias_a_fotos: incluir fotos de entradas de bitácora (entrada.fotos)
- Estado actual: solo devuelve portada + bloques Contenido::Foto de contenido. Ignora entrada.fotos, así "en_uso" da falso negativo y se podría borrar una foto que una entrada de bitácora usa.
- Cambio: agregar las rutas de obra.entradas_bitacora.iter().flat_map(|e| &e.fotos) a las referencias devueltas.
Grupo 4 — Validación de archivo subido (server.rs)
T7. formato_imagen: validar que el archivo sea una imagen decodable, no solo magic numbers de 2-4 bytes
- Estado actual: un archivo que empiece con FF D8 FF pasa aunque sea HTML o JS polyglot.
- Cambio: agregar la crate image y usar image::load_from_memory(&bytes) para verificar que sea realmente decodable antes de aceptar el upload. Si prefieres no agregar dependencias, alternativas simples (verificar tamaño mínimo y marca final EOI/IEND), pero image es la forma correcta.
Grupo 5 — Códigos de error (baja prioridad, opcional)
T8. error_response: distinguir 4xx inesperadas de 500
- Estado actual: todo error inesperado (join, DB, E/S) devuelve 500.
- Cambio: crear una variante que acepte un status code para los errores de BD no anticipados (violation UNIQUE, etc.). Opcional, bajo prioridad.
Grupo 6 (commit separado — H8(db), se elimina en v1.0.1)
T9. guardar_contenido y actualizar_obra: respetar MAX_FOTOS_POR_OBRA = 6
- Contar fotos distintas en contenido + imagen_portada y rechazar si exceden 6. Validar que cada archivo exista en fotos_obra para la obra.
- Este va en su propio commit, con mensaje que deje claro que es temporal (v1.0.0 gratuito).
Qué NO entra en este plan (feature aparte, no bugfix)
- UI web de fotos: web/formulario/index.html no tiene ni un solo control para subir/ver/eliminar fotos. Eso es una nueva funcionalidad de frontend, no un arreglo de bug. Queda fuera de este plan de correcciones y se trataría como feature separada.