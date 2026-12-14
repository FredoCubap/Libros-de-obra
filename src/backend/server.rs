use crate::backend::db::{dir_fotos, DbState, Foto, MAX_BYTES_FOTO, MAX_FOTOS_POR_OBRA};
use crate::backend::generador::{self as flujo, ErrorFlujo};
use crate::modelo::{Contenido, EntradaBitacora, EstadoObra};
use anyhow::Result;
use axum::{
    routing::{get, post},
    http::StatusCode,
    extract::{DefaultBodyLimit, State, Path, Query},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::net::SocketAddr;
use tokio::task::spawn_blocking;
use image;

/// Estado compartido de la aplicación
#[derive(Clone)]
pub struct AppState {
    pub db: DbState,
}

/// Cuerpo de solicitud para crear una entrada
#[derive(Deserialize)]
pub struct CrearEntradaRequest {
    pub fecha: String,
    pub clima: String,
    pub personal_en_obra: u32,
    pub trabajos_realizados: String,
    pub materiales: Vec<String>,
    pub incidencias: String,
    pub observaciones: String,
    pub firmado_por: Option<String>,
}

/// Cuerpo de solicitud para generar un libro
#[derive(Deserialize)]
pub struct GenerarLibroRequest {
    pub incluir_indice: Option<bool>,
    pub ppi: Option<u32>,
}


/// Respuesta de generación de libro
#[derive(Serialize)]
pub struct GenerarLibroResponse {
    pub token: String,
    pub ruta_pdf: String,
    pub ruta_html: Option<String>,
    pub url_pdf: String,
    pub url_html: Option<String>,
}

/// Crea una respuesta de error 500
fn error_response(e: impl std::string::ToString) -> axum::response::Response {
    axum::response::Response::builder()
        .status(500)
        .body(e.to_string().into())
        .unwrap()
}

/// Crea una respuesta con el código y mensaje dados (404, 409...)
fn respuesta(status: u16, msg: impl Into<String>) -> axum::response::Response {
    axum::response::Response::builder()
        .status(status)
        .body(msg.into().into())
        .unwrap()
}

/// Traduce un error del flujo a la respuesta HTTP: 404, 409 o 500.
fn respuesta_flujo(e: ErrorFlujo) -> axum::response::Response {
    match e {
        ErrorFlujo::NoEncontrada => respuesta(404, e.to_string()),
        ErrorFlujo::Conflicto(_) => respuesta(409, e.to_string()),
        ErrorFlujo::Otro(_) => error_response(e),
    }
}

/// Corre una operación del flujo (bloqueante: BD, typst) fuera del hilo async.
async fn en_hilo<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, ErrorFlujo> + Send + 'static,
) -> Result<T, axum::response::Response> {
    spawn_blocking(f).await
        .map_err(|e| error_response(format!("Join error: {e}")))?
        .map_err(respuesta_flujo)
}

/// Crea el router de Axum con todas las rutas
pub fn crear_router(db: DbState) -> Router {
    let state = AppState { db };

    Router::new()
        .route("/", get(formulario))
        .route("/api/v1/obras", post(crear_obra).get(listar_obras))
        .route("/api/v1/obras/:id", get(obtener_obra).put(actualizar_obra).delete(eliminar_obra))
        .route("/api/v1/obras/:id/contenido", get(obtener_contenido).put(guardar_contenido))
        .route("/api/v1/obras/:id/fotos",
            post(subir_foto).layer(DefaultBodyLimit::max(MAX_BYTES_FOTO)).get(listar_fotos))
        .route("/api/v1/obras/:id/fotos/:foto_id", get(servir_foto).delete(eliminar_foto))
        .route("/api/v1/obras/:id/entradas", post(crear_entrada).get(listar_entradas_handler))
        .route("/api/v1/obras/:id/entradas/:entrada_id", get(obtener_entrada_handler))
        .route("/api/v1/obras/:id/pdf", post(generar_pdf))
        .route("/api/v1/obras/:id/aprobar", post(aprobar_obra))
        .route("/api/v1/obras/:id/flipbook", post(generar_flipbook))
        .route("/api/v1/obras/:id/libro/:tipo", get(servir_libro))
        .with_state(state)
}

/// GET / — Formulario web, incrustado en el binario. Se sirve desde el mismo
/// origen que la API, así no hace falta habilitar CORS (que dejaría a cualquier
/// página web abierta en el navegador operar sobre este servidor local).
async fn formulario() -> axum::response::Html<&'static str> {
    axum::response::Html(include_str!("../../web/formulario/index.html"))
}

/// Inicia el servidor HTTP en el puerto dado
pub async fn iniciar_servidor(db: DbState, puerto: u16) -> Result<()> {
    let app = crear_router(db);
    let addr: SocketAddr = format!("127.0.0.1:{puerto}").parse()?;

    println!("Servidor iniciado en http://{addr}");
    println!("Formulario: abre http://{addr}/ en el navegador");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

/// POST /api/v1/obras — Crear una obra
async fn crear_obra(
    State(state): State<AppState>,
    Json(valor): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, axum::response::Response> {
    let mut payload = crate::modelo::Obra::desde_json(valor)
        .map_err(|e| respuesta(422, format!("Obra inválida: {e}")))?;
    // Una obra nueva no tiene fotos todavía: la portada se elige después de subirlas
    // (un obra.json importado puede traer una ruta de imagen que el servidor no tiene).
    payload.config.imagen_portada = None;
    let db = state.db.clone();
    let id = spawn_blocking(move || {
        let conn = db.lock().unwrap();
        crate::backend::db::crear_obra(&conn, &payload)
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))
    .and_then(|r| r.map_err(|e| error_response(format!("DB error: {e}"))))?;

    Ok(Json(serde_json::json!({ "id": id })))
}

/// GET /api/v1/obras — Listar obras
async fn listar_obras(
    State(state): State<AppState>,
) -> Result<Json<Vec<crate::modelo::Obra>>, axum::response::Response> {
    let db = state.db.clone();
    let obras = spawn_blocking(move || {
        let conn = db.lock().unwrap();
        crate::backend::db::listar_obras(&conn)
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))
    .and_then(|r| r.map_err(|e| error_response(format!("DB error: {e}"))))?;

    Ok(Json(obras))
}

/// PUT /api/v1/obras/:id — Actualizar datos y config de una obra.
/// Acepta el mismo JSON que POST /obras (también el formato anidado). 404 si no
/// existe, 409 si está archivada. Si ya tenía PDF, vuelve a borrador: cambia la
/// portada y hay que generar y aprobar de nuevo.
async fn actualizar_obra(
    State(state): State<AppState>,
    Path(obra_id): Path<i64>,
    Json(valor): Json<serde_json::Value>,
) -> Result<Json<crate::modelo::Obra>, axum::response::Response> {
    let payload = crate::modelo::Obra::desde_json(valor)
        .map_err(|e| respuesta(422, format!("Obra inválida: {e}")))?;
    let db = state.db.clone();
    spawn_blocking(move || {
        let conn = db.lock().unwrap();
        let db_err = |e: anyhow::Error| error_response(format!("DB error: {e}"));
        let obra = crate::backend::db::obtener_obra(&conn, obra_id).map_err(db_err)?
            .ok_or_else(|| respuesta(404, "Obra no encontrada"))?;
        if obra.estado == EstadoObra::Archivado {
            return Err(respuesta(409, "La obra está archivada"));
        }
        let fotos = crate::backend::db::listar_fotos(&conn, obra_id).map_err(db_err)?;
        validar_fotos(payload.config.imagen_portada.as_deref(), &fotos, obra_id)?;
        crate::backend::db::actualizar_obra(&conn, obra_id, &payload).map_err(db_err)?;
        if obra.estado != EstadoObra::Borrador {
            crate::backend::db::actualizar_estado_obra(&conn, obra_id, &EstadoObra::Borrador).map_err(db_err)?;
        }
        crate::backend::db::obtener_obra(&conn, obra_id).map_err(db_err)?
            .map(Json)
            .ok_or_else(|| respuesta(404, "Obra no encontrada"))
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))?
}

/// DELETE /api/v1/obras/:id — Eliminar una obra con sus entradas y registros.
/// 204 si se eliminó, 404 si no existe.
async fn eliminar_obra(
    State(state): State<AppState>,
    Path(obra_id): Path<i64>,
) -> Result<StatusCode, axum::response::Response> {
    let db = state.db.clone();
    let (eliminada, fotos) = spawn_blocking(move || {
        let conn = db.lock().unwrap();
        // Las filas de fotos caen por ON DELETE CASCADE: se anotan antes para borrar los archivos.
        let fotos = crate::backend::db::listar_fotos(&conn, obra_id)?;
        Ok::<_, anyhow::Error>((crate::backend::db::eliminar_obra(&conn, obra_id)?, fotos))
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))
    .and_then(|r| r.map_err(|e| error_response(format!("DB error: {e}"))))?;
    if !eliminada {
        return Err(respuesta(404, "Obra no encontrada"));
    }
    let mut borrados_con_error: Vec<String> = Vec::new();
    for foto in fotos {
        if let Err(e) = std::fs::remove_file(dir_fotos().join(&foto.archivo)) {
            if e.kind() != std::io::ErrorKind::NotFound {
                borrados_con_error.push(format!("no se pudo borrar {}: {e}", foto.archivo));
                eprintln!("eliminar_obra: {}", borrados_con_error.last().unwrap());
            }
        }
    }
    if !borrados_con_error.is_empty() {
        eprintln!("eliminar_obra: advertencia — {} archivo(s) de foto huérfano(s) en disco", borrados_con_error.len());
    }
    Ok(StatusCode::NO_CONTENT)
}

// ========== Fotos ==========

/// Formato de una imagen por su firma de bytes: (extensión, tipo MIME).
/// Solo los que typst compila y sirven en un libro: JPG, PNG y WebP.
/// Valida además que el contenido sea realmente decodable como imagen
/// (rechaza polyglots con firma válida pero contenido no imagen).
fn formato_imagen(b: &[u8]) -> Option<(&'static str, &'static str)> {
    let (ext, mime) = if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        ("jpg", "image/jpeg")
    } else if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        ("png", "image/png")
    } else if b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        ("webp", "image/webp")
    } else {
        return None;
    };
    // Rechazar archivos que tengan firma de imagen pero no sean decodables.
    image::load_from_memory(b).ok()?;
    Some((ext, mime))
}

/// 422 si la referencia (`fotos/<archivo>`) no es una foto subida a esta obra.
fn validar_fotos(referencia: Option<&str>, fotos: &[Foto], obra_id: i64) -> Result<(), axum::response::Response> {
    let Some(referencia) = referencia else { return Ok(()) };
    let es_de_la_obra = flujo::nombre_de_foto(referencia)
        .is_some_and(|nombre| fotos.iter().any(|f| f.archivo == nombre));
    if es_de_la_obra { Ok(()) } else {
        Err(respuesta(422, format!("La foto {referencia} no es de la obra {obra_id}")))
    }
}

/// Fotos de la obra con la URL para verlas y si el libro guardado las usa.
fn fotos_json(conn: &rusqlite::Connection, obra: &crate::modelo::Obra) -> anyhow::Result<serde_json::Value> {
    let obra_id = obra.id.unwrap_or_default();
    let mut con_contenido = obra.clone();
    con_contenido.contenido = crate::backend::db::obtener_contenido(conn, obra_id)?.unwrap_or_default();
    let en_uso = flujo::referencias_a_fotos(&con_contenido);
    let fotos: Vec<_> = crate::backend::db::listar_fotos(conn, obra_id)?.into_iter().map(|f| {
        let referencia = format!("fotos/{}", f.archivo);
        serde_json::json!({
            "id": f.id,
            "archivo": referencia,
            "url": format!("/api/v1/obras/{obra_id}/fotos/{}", f.id),
            "bytes": f.bytes,
            "en_uso": en_uso.contains(&referencia.as_str()),
        })
    }).collect();
    Ok(serde_json::json!({ "fotos": fotos, "maximo": MAX_FOTOS_POR_OBRA, "max_bytes": MAX_BYTES_FOTO }))
}

/// POST /api/v1/obras/:id/fotos — Subir una foto (el cuerpo es la imagen, sin multipart).
/// 413 si pasa de 10 MB, 415 si no es JPG/PNG/WebP, 409 si la obra ya tiene el
/// máximo de fotos o está archivada, 404 si no existe.
async fn subir_foto(
    State(state): State<AppState>,
    Path(obra_id): Path<i64>,
    cuerpo: Result<axum::body::Bytes, axum::extract::rejection::BytesRejection>,
) -> Result<Json<serde_json::Value>, axum::response::Response> {
    let demasiado_grande = || respuesta(413, format!("La imagen supera el máximo de {} MB", MAX_BYTES_FOTO / 1024 / 1024));
    let bytes = cuerpo.map_err(|e| if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
        demasiado_grande()
    } else {
        respuesta(e.status().as_u16(), e.body_text())
    })?;
    if bytes.len() > MAX_BYTES_FOTO {
        return Err(demasiado_grande());
    }
    let (ext, _) = formato_imagen(&bytes)
        .ok_or_else(|| respuesta(415, "Formato no admitido: sube una foto JPG, PNG o WebP"))?;
    let db = state.db.clone();
    spawn_blocking(move || {
        // Contar, escribir y registrar bajo el mismo lock: el máximo no se pasa
        // aunque lleguen subidas a la vez.
        let conn = db.lock().unwrap();
        let db_err = |e: anyhow::Error| error_response(format!("DB error: {e}"));
        let obra = crate::backend::db::obtener_obra(&conn, obra_id).map_err(db_err)?
            .ok_or_else(|| respuesta(404, "Obra no encontrada"))?;
        if obra.estado == EstadoObra::Archivado {
            return Err(respuesta(409, "La obra está archivada"));
        }
        if crate::backend::db::listar_fotos(&conn, obra_id).map_err(db_err)?.len() >= MAX_FOTOS_POR_OBRA {
            return Err(respuesta(409, format!(
                "La versión gratuita admite hasta {MAX_FOTOS_POR_OBRA} fotos por obra, contando la portada")));
        }
        let archivo = format!("{}.{ext}", uuid::Uuid::new_v4());
        let carpeta = dir_fotos();
        let ruta = carpeta.join(&archivo);
        std::fs::create_dir_all(&carpeta)
            .and_then(|_| std::fs::write(&ruta, &bytes))
            .map_err(|e| error_response(format!("No se pudo guardar la foto: {e}")))?;
        let id = crate::backend::db::insertar_foto(&conn, obra_id, &archivo, bytes.len())
            .inspect_err(|_| { let _ = std::fs::remove_file(&ruta); })
            .map_err(db_err)?;
        Ok(Json(serde_json::json!({
            "id": id,
            "archivo": format!("fotos/{archivo}"),
            "url": format!("/api/v1/obras/{obra_id}/fotos/{id}"),
            "bytes": bytes.len(),
        })))
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))?
}

/// GET /api/v1/obras/:id/fotos — Fotos de la obra, con el máximo permitido.
async fn listar_fotos(
    State(state): State<AppState>,
    Path(obra_id): Path<i64>,
) -> Result<Json<serde_json::Value>, axum::response::Response> {
    let db = state.db.clone();
    spawn_blocking(move || {
        let conn = db.lock().unwrap();
        let db_err = |e: anyhow::Error| error_response(format!("DB error: {e}"));
        let obra = crate::backend::db::obtener_obra(&conn, obra_id).map_err(db_err)?
            .ok_or_else(|| respuesta(404, "Obra no encontrada"))?;
        fotos_json(&conn, &obra).map(Json).map_err(db_err)
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))?
}

/// GET /api/v1/obras/:id/fotos/:foto_id — La imagen (404 si no es de la obra).
async fn servir_foto(
    State(state): State<AppState>,
    Path((obra_id, foto_id)): Path<(i64, i64)>,
) -> Result<axum::response::Response, axum::response::Response> {
    let db = state.db.clone();
    let foto = spawn_blocking(move || {
        let conn = db.lock().unwrap();
        crate::backend::db::obtener_foto(&conn, obra_id, foto_id)
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))?
    .map_err(|e| error_response(format!("DB error: {e}")))?
    .ok_or_else(|| respuesta(404, "Foto no encontrada"))?;
    let ruta = dir_fotos().join(&foto.archivo);
    let bytes = std::fs::read(&ruta).map_err(|_| respuesta(404, "Foto no encontrada en disco"))?;
    let (_, mime) = formato_imagen(&bytes).unwrap_or(("", "application/octet-stream"));
    Ok(axum::response::Response::builder()
        .status(200)
        .header("content-type", mime)
        .body(bytes.into())
        .unwrap())
}

/// DELETE /api/v1/obras/:id/fotos/:foto_id — 204; 404 si no es de la obra;
/// 409 si es la portada o está en el orden de páginas guardado.
async fn eliminar_foto(
    State(state): State<AppState>,
    Path((obra_id, foto_id)): Path<(i64, i64)>,
) -> Result<StatusCode, axum::response::Response> {
    let db = state.db.clone();
    spawn_blocking(move || {
        let conn = db.lock().unwrap();
        let db_err = |e: anyhow::Error| error_response(format!("DB error: {e}"));
        let obra = crate::backend::db::obtener_obra(&conn, obra_id).map_err(db_err)?
            .ok_or_else(|| respuesta(404, "Obra no encontrada"))?;
        let foto = crate::backend::db::obtener_foto(&conn, obra_id, foto_id).map_err(db_err)?
            .ok_or_else(|| respuesta(404, "Foto no encontrada"))?;
        let referencia = format!("fotos/{}", foto.archivo);
        let mut con_contenido = obra.clone();
        con_contenido.contenido = crate::backend::db::obtener_contenido(&conn, obra_id).map_err(db_err)?.unwrap_or_default();
        if flujo::referencias_a_fotos(&con_contenido).contains(&referencia.as_str()) {
            return Err(respuesta(409, "La foto está en uso en el libro (portada o páginas): quítala del libro primero"));
        }
        match std::fs::remove_file(dir_fotos().join(&foto.archivo)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound =>
                return Err(error_response(format!("No se pudo borrar el archivo de la foto: {e}"))),
            _ => {}
        }
        crate::backend::db::eliminar_foto(&conn, foto_id).map_err(db_err)?;
        Ok(StatusCode::NO_CONTENT)
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))?
}

/// GET /api/v1/obras/:id/contenido — Orden de páginas de la obra.
/// En los bloques entrada_bitacora, `ref` es el id de la entrada. Si nunca se
/// guardó un orden, devuelve el de siempre (portada, índice, entradas).
async fn obtener_contenido(
    State(state): State<AppState>,
    Path(obra_id): Path<i64>,
) -> Result<Json<Vec<Contenido>>, axum::response::Response> {
    let db = state.db.clone();
    spawn_blocking(move || {
        let conn = db.lock().unwrap();
        let db_err = |e: anyhow::Error| error_response(format!("DB error: {e}"));
        crate::backend::db::obtener_obra(&conn, obra_id).map_err(db_err)?
            .ok_or_else(|| respuesta(404, "Obra no encontrada"))?;
        let entradas = crate::backend::db::listar_entradas_obra(&conn, obra_id).map_err(db_err)?;
        let guardado = crate::backend::db::obtener_contenido(&conn, obra_id).map_err(db_err)?;
        Ok(Json(crate::backend::generador::contenido_por_ids(guardado, &entradas)))
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))?
}

/// PUT /api/v1/obras/:id/contenido — Guardar el orden de páginas del editor.
/// 404 si la obra no existe, 409 si está archivada, 422 si está vacío o refiere
/// entradas que no son de la obra. Si ya tenía PDF, vuelve a borrador.
async fn guardar_contenido(
    State(state): State<AppState>,
    Path(obra_id): Path<i64>,
    Json(contenido): Json<Vec<Contenido>>,
) -> Result<Json<Vec<Contenido>>, axum::response::Response> {
    if contenido.is_empty() {
        return Err(respuesta(422, "El libro necesita al menos una página"));
    }
    let db = state.db.clone();
    spawn_blocking(move || {
        let conn = db.lock().unwrap();
        let db_err = |e: anyhow::Error| error_response(format!("DB error: {e}"));
        let obra = crate::backend::db::obtener_obra(&conn, obra_id).map_err(db_err)?
            .ok_or_else(|| respuesta(404, "Obra no encontrada"))?;
        if obra.estado == EstadoObra::Archivado {
            return Err(respuesta(409, "La obra está archivada"));
        }
        let entradas = crate::backend::db::listar_entradas_obra(&conn, obra_id).map_err(db_err)?;
        for bloque in &contenido {
            if let Contenido::EntradaBitacora { r#ref } = bloque {
                if !entradas.iter().any(|e| e.id == Some(*r#ref as i64)) {
                    return Err(respuesta(422, format!("La entrada {ref} no es de la obra {obra_id}")));
                }
            }
        }
        let fotos = crate::backend::db::listar_fotos(&conn, obra_id).map_err(db_err)?;
        for bloque in &contenido {
            if let Contenido::Foto { archivo, .. } = bloque {
                validar_fotos(Some(archivo), &fotos, obra_id)?;
            }
        }
        // Límite temporal v1.0.0 (gratuito): máximo 6 fotos por obra,
        // contando la portada. Se elimina en v1.0.1 (versiones de pago).
        let mut archivos_distintos: HashSet<&str> = HashSet::new();
        if let Some(portada) = obra.config.imagen_portada.as_deref() {
            if let Some(nombre) = flujo::nombre_de_foto(portada) {
                archivos_distintos.insert(nombre);
            }
        }
        for bloque in &contenido {
            if let Contenido::Foto { archivo, .. } = bloque {
                if let Some(nombre) = flujo::nombre_de_foto(archivo) {
                    archivos_distintos.insert(nombre);
                }
            }
        }
        if archivos_distintos.len() > MAX_FOTOS_POR_OBRA {
            return Err(respuesta(422, format!(
                "La versión gratuita admite hasta {MAX_FOTOS_POR_OBRA} fotos por obra, contando la portada")));
        }
        crate::backend::db::guardar_contenido(&conn, obra_id, &contenido).map_err(db_err)?;
        if obra.estado != EstadoObra::Borrador {
            crate::backend::db::actualizar_estado_obra(&conn, obra_id, &EstadoObra::Borrador).map_err(db_err)?;
        }
        Ok(Json(crate::backend::generador::contenido_por_ids(Some(contenido), &entradas)))
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))?
}

/// GET /api/v1/obras/:id — Obtener una obra por ID
async fn obtener_obra(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<crate::modelo::Obra>, axum::response::Response> {
    let db = state.db.clone();
    let obra = spawn_blocking(move || {
        let conn = db.lock().unwrap();
        crate::backend::db::obtener_obra(&conn, id)
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))
    .and_then(|r| r.map_err(|e| error_response(format!("DB error: {e}"))))?;

    match obra {
        Some(o) => Ok(Json(o)),
        None => Err(axum::response::Response::builder()
            .status(404)
            .body("Obra no encontrada".into())
            .unwrap()),
    }
}

/// POST /api/v1/obras/:id/entradas — Crear una entrada de bitácora
async fn crear_entrada(
    State(state): State<AppState>,
    Path(obra_id): Path<i64>,
    Json(payload): Json<CrearEntradaRequest>,
) -> Result<Json<serde_json::Value>, axum::response::Response> {
    let db = state.db.clone();
    let entrada = EntradaBitacora {
        id: None,
        obra_id,
        orden: None,
        fecha: payload.fecha,
        clima: payload.clima,
        personal_en_obra: payload.personal_en_obra,
        trabajos_realizados: payload.trabajos_realizados,
        materiales: payload.materiales,
        incidencias: payload.incidencias,
        observaciones: payload.observaciones,
        fotos: vec![],
        firmado_por: payload.firmado_por,
        hash: None,
    };

    // Comprobar y escribir bajo el mismo lock. 404 si la obra no existe, 409 si
    // está archivada. Si ya tenía PDF (generado, aprobado o con flip-book), vuelve
    // a borrador: el contenido cambió y hay que generar y aprobar de nuevo.
    let id = spawn_blocking(move || {
        let conn = db.lock().unwrap();
        let obra = crate::backend::db::obtener_obra(&conn, obra_id)
            .map_err(|e| error_response(format!("DB error: {e}")))?
            .ok_or_else(|| respuesta(404, "Obra no encontrada"))?;
        if obra.estado == EstadoObra::Archivado {
            return Err(respuesta(409, "La obra está archivada"));
        }
        let id = crate::backend::db::insertar_entrada(&conn, obra_id, &entrada)
            .map_err(|e| error_response(format!("DB error: {e}")))?;
        if obra.estado != EstadoObra::Borrador {
            crate::backend::db::actualizar_estado_obra(&conn, obra_id, &EstadoObra::Borrador)
                .map_err(|e| error_response(format!("DB error: {e}")))?;
        }
        Ok(id)
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))??;

    Ok(Json(serde_json::json!({ "id": id })))
}

/// GET /api/v1/obras/:id/entradas — Listar entradas de una obra
async fn listar_entradas_handler(
    State(state): State<AppState>,
    Path(obra_id): Path<i64>,
) -> Result<Json<Vec<EntradaBitacora>>, axum::response::Response> {
    let db = state.db.clone();
    let entradas = spawn_blocking(move || {
        let conn = db.lock().unwrap();
        crate::backend::db::listar_entradas_obra(&conn, obra_id)
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))
    .and_then(|r| r.map_err(|e| error_response(format!("DB error: {e}"))))?;

    Ok(Json(entradas))
}

/// GET /api/v1/obras/:id/entradas/:entrada_id — Obtener una entrada por ID
async fn obtener_entrada_handler(
    State(state): State<AppState>,
    Path((obra_id, entrada_id)): Path<(i64, i64)>,
) -> Result<Json<EntradaBitacora>, axum::response::Response> {
    let db = state.db.clone();
    let entrada = spawn_blocking(move || {
        let conn = db.lock().unwrap();
        crate::backend::db::obtener_entrada(&conn, obra_id, entrada_id)
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))
    .and_then(|r| r.map_err(|e| error_response(format!("DB error: {e}"))))?;

    match entrada {
        Some(e) => Ok(Json(e)),
        None => Err(axum::response::Response::builder()
            .status(404)
            .body("Entrada no encontrada".into())
            .unwrap()),
    }
}

/// POST /api/v1/obras/:id/pdf — Generar PDF (deja la obra en pdf_generado)
async fn generar_pdf(
    State(state): State<AppState>,
    Path(obra_id): Path<i64>,
    Json(payload): Json<GenerarLibroRequest>,
) -> Result<Json<GenerarLibroResponse>, axum::response::Response> {
    let db = state.db.clone();
    let ppi = payload.ppi.unwrap_or(150);
    // incluir_indice: None toma el de la config de la obra.
    en_hilo(move || flujo::generar_pdf(&db, obra_id, payload.incluir_indice, ppi)).await.map(Json)
}

/// POST /api/v1/obras/:id/aprobar — Aprobar PDF
async fn aprobar_obra(
    State(state): State<AppState>,
    Path(obra_id): Path<i64>,
) -> Result<Json<serde_json::Value>, axum::response::Response> {
    let db = state.db.clone();
    en_hilo(move || flujo::aprobar(&db, obra_id)).await?;
    Ok(Json(serde_json::json!({ "estado": "aprobado" })))
}

/// POST /api/v1/obras/:id/flipbook — Generar flip-book (solo si aprobado)
async fn generar_flipbook(
    State(state): State<AppState>,
    Path(obra_id): Path<i64>,
) -> Result<Json<GenerarLibroResponse>, axum::response::Response> {
    let db = state.db.clone();
    en_hilo(move || flujo::crear_flipbook(&db, obra_id)).await.map(Json)
}

/// Parámetros de consulta de la descarga
#[derive(Deserialize)]
pub struct DescargaQuery {
    pub token: Option<String>,
}

/// GET /api/v1/obras/:id/libro/:tipo[?token=...] — Descargar un libro generado.
/// Con token, entrega exactamente ese archivo (debe ser de la obra y del tipo);
/// sin token, el más reciente del tipo. 404 si no hay.
async fn servir_libro(
    State(state): State<AppState>,
    Path((obra_id, tipo)): Path<(i64, String)>,
    Query(query): Query<DescargaQuery>,
) -> Result<axum::response::Response, axum::response::Response> {
    let db = state.db.clone();
    let tipo_buscado = tipo.clone();
    let archivo = spawn_blocking(move || {
        let conn = db.lock().unwrap();
        match query.token {
            Some(token) => crate::backend::db::obtener_archivo_por_token(&conn, obra_id, &token)
                .map(|a| a.filter(|(_, t)| *t == tipo_buscado)),
            None => crate::backend::db::listar_archivos_generados(&conn, obra_id)
                .map(|v| v.into_iter().find(|(_, t, _)| *t == tipo_buscado).map(|(r, t, _)| (r, t))),
        }
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))
    .and_then(|r| r.map_err(|e| error_response(format!("DB error: {e}"))))?;

    let (ruta_archivo, _) = archivo.ok_or_else(|| {
        axum::response::Response::builder()
            .status(404)
            .body(format!("Archivo {tipo} no encontrado").into())
            .unwrap()
    })?;

    let ruta = std::path::Path::new(&ruta_archivo);
    if !ruta.exists() {
        return Err(axum::response::Response::builder()
            .status(404)
            .body("Archivo no encontrado en disco".into())
            .unwrap());
    }

    let contenido = std::fs::read(ruta)
        .map_err(|e| error_response(format!("Error leyendo archivo: {e}")))?;

    let content_type = if tipo == "pdf" {
        "application/pdf"
    } else if tipo == "html" {
        "text/html"
    } else {
        "application/octet-stream"
    };

    Ok(axum::response::Response::builder()
        .status(200)
        .header("content-type", content_type)
        .header("content-disposition", format!("attachment; filename=\"libro-obra.{tipo}\""))
        .body(contenido.into())
        .unwrap())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::db::{actualizar_estado_obra, init_db, insertar_archivo_generado};
    use crate::modelo::{ConfigObra, Obra, TipoArchivo};
    use crate::backend::generador::{generar_flipbook_desde_pdf, generar_libro_desde_bd};

    async fn estado_obra(db: DbState, obra_id: i64) -> Result<EstadoObra, ErrorFlujo> {
        let conn = db.lock().unwrap();
        Ok(crate::backend::db::obtener_obra(&conn, obra_id)?.ok_or(ErrorFlujo::NoEncontrada)?.estado)
    }

    /// Base SQLite en memoria (la crea y descarta el test; no toca libros.db).
    fn estado_con_obra() -> (AppState, i64) {
        let db = init_db(":memory:").unwrap();
        let obra = Obra {
            id: None,
            nombre: "N".into(),
            ubicacion: "U".into(),
            propietario: "P".into(),
            contratista: "C".into(),
            director_obra: "D".into(),
            // Aunque el cliente mande "aprobado", la obra nueva nace en borrador.
            estado: EstadoObra::Aprobado,
            fecha_creacion: String::new(),
            config: ConfigObra {
                titulo_portada: "T".into(),
                subtitulo_portada: "S".into(),
                imagen_portada: None,
                incluir_indice: true,
                incluir_flipbook: true,
                autor: None,
                fecha_emision: None,
            },
            entradas_bitacora: vec![],
            contenido: vec![],
        };
        let id = crate::backend::db::crear_obra(&db.lock().unwrap(), &obra).unwrap();
        (AppState { db }, id)
    }

    #[tokio::test]
    async fn flujo_de_estados_se_cumple() {
        let (state, id) = estado_con_obra();
        assert_eq!(estado_obra(state.db.clone(), id).await.unwrap(), EstadoObra::Borrador);

        // Desde borrador no se aprueba ni se genera flip-book.
        let r = aprobar_obra(State(state.clone()), Path(id)).await.unwrap_err();
        assert_eq!(r.status(), 409);
        let r = generar_flipbook(State(state.clone()), Path(id)).await.err().unwrap();
        assert_eq!(r.status(), 409);

        // Con el PDF generado sí se aprueba.
        actualizar_estado_obra(&state.db.lock().unwrap(), id, &EstadoObra::PdfGenerado).unwrap();
        let _ = aprobar_obra(State(state.clone()), Path(id)).await.unwrap();
        assert_eq!(estado_obra(state.db.clone(), id).await.unwrap(), EstadoObra::Aprobado);

        // Obra inexistente: 404.
        let r = aprobar_obra(State(state.clone()), Path(999)).await.unwrap_err();
        assert_eq!(r.status(), 404);
    }

    #[tokio::test]
    async fn obra_devuelve_su_config_y_no_presta_entradas_ajenas() {
        let (state, id) = estado_con_obra();
        let obra = obtener_obra(State(state.clone()), Path(id)).await.unwrap().0;
        assert_eq!(obra.config.titulo_portada, "T");
        let obras = listar_obras(State(state.clone())).await.unwrap().0;
        assert_eq!(obras[0].config.subtitulo_portada, "S");

        let entrada = || CrearEntradaRequest {
            fecha: "2026-01-05".into(),
            clima: "Sol".into(),
            personal_en_obra: 3,
            trabajos_realizados: "Trabajo".into(),
            materiales: vec![],
            incidencias: "".into(),
            observaciones: "".into(),
            firmado_por: None,
        };
        let r = crear_entrada(State(state.clone()), Path(id), Json(entrada())).await.unwrap().0;
        let entrada_id = r["id"].as_i64().unwrap();
        assert!(obtener_entrada_handler(State(state.clone()), Path((id, entrada_id))).await.is_ok());
        // Desde otra obra, la entrada no existe.
        let r = obtener_entrada_handler(State(state.clone()), Path((id + 1, entrada_id))).await.unwrap_err();
        assert_eq!(r.status(), 404);
        // Obra inexistente: 404; obra archivada: 409.
        let r = crear_entrada(State(state.clone()), Path(999), Json(entrada())).await.unwrap_err();
        assert_eq!(r.status(), 404);
        // Una entrada nueva en una obra aprobada la devuelve a borrador.
        actualizar_estado_obra(&state.db.lock().unwrap(), id, &EstadoObra::Aprobado).unwrap();
        let _ = crear_entrada(State(state.clone()), Path(id), Json(entrada())).await.unwrap();
        assert_eq!(estado_obra(state.db.clone(), id).await.unwrap(), EstadoObra::Borrador);
        actualizar_estado_obra(&state.db.lock().unwrap(), id, &EstadoObra::Archivado).unwrap();
        let r = crear_entrada(State(state.clone()), Path(id), Json(entrada())).await.unwrap_err();
        assert_eq!(r.status(), 409);
        // Las FOREIGN KEY están activas: no se puede insertar una entrada huérfana.
        let huerfana = EntradaBitacora {
            id: None, obra_id: 999, orden: None, fecha: "f".into(), clima: "c".into(),
            personal_en_obra: 1, trabajos_realizados: "t".into(), materiales: vec![],
            incidencias: "".into(), observaciones: "".into(), fotos: vec![], firmado_por: None, hash: None,
        };
        assert!(crate::backend::db::insertar_entrada(&state.db.lock().unwrap(), 999, &huerfana).is_err());
    }

    #[test]
    fn pdf_y_html_de_una_generacion_pueden_registrarse_juntos() {
        let (state, id) = estado_con_obra();
        let conn = state.db.lock().unwrap();
        // Así registra el generador: un token distinto por archivo (token_acceso es UNIQUE).
        insertar_archivo_generado(&conn, id, &TipoArchivo::Pdf, "a.pdf", &uuid::Uuid::new_v4().to_string()).unwrap();
        insertar_archivo_generado(&conn, id, &TipoArchivo::Html, "a.html", &uuid::Uuid::new_v4().to_string()).unwrap();
        // Repetir un token sigue fallando, que es lo que rompía /flipbook.
        insertar_archivo_generado(&conn, id, &TipoArchivo::Pdf, "b.pdf", "mismo").unwrap();
        assert!(insertar_archivo_generado(&conn, id, &TipoArchivo::Html, "b.html", "mismo").is_err());
    }

    /// Requiere el binario `typst`: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn generar_pdf_y_flipbook_registra_ambos_archivos() {
        let (state, id) = estado_con_obra();
        let entrada = EntradaBitacora {
            id: None, obra_id: id, orden: None, fecha: "2026-01-05".into(), clima: "Sol".into(),
            personal_en_obra: 3, trabajos_realizados: "Trabajo".into(), materiales: vec![],
            incidencias: "".into(), observaciones: "".into(), fotos: vec![], firmado_por: None, hash: None,
        };
        crate::backend::db::insertar_entrada(&state.db.lock().unwrap(), id, &entrada).unwrap();
        let dir = std::env::temp_dir().join(format!("libro-obra-test-{}", uuid::Uuid::new_v4()));
        let r = generar_libro_desde_bd(&state.db, id, Some(true), 72, dir.to_str().unwrap()).unwrap();
        assert!(std::path::Path::new(&r.ruta_pdf).exists());
        assert!(r.ruta_html.is_none(), "el PDF no genera flip-book");
        // Una segunda generación va a su propia carpeta: no pisa ni mezcla páginas.
        let r2 = generar_libro_desde_bd(&state.db, id, None, 72, dir.to_str().unwrap()).unwrap();
        let carpeta = |p: &str| std::path::Path::new(p).parent().unwrap().to_path_buf();
        assert_ne!(carpeta(&r.ruta_pdf), carpeta(&r2.ruta_pdf));
        assert!(std::path::Path::new(&r.ruta_pdf).exists());
        // El flip-book sale de las páginas del último PDF, sin regenerar.
        let f = generar_flipbook_desde_pdf(&state.db, id).unwrap();
        assert_eq!(f.ruta_pdf, r2.ruta_pdf);
        assert!(f.url_pdf.ends_with(&format!("?token={}", r2.token)));
        let html = f.ruta_html.unwrap();
        assert_eq!(carpeta(&html), carpeta(&r2.ruta_pdf));
        assert!(std::fs::read_to_string(&html).unwrap().contains("data:image/png;base64,"));
        let archivos = crate::backend::db::listar_archivos_generados(&state.db.lock().unwrap(), id).unwrap();
        assert_eq!(archivos.len(), 3);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn put_actualiza_la_obra_y_la_devuelve_a_borrador() {
        let (state, id) = estado_con_obra();
        actualizar_estado_obra(&state.db.lock().unwrap(), id, &EstadoObra::Aprobado).unwrap();
        // Formato anidado, como el del formulario.
        let cambios = serde_json::json!({
            "obra": { "nombre": "Torre A", "ubicacion": "U2", "propietario": "P2",
                      "contratista": "C2", "director_obra": "D2" },
            "config": { "titulo_portada": "Libro Torre A", "subtitulo_portada": "S2",
                        "incluir_indice": false, "incluir_flipbook": true },
            "estado": "aprobado"
        });
        let obra = actualizar_obra(State(state.clone()), Path(id), Json(cambios.clone())).await.unwrap().0;
        assert_eq!(obra.nombre, "Torre A");
        assert_eq!(obra.config.titulo_portada, "Libro Torre A");
        assert!(!obra.config.incluir_indice);
        // El estado no se cambia desde el payload: tenía PDF, vuelve a borrador.
        assert_eq!(obra.estado, EstadoObra::Borrador);

        let r = actualizar_obra(State(state.clone()), Path(999), Json(cambios.clone())).await.unwrap_err();
        assert_eq!(r.status(), 404);
        let r = actualizar_obra(State(state.clone()), Path(id), Json(serde_json::json!({}))).await.unwrap_err();
        assert_eq!(r.status(), 422);
        actualizar_estado_obra(&state.db.lock().unwrap(), id, &EstadoObra::Archivado).unwrap();
        let r = actualizar_obra(State(state), Path(id), Json(cambios)).await.unwrap_err();
        assert_eq!(r.status(), 409);
    }

    #[tokio::test]
    async fn delete_elimina_la_obra_con_todo_lo_suyo() {
        let (state, id) = estado_con_obra();
        let otra = {
            let conn = state.db.lock().unwrap();
            let obra = crate::backend::db::obtener_obra(&conn, id).unwrap().unwrap();
            crate::backend::db::crear_obra(&conn, &obra).unwrap()
        };
        let entrada = |obra_id| EntradaBitacora {
            id: None, obra_id, orden: None, fecha: "f".into(), clima: "c".into(),
            personal_en_obra: 1, trabajos_realizados: "t".into(), materiales: vec![],
            incidencias: "".into(), observaciones: "".into(), fotos: vec![], firmado_por: None, hash: None,
        };
        {
            let conn = state.db.lock().unwrap();
            crate::backend::db::insertar_entrada(&conn, id, &entrada(id)).unwrap();
            crate::backend::db::insertar_entrada(&conn, otra, &entrada(otra)).unwrap();
            insertar_archivo_generado(&conn, id, &TipoArchivo::Pdf, "a.pdf", "t-a").unwrap();
        }

        assert_eq!(eliminar_obra(State(state.clone()), Path(id)).await.unwrap(), StatusCode::NO_CONTENT);
        assert_eq!(eliminar_obra(State(state.clone()), Path(id)).await.unwrap_err().status(), 404);

        let conn = state.db.lock().unwrap();
        let contar = |tabla: &str| -> i64 {
            conn.query_row(&format!("SELECT COUNT(*) FROM {tabla} WHERE obra_id = ?1"), [id], |r| r.get(0)).unwrap()
        };
        assert_eq!(contar("config_obra"), 0);
        assert_eq!(contar("entradas_bitacora"), 0);
        assert_eq!(contar("archivos_generados"), 0);
        // La otra obra queda intacta.
        assert!(crate::backend::db::obtener_obra(&conn, otra).unwrap().is_some());
        assert_eq!(crate::backend::db::listar_entradas_obra(&conn, otra).unwrap().len(), 1);
    }

    #[tokio::test]
    async fn contenido_se_guarda_valida_y_devuelve_a_borrador() {
        let (state, id) = estado_con_obra();
        let entrada = |obra_id| EntradaBitacora {
            id: None, obra_id, orden: None, fecha: "f".into(), clima: "c".into(),
            personal_en_obra: 1, trabajos_realizados: "t".into(), materiales: vec![],
            incidencias: "".into(), observaciones: "".into(), fotos: vec![], firmado_por: None, hash: None,
        };
        let (e1, e2) = {
            let conn = state.db.lock().unwrap();
            (crate::backend::db::insertar_entrada(&conn, id, &entrada(id)).unwrap() as usize,
             crate::backend::db::insertar_entrada(&conn, id, &entrada(id)).unwrap() as usize)
        };
        // Sin orden guardado: el de siempre.
        let c = obtener_contenido(State(state.clone()), Path(id)).await.unwrap().0;
        assert_eq!(serde_json::to_value(&c).unwrap(), serde_json::json!([
            {"tipo": "portada"}, {"tipo": "indice"},
            {"tipo": "entrada_bitacora", "datos": {"ref": e1}},
            {"tipo": "entrada_bitacora", "datos": {"ref": e2}},
        ]));

        // Guardar otro orden (aprobada -> vuelve a borrador) y leerlo de vuelta.
        actualizar_estado_obra(&state.db.lock().unwrap(), id, &EstadoObra::Aprobado).unwrap();
        let nuevo: Vec<Contenido> = serde_json::from_value(serde_json::json!([
            {"tipo": "portada"},
            {"tipo": "entrada_bitacora", "datos": {"ref": e2}},
            {"tipo": "texto_suelto", "datos": {"titulo": "Resumen", "cuerpo": "x"}},
            {"tipo": "entrada_bitacora", "datos": {"ref": e1}},
        ])).unwrap();
        let _ = guardar_contenido(State(state.clone()), Path(id), Json(nuevo.clone())).await.unwrap();
        assert_eq!(estado_obra(state.db.clone(), id).await.unwrap(), EstadoObra::Borrador);
        let c = obtener_contenido(State(state.clone()), Path(id)).await.unwrap().0;
        assert_eq!(serde_json::to_value(&c).unwrap(), serde_json::to_value(&nuevo).unwrap());

        // Entrada de otra obra o inexistente: 422; vacío: 422; obra inexistente: 404.
        let ajeno = vec![Contenido::EntradaBitacora { r#ref: 999 }];
        assert_eq!(guardar_contenido(State(state.clone()), Path(id), Json(ajeno)).await.unwrap_err().status(), 422);
        assert_eq!(guardar_contenido(State(state.clone()), Path(id), Json(vec![])).await.unwrap_err().status(), 422);
        assert_eq!(obtener_contenido(State(state.clone()), Path(999)).await.unwrap_err().status(), 404);
        actualizar_estado_obra(&state.db.lock().unwrap(), id, &EstadoObra::Archivado).unwrap();
        assert_eq!(guardar_contenido(State(state), Path(id), Json(nuevo)).await.unwrap_err().status(), 409);
    }

    #[tokio::test]
    async fn la_raiz_sirve_el_formulario() {
        let html = formulario().await.0;
        assert!(html.contains("<title>Libro de Obra"));
        assert!(html.contains("/api/v1"));
    }

    /// JPG 1×1 píxel negro generado con `image`, más relleno de ceros al final.
    /// image::load_from_memory lo decodifica porque se detiene en el EOI del JPEG.
    fn jpg_en_memoria(relleno: usize) -> axum::body::Bytes {
        let img = image::RgbImage::from_pixel(1, 1, image::Rgb([0, 0, 0]));
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::Jpeg).unwrap();
        let mut bytes = buf.into_inner();
        bytes.resize(bytes.len() + relleno, 0);
        bytes.into()
    }

    /// PNG 1×1 píxel negro generado con `image`.
    fn png_en_memoria() -> axum::body::Bytes {
        let img = image::RgbImage::from_pixel(1, 1, image::Rgb([0, 0, 0]));
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::Png).unwrap();
        buf.into_inner().into()
    }

    /// WebP 1×1 píxel negro generado con `image`.
    fn webp_en_memoria() -> axum::body::Bytes {
        let img = image::RgbImage::from_pixel(1, 1, image::Rgb([0, 0, 0]));
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::WebP).unwrap();
        buf.into_inner().into()
    }

    async fn subir(state: &AppState, obra_id: i64, cuerpo: axum::body::Bytes) -> Result<serde_json::Value, u16> {
        subir_foto(State(state.clone()), Path(obra_id), Ok(cuerpo)).await
            .map(|j| j.0).map_err(|r| r.status().as_u16())
    }

    #[tokio::test]
    async fn subir_fotos_valida_formato_tamano_y_maximo_por_obra() {
        let (state, id) = estado_con_obra();
        // Formatos por contenido: JPG, PNG y WebP sí; un PDF o algo vacío, no.
        assert!(subir(&state, id, jpg_en_memoria(100)).await.is_ok());
        assert!(subir(&state, id, png_en_memoria()).await.is_ok());
        assert!(subir(&state, id, webp_en_memoria()).await.is_ok());
        assert_eq!(subir(&state, id, b"%PDF-1.7".to_vec().into()).await, Err(415));
        assert_eq!(subir(&state, id, axum::body::Bytes::new()).await, Err(415));
        // Una imagen pequeña entra; una de 10 MB no (el overhead de `image` la supera).
        assert_eq!(subir(&state, id, jpg_en_memoria(MAX_BYTES_FOTO)).await, Err(413));
        // Hasta 6 entran, la 7.ª no.
        assert!(subir(&state, id, jpg_en_memoria(10)).await.is_ok());  // 4.ª
        assert!(subir(&state, id, jpg_en_memoria(10)).await.is_ok());  // 5.ª
        let sexta = subir(&state, id, jpg_en_memoria(10)).await.unwrap();  // 6.ª
        assert_eq!(subir(&state, id, jpg_en_memoria(10)).await, Err(409));  // 7.ª
        // Eliminar una libera un lugar.
        let foto_id = sexta["id"].as_i64().unwrap();
        assert_eq!(eliminar_foto(State(state.clone()), Path((id, foto_id))).await.unwrap(), StatusCode::NO_CONTENT);
        assert!(subir(&state, id, jpg_en_memoria(10)).await.is_ok());
        let lista = listar_fotos(State(state.clone()), Path(id)).await.unwrap().0;
        assert_eq!(lista["fotos"].as_array().unwrap().len(), 6);
        assert_eq!(lista["maximo"], 6);
        // Obra inexistente: 404; archivada: 409.
        assert_eq!(subir(&state, 999, jpg_en_memoria(10)).await, Err(404));
        let (state2, id2) = estado_con_obra();
        actualizar_estado_obra(&state2.db.lock().unwrap(), id2, &EstadoObra::Archivado).unwrap();
        assert_eq!(subir(&state2, id2, jpg_en_memoria(10)).await, Err(409));
        // Limpieza de los archivos de esta obra (carpeta temporal de tests).
        assert_eq!(eliminar_obra(State(state), Path(id)).await.unwrap(), StatusCode::NO_CONTENT);
    }

    #[tokio::test]
    async fn fotos_en_el_libro_solo_de_la_obra_y_no_se_borran_en_uso() {
        let (state, a) = estado_con_obra();
        let b = {
            let conn = state.db.lock().unwrap();
            let obra = crate::backend::db::obtener_obra(&conn, a).unwrap().unwrap();
            crate::backend::db::crear_obra(&conn, &obra).unwrap()
        };
        let foto_a = subir(&state, a, jpg_en_memoria(50)).await.unwrap();
        let foto_b = subir(&state, b, jpg_en_memoria(60)).await.unwrap();
        let (ref_a, ref_b) = (foto_a["archivo"].as_str().unwrap().to_string(), foto_b["archivo"].as_str().unwrap().to_string());
        let id_a = foto_a["id"].as_i64().unwrap();

        // Se sirve la imagen, pero no desde otra obra.
        let r = servir_foto(State(state.clone()), Path((a, id_a))).await.unwrap();
        assert_eq!(r.headers()["content-type"], "image/jpeg");
        let cuerpo = axum::body::to_bytes(r.into_body(), usize::MAX).await.unwrap();
        assert!(cuerpo.len() > 0, "La foto servida no debe estar vacía");
        assert_eq!(servir_foto(State(state.clone()), Path((b, id_a))).await.unwrap_err().status(), 404);

        // Página de foto: propia sí, ajena 422.
        let pagina = |archivo: &str| vec![Contenido::Portada, Contenido::Foto {
            archivo: archivo.into(), titulo: Some("Losa".into()), texto_informativo: None }];
        let _ = guardar_contenido(State(state.clone()), Path(a), Json(pagina(&ref_a))).await.unwrap();
        assert_eq!(guardar_contenido(State(state.clone()), Path(a), Json(pagina(&ref_b))).await.unwrap_err().status(), 422);
        assert_eq!(guardar_contenido(State(state.clone()), Path(a), Json(pagina("fotos/../libros.db"))).await.unwrap_err().status(), 422);

        // Portada: propia sí, ajena 422.
        let con_portada = |r: &str| serde_json::json!({"nombre": "N", "ubicacion": "U", "propietario": "P",
            "contratista": "C", "director_obra": "D", "config": {"titulo_portada": "T", "subtitulo_portada": "S",
            "imagen_portada": r, "incluir_indice": true, "incluir_flipbook": true}});
        assert_eq!(actualizar_obra(State(state.clone()), Path(a), Json(con_portada(&ref_b))).await.unwrap_err().status(), 422);
        let foto_portada = subir(&state, a, jpg_en_memoria(70)).await.unwrap();
        let ref_portada = foto_portada["archivo"].as_str().unwrap();
        let obra = actualizar_obra(State(state.clone()), Path(a), Json(con_portada(ref_portada))).await.unwrap().0;
        assert_eq!(obra.config.imagen_portada.as_deref(), Some(ref_portada));

        // En uso (página o portada): 409; la lista lo marca.
        let lista = listar_fotos(State(state.clone()), Path(a)).await.unwrap().0;
        assert!(lista["fotos"].as_array().unwrap().iter().all(|f| f["en_uso"] == true));
        assert_eq!(eliminar_foto(State(state.clone()), Path((a, id_a))).await.unwrap_err().status(), 409);
        let id_portada = foto_portada["id"].as_i64().unwrap();
        assert_eq!(eliminar_foto(State(state.clone()), Path((a, id_portada))).await.unwrap_err().status(), 409);
        // Foto de otra obra: 404.
        assert_eq!(eliminar_foto(State(state.clone()), Path((a, foto_b["id"].as_i64().unwrap()))).await.unwrap_err().status(), 404);

        // Una obra nueva no hereda la portada del JSON (todavía no tiene fotos).
        let nueva = crear_obra(State(state.clone()), Json(con_portada(&ref_a))).await.unwrap().0;
        let nueva = obtener_obra(State(state.clone()), Path(nueva["id"].as_i64().unwrap())).await.unwrap().0;
        assert_eq!(nueva.config.imagen_portada, None);

        // Eliminar la obra borra los archivos de sus fotos, y no los de la otra.
        let archivo = |r: &str| dir_fotos().join(flujo::nombre_de_foto(r).unwrap());
        assert!(archivo(&ref_a).exists());
        assert_eq!(eliminar_obra(State(state.clone()), Path(a)).await.unwrap(), StatusCode::NO_CONTENT);
        assert!(!archivo(&ref_a).exists() && !archivo(ref_portada).exists());
        assert!(archivo(&ref_b).exists());
        eliminar_obra(State(state), Path(b)).await.unwrap();
        assert!(!archivo(&ref_b).exists());
    }

    /// Requiere el binario `typst`: `cargo test -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn el_pdf_incluye_las_fotos_de_portada_y_de_pagina() {
        let (state, id) = estado_con_obra();
        let foto = |ruta: &str| axum::body::Bytes::from(std::fs::read(ruta).unwrap());
        let portada = subir(&state, id, foto("ejemplo/fotos/portada.jpg")).await.unwrap();
        let pagina = subir(&state, id, foto("ejemplo/fotos/01-cimiento.jpg")).await.unwrap();
        let (ref_portada, ref_pagina) = (portada["archivo"].as_str().unwrap(), pagina["archivo"].as_str().unwrap());
        let datos = serde_json::json!({"nombre": "Obra con fotos", "ubicacion": "U", "propietario": "P",
            "contratista": "C", "director_obra": "D", "config": {"titulo_portada": "Libro con fotos",
            "subtitulo_portada": "S", "imagen_portada": ref_portada, "incluir_indice": true, "incluir_flipbook": true}});
        let _ = actualizar_obra(State(state.clone()), Path(id), Json(datos)).await.unwrap();
        let _ = guardar_contenido(State(state.clone()), Path(id), Json(vec![
            Contenido::Portada,
            Contenido::Indice,
            Contenido::Foto { archivo: ref_pagina.into(), titulo: Some("Cimiento".into()),
                              texto_informativo: Some("Zapatas corridas.".into()) },
        ])).await.unwrap();

        let dir = std::env::temp_dir().join(format!("libro-obra-test-{}", uuid::Uuid::new_v4()));
        let r = generar_libro_desde_bd(&state.db, id, None, 72, dir.to_str().unwrap()).unwrap();
        let carpeta = std::path::Path::new(&r.ruta_pdf).parent().unwrap().to_path_buf();
        let typ = std::fs::read_to_string(carpeta.join("libro_generado.typ")).unwrap();
        // La portada va de fondo de página (render_portada); la foto, como #image.
        assert!(typ.contains(&format!("background: image(\"{ref_portada}\"")) && typ.contains(&format!("#image(\"{ref_pagina}\"")));
        assert!(carpeta.join(ref_portada).exists() && carpeta.join(ref_pagina).exists(), "fotos copiadas");
        println!("PDF de prueba: {}", r.ruta_pdf);
        eliminar_obra(State(state), Path(id)).await.unwrap();
    }

    #[tokio::test]
    async fn transicion_no_desarchiva_una_obra() {
        let (state, id) = estado_con_obra();
        actualizar_estado_obra(&state.db.lock().unwrap(), id, &EstadoObra::Archivado).unwrap();
        let r = flujo::transicion(&state.db, id, |e| *e != EstadoObra::Archivado,
            EstadoObra::PdfGenerado, "x").unwrap_err();
        assert!(matches!(r, ErrorFlujo::Conflicto(_)));
        assert_eq!(estado_obra(state.db.clone(), id).await.unwrap(), EstadoObra::Archivado);
    }

    #[tokio::test]
    async fn post_obras_acepta_el_json_anidado_del_ejemplo() {
        let (state, _) = estado_con_obra();
        let valor: serde_json::Value =
            serde_json::from_str(include_str!("../../ejemplo/obra.json")).unwrap();
        let r = crear_obra(State(state.clone()), Json(valor)).await.unwrap().0;
        let id = r["id"].as_i64().unwrap();
        let obra = obtener_obra(State(state.clone()), Path(id)).await.unwrap().0;
        assert_eq!(obra.director_obra, "María López Rodríguez");
        assert_eq!(obra.config.titulo_portada, "Libro de Obra — Los Robles");
        assert_eq!(obra.estado, EstadoObra::Borrador);
        // Sin datos de la obra: 422, no 500.
        let r = crear_obra(State(state), Json(serde_json::json!({}))).await.unwrap_err();
        assert_eq!(r.status(), 422);
    }

    #[test]
    fn crear_obra_no_deja_la_obra_a_medias_si_falla_la_config() {
        let (state, id) = estado_con_obra();
        let conn = state.db.lock().unwrap();
        // Ocupar de antemano la config de la próxima obra para que su INSERT falle.
        conn.execute_batch(&format!(
            "PRAGMA foreign_keys = OFF;
             INSERT INTO config_obra (obra_id, titulo_portada, subtitulo_portada) VALUES ({}, 'x', 'y');
             PRAGMA foreign_keys = ON;", id + 1)).unwrap();
        let obra = crate::backend::db::obtener_obra(&conn, id).unwrap().unwrap();
        assert!(crate::backend::db::crear_obra(&conn, &obra).is_err());
        assert_eq!(crate::backend::db::listar_obras(&conn).unwrap().len(), 1);
    }

    #[tokio::test]
    async fn servir_libro_entrega_el_archivo_mas_reciente_del_tipo() {
        let (state, id) = estado_con_obra();
        let dir = std::env::temp_dir().join(format!("libro-obra-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let viejo = dir.join("viejo.pdf");
        let nuevo = dir.join("nuevo.pdf");
        std::fs::write(&viejo, b"viejo").unwrap();
        std::fs::write(&nuevo, b"nuevo").unwrap();
        {
            let conn = state.db.lock().unwrap();
            insertar_archivo_generado(&conn, id, &TipoArchivo::Pdf, viejo.to_str().unwrap(), "t1").unwrap();
            insertar_archivo_generado(&conn, id, &TipoArchivo::Pdf, nuevo.to_str().unwrap(), "t2").unwrap();
        }

        let bajar = |tipo: &str, token: Option<&str>| servir_libro(
            State(state.clone()),
            Path((id, tipo.to_string())),
            Query(DescargaQuery { token: token.map(String::from) }),
        );
        let cuerpo = |r: axum::response::Response| async {
            assert_eq!(r.status(), 200);
            axum::body::to_bytes(r.into_body(), usize::MAX).await.unwrap()
        };
        // Sin token: el más reciente. Con token: exactamente ese archivo.
        assert_eq!(&cuerpo(bajar("pdf", None).await.unwrap()).await[..], b"nuevo");
        assert_eq!(&cuerpo(bajar("pdf", Some("t1")).await.unwrap()).await[..], b"viejo");
        // Token inexistente, de otro tipo o de otra obra: 404.
        assert_eq!(bajar("pdf", Some("nada")).await.unwrap_err().status(), 404);
        assert_eq!(bajar("html", Some("t1")).await.unwrap_err().status(), 404);
        assert_eq!(bajar("html", None).await.unwrap_err().status(), 404);
        let ajena = servir_libro(State(state.clone()), Path((id + 1, "pdf".into())),
            Query(DescargaQuery { token: Some("t1".into()) })).await.unwrap_err();
        assert_eq!(ajena.status(), 404);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
