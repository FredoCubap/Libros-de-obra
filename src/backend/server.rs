use crate::backend::db::DbState;
use crate::backend::generador::{generar_flipbook_desde_pdf, generar_libro_desde_bd};
use crate::modelo::{Contenido, EntradaBitacora, EstadoObra};
use anyhow::Result;
use axum::{
    routing::{get, post},
    http::StatusCode,
    extract::{State, Path, Query},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use tokio::task::spawn_blocking;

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

/// Carpeta de salida fija: el cliente no elige dónde se escribe en disco.
const SALIDA: &str = "./dist";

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

/// Lee el estado actual de la obra; 404 si no existe.
async fn estado_obra(db: DbState, obra_id: i64) -> Result<EstadoObra, axum::response::Response> {
    let obra = spawn_blocking(move || {
        let conn = db.lock().unwrap();
        crate::backend::db::obtener_obra(&conn, obra_id)
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))
    .and_then(|r| r.map_err(|e| error_response(format!("DB error: {e}"))))?;
    obra.map(|o| o.estado)
        .ok_or_else(|| respuesta(404, "Obra no encontrada"))
}

/// Pasa la obra a `nuevo` solo si su estado actual cumple `permitido`.
/// Lee y escribe bajo el mismo lock, así nadie cambia el estado en medio.
/// 404 si la obra no existe; 409 con `motivo` si el estado no lo permite.
async fn transicion(
    db: DbState,
    obra_id: i64,
    permitido: fn(&EstadoObra) -> bool,
    nuevo: EstadoObra,
    motivo: &'static str,
) -> Result<(), axum::response::Response> {
    spawn_blocking(move || {
        let conn = db.lock().unwrap();
        let obra = crate::backend::db::obtener_obra(&conn, obra_id)
            .map_err(|e| error_response(format!("DB error: {e}")))?
            .ok_or_else(|| respuesta(404, "Obra no encontrada"))?;
        if !permitido(&obra.estado) {
            return Err(respuesta(409, format!("{motivo} (estado actual: {})", obra.estado)));
        }
        crate::backend::db::actualizar_estado_obra(&conn, obra_id, &nuevo)
            .map_err(|e| error_response(format!("DB error: {e}")))
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))?
}

/// Crea el router de Axum con todas las rutas
pub fn crear_router(db: DbState) -> Router {
    let state = AppState { db };

    Router::new()
        .route("/api/v1/obras", post(crear_obra).get(listar_obras))
        .route("/api/v1/obras/:id", get(obtener_obra).put(actualizar_obra).delete(eliminar_obra))
        .route("/api/v1/obras/:id/contenido", get(obtener_contenido).put(guardar_contenido))
        .route("/api/v1/obras/:id/entradas", post(crear_entrada).get(listar_entradas_handler))
        .route("/api/v1/obras/:id/entradas/:entrada_id", get(obtener_entrada_handler))
        .route("/api/v1/obras/:id/pdf", post(generar_pdf))
        .route("/api/v1/obras/:id/aprobar", post(aprobar_obra))
        .route("/api/v1/obras/:id/flipbook", post(generar_flipbook))
        .route("/api/v1/obras/:id/libro/:tipo", get(servir_libro))
        .with_state(state)
}

/// Inicia el servidor HTTP en el puerto dado
pub async fn iniciar_servidor(db: DbState, puerto: u16) -> Result<()> {
    let app = crear_router(db);
    let addr: SocketAddr = format!("127.0.0.1:{puerto}").parse()?;

    println!("Servidor iniciado en http://{addr}");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

/// POST /api/v1/obras — Crear una obra
async fn crear_obra(
    State(state): State<AppState>,
    Json(valor): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, axum::response::Response> {
    let payload = crate::modelo::Obra::desde_json(valor)
        .map_err(|e| respuesta(422, format!("Obra inválida: {e}")))?;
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
    let eliminada = spawn_blocking(move || {
        let conn = db.lock().unwrap();
        crate::backend::db::eliminar_obra(&conn, obra_id)
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))
    .and_then(|r| r.map_err(|e| error_response(format!("DB error: {e}"))))?;
    if eliminada { Ok(StatusCode::NO_CONTENT) } else { Err(respuesta(404, "Obra no encontrada")) }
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

/// POST /api/v1/obras/:id/pdf — Generar PDF
async fn generar_pdf(
    State(state): State<AppState>,
    Path(obra_id): Path<i64>,
    Json(payload): Json<GenerarLibroRequest>,
) -> Result<Json<GenerarLibroResponse>, axum::response::Response> {
    let db = state.db.clone();
    let incluir_indice = payload.incluir_indice; // None: el de la config de la obra
    let ppi = payload.ppi.unwrap_or(150);

    // Regenerar el PDF vuelve a pdf_generado (exige aprobar de nuevo); archivada no se toca.
    if estado_obra(db.clone(), obra_id).await? == EstadoObra::Archivado {
        return Err(respuesta(409, "La obra está archivada"));
    }

    let db_gen = db.clone();
    let resultado = spawn_blocking(move || {
        generar_libro_desde_bd(&db_gen, obra_id, incluir_indice, ppi, SALIDA)
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))
    .and_then(|r| r.map_err(|e| error_response(format!("Generación error: {e}"))))?;

    // Si la archivaron mientras se generaba, no se desarchiva.
    transicion(db, obra_id, |e| *e != EstadoObra::Archivado, EstadoObra::PdfGenerado,
        "La obra se archivó durante la generación").await?;
    Ok(Json(resultado))
}

/// POST /api/v1/obras/:id/aprobar — Aprobar PDF
async fn aprobar_obra(
    State(state): State<AppState>,
    Path(obra_id): Path<i64>,
) -> Result<Json<serde_json::Value>, axum::response::Response> {
    let db = state.db.clone();
    transicion(db, obra_id, |e| *e == EstadoObra::PdfGenerado, EstadoObra::Aprobado,
        "Solo se aprueba una obra con el PDF generado").await?;

    Ok(Json(serde_json::json!({ "estado": "aprobado" })))
}

/// POST /api/v1/obras/:id/flipbook — Generar flip-book (solo si aprobado)
async fn generar_flipbook(
    State(state): State<AppState>,
    Path(obra_id): Path<i64>,
) -> Result<Json<GenerarLibroResponse>, axum::response::Response> {
    let db = state.db.clone();

    let estado = estado_obra(db.clone(), obra_id).await?;
    if estado != EstadoObra::Aprobado {
        return Err(respuesta(409, format!(
            "Primero se debe aprobar el PDF (estado actual: {estado})"
        )));
    }

    let db_gen = db.clone();
    let resultado = spawn_blocking(move || {
        generar_flipbook_desde_pdf(&db_gen, obra_id)
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))
    .and_then(|r| r.map_err(|e| error_response(format!("Generación error: {e}"))))?;

    // Si regeneraron el PDF mientras tanto, la aprobación ya no vale.
    transicion(db, obra_id, |e| *e == EstadoObra::Aprobado, EstadoObra::FlipbookCreado,
        "La obra dejó de estar aprobada durante la generación").await?;
    Ok(Json(resultado))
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
    async fn transicion_no_desarchiva_una_obra() {
        let (state, id) = estado_con_obra();
        actualizar_estado_obra(&state.db.lock().unwrap(), id, &EstadoObra::Archivado).unwrap();
        let r = transicion(state.db.clone(), id, |e| *e != EstadoObra::Archivado,
            EstadoObra::PdfGenerado, "x").await.unwrap_err();
        assert_eq!(r.status(), 409);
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
