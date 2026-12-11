use crate::backend::db::DbState;
use crate::backend::generador::generar_libro_desde_bd;
use crate::modelo::EntradaBitacora;
use anyhow::Result;
use axum::{
    routing::{get, post},
    extract::{State, Path},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use tokio::task::spawn_blocking;

/// Estado compartido de la aplicación.
#[derive(Clone)]
pub struct AppState {
    pub db: DbState,
}

/// Cuerpo de solicitud para crear una entrada.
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

/// Cuerpo de solicitud para generar un libro.
#[derive(Deserialize)]
pub struct GenerarLibroRequest {
    pub incluir_indice: Option<bool>,
    pub incluir_flipbook: Option<bool>,
    pub ppi: Option<u32>,
    pub salida: Option<String>,
}

/// Respuesta de generación de libro.
#[derive(Serialize)]
pub struct GenerarLibroResponse {
    pub token: String,
    pub ruta_pdf: String,
    pub ruta_html: String,
    pub url_pdf: String,
    pub url_html: String,
}

/// Crea una respuesta de error 500 a partir de cualquier tipo que implemente ToString.
fn error_response(e: impl std::string::ToString) -> axum::response::Response {
    axum::response::Response::builder()
        .status(500)
        .body(e.to_string().into())
        .unwrap()
}

/// Crea el router de Axum con todas las rutas.
pub fn crear_router(db: DbState) -> Router {
    let state = AppState { db };

    Router::new()
        .route("/api/v1/entradas", post(crear_entrada).get(listar_entradas_handler))
        .route("/api/v1/entradas/:id", get(obtener_entrada_handler))
        .route("/api/v1/libro", post(generar_libro))
        .route("/api/v1/libro/:token", get(servir_libro))
        .with_state(state)
}

/// Inicia el servidor HTTP en el puerto dado.
pub async fn iniciar_servidor(db: DbState, puerto: u16) -> Result<()> {
    let app = crear_router(db);
    let addr: SocketAddr = format!("127.0.0.1:{puerto}").parse()?;

    println!("Servidor iniciado en http://{addr}");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

/// POST /api/v1/entradas — Crear una entrada de bitácora.
async fn crear_entrada(
    State(state): State<AppState>,
    Json(payload): Json<CrearEntradaRequest>,
) -> Result<Json<serde_json::Value>, axum::response::Response> {
    let db = state.db.clone();
    let entrada = EntradaBitacora {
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

    let id = spawn_blocking(move || {
        let conn = db.lock().unwrap();
        crate::backend::db::insertar_entrada(&conn, &entrada)
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))
    .and_then(|r| r.map_err(|e| error_response(format!("DB error: {e}"))))?;

    Ok(Json(serde_json::json!({ "id": id })))
}

/// GET /api/v1/entradas — Listar todas las entradas.
async fn listar_entradas_handler(
    State(state): State<AppState>,
) -> Result<Json<Vec<EntradaBitacora>>, axum::response::Response> {
    let db = state.db.clone();
    let entradas = spawn_blocking(move || {
        let conn = db.lock().unwrap();
        crate::backend::db::listar_entradas(&conn)
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))
    .and_then(|r| r.map_err(|e| error_response(format!("DB error: {e}"))))?;

    Ok(Json(entradas))
}

/// GET /api/v1/entradas/{id} — Obtener una entrada por ID.
async fn obtener_entrada_handler(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<EntradaBitacora>, axum::response::Response> {
    let db = state.db.clone();
    let entrada = spawn_blocking(move || {
        let conn = db.lock().unwrap();
        crate::backend::db::obtener_entrada(&conn, id)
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

/// POST /api/v1/libro — Generar libro bajo demanda y devolver token.
async fn generar_libro(
    State(state): State<AppState>,
    Json(payload): Json<GenerarLibroRequest>,
) -> Result<Json<GenerarLibroResponse>, axum::response::Response> {
    let db = state.db.clone();
    let incluir_indice = payload.incluir_indice.unwrap_or(true);
    let incluir_flipbook = payload.incluir_flipbook.unwrap_or(true);
    let ppi = payload.ppi.unwrap_or(150);
    let salida = payload.salida.unwrap_or_else(|| "./dist".to_string());

    let resultado = spawn_blocking(move || {
        generar_libro_desde_bd(&db, incluir_indice, incluir_flipbook, ppi, &salida)
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))
    .and_then(|r| r.map_err(|e| error_response(format!("DB error: {e}"))))?;

    Ok(Json(resultado))
}

/// GET /api/v1/libro/{token} — Servir archivo (PDF o HTML) por token.
async fn servir_libro(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<axum::response::Response, axum::response::Response> {
    let db = state.db.clone();
    let resultado = spawn_blocking(move || {
        let conn = db.lock().unwrap();
        crate::backend::db::obtener_libro_por_token(&conn, &token)
    }).await
    .map_err(|e| error_response(format!("Join error: {e}")))
    .and_then(|r| r.map_err(|e| error_response(format!("DB error: {e}"))))?;

    let Some((ruta_pdf, _ruta_html)) = resultado else {
        return Err(axum::response::Response::builder()
            .status(404)
            .body("Libro no encontrado".into())
            .unwrap());
    };

    let ruta = std::path::Path::new(&ruta_pdf);
    if !ruta.exists() {
        return Err(axum::response::Response::builder()
            .status(404)
            .body("Archivo PDF no encontrado en disco".into())
            .unwrap());
    }

    let contenido = std::fs::read(ruta)
        .map_err(|e| error_response(format!("Error leyendo archivo: {e}")))?;

    Ok(axum::response::Response::builder()
        .status(200)
        .header("content-type", "application/pdf")
        .header("content-disposition", format!("attachment; filename=\"libro-obra.pdf\""))
        .body(contenido.into())
        .unwrap())
}