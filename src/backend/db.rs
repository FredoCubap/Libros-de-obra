use crate::modelo::EntradaBitacora;
use anyhow::{Context, Result};
use rusqlite::{Connection, params, OptionalExtension};
use std::path::Path;
use std::sync::{Arc, Mutex};
use chrono::Utc;

/// Estado compartido de la base de datos.
pub type DbState = Arc<Mutex<Connection>>;

/// Abre (o crea) la base de datos SQLite y crea las tablas necesarias.
pub fn init_db<P: AsRef<Path>>(ruta_db: P) -> Result<DbState> {
    let conn = Connection::open(&ruta_db)
        .with_context(|| format!("No se pudo abrir la base de datos {:?}", ruta_db.as_ref()))?;

    // Crear tabla de entradas de bitácora
    conn.execute(
        "CREATE TABLE IF NOT EXISTS entradas (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            fecha TEXT NOT NULL,
            clima TEXT NOT NULL,
            personal_en_obra INTEGER NOT NULL,
            trabajos_realizados TEXT NOT NULL,
            materiales TEXT NOT NULL DEFAULT '[]',
            incidencias TEXT NOT NULL DEFAULT '',
            observaciones TEXT NOT NULL DEFAULT '',
            fotos TEXT NOT NULL DEFAULT '[]',
            firmado_por TEXT,
            hash TEXT,
            creado_en TEXT NOT NULL
        )",
        [],
    )?;

    // Crear tabla de libros generados
    conn.execute(
        "CREATE TABLE IF NOT EXISTS libros_generados (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            token TEXT NOT NULL UNIQUE,
            ruta_pdf TEXT NOT NULL,
            ruta_html TEXT NOT NULL,
            creado_en TEXT NOT NULL
        )",
        [],
    )?;

    Ok(Arc::new(Mutex::new(conn)))
}

/// Inserta una entrada de bitácora y devuelve su ID asignado.
pub fn insertar_entrada(conn: &Connection, entrada: &EntradaBitacora) -> Result<i64> {
    let materiales = serde_json::to_string(&entrada.materiales)?;
    let fotos = serde_json::to_string(&entrada.fotos)?;
    let ahora = Utc::now().to_rfc3339();

    conn.execute(
        "INSERT INTO entradas (fecha, clima, personal_en_obra, trabajos_realizados, materiales, incidencias, observaciones, fotos, firmado_por, hash, creado_en)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            entrada.fecha,
            entrada.clima,
            entrada.personal_en_obra,
            entrada.trabajos_realizados,
            materiales,
            entrada.incidencias,
            entrada.observaciones,
            fotos,
            entrada.firmado_por,
            entrada.hash,
            ahora,
        ],
    )?;

    let id = conn.last_insert_rowid();
    Ok(id)
}

/// Devuelve todas las entradas ordenadas por id descendente.
pub fn listar_entradas(conn: &Connection) -> Result<Vec<EntradaBitacora>> {
    let mut stmt = conn.prepare(
        "SELECT id, fecha, clima, personal_en_obra, trabajos_realizados, materiales, incidencias, observaciones, fotos, firmado_por, hash
         FROM entradas ORDER BY id DESC"
    )?;

    let entradas = stmt.query_map([], |row| {
        Ok(EntradaBitacora {
            fecha: row.get(1)?,
            clima: row.get(2)?,
            personal_en_obra: row.get(3)?,
            trabajos_realizados: row.get(4)?,
            materiales: serde_json::from_str(&row.get::<_, String>(5)?).unwrap_or_default(),
            incidencias: row.get(6)?,
            observaciones: row.get(7)?,
            fotos: serde_json::from_str(&row.get::<_, String>(8)?).unwrap_or_default(),
            firmado_por: row.get(9)?,
            hash: row.get(10)?,
        })
    })?.collect::<Result<Vec<_>, _>>()?;

    Ok(entradas)
}

/// Devuelve una entrada por su ID, o None si no existe.
pub fn obtener_entrada(conn: &Connection, id: i64) -> Result<Option<EntradaBitacora>> {
    let mut stmt = conn.prepare(
        "SELECT id, fecha, clima, personal_en_obra, trabajos_realizados, materiales, incidencias, observaciones, fotos, firmado_por, hash
         FROM entradas WHERE id = ?1"
    )?;

    let entrada = stmt.query_row([id], |row| {
        Ok(EntradaBitacora {
            fecha: row.get(1)?,
            clima: row.get(2)?,
            personal_en_obra: row.get(3)?,
            trabajos_realizados: row.get(4)?,
            materiales: serde_json::from_str(&row.get::<_, String>(5)?).unwrap_or_default(),
            incidencias: row.get(6)?,
            observaciones: row.get(7)?,
            fotos: serde_json::from_str(&row.get::<_, String>(8)?).unwrap_or_default(),
            firmado_por: row.get(9)?,
            hash: row.get(10)?,
        })
    }).optional()?;

    Ok(entrada)
}

/// Registra un libro generado con su token y rutas de archivo.
pub fn insertar_libro_generado(
    conn: &Connection,
    token: &str,
    ruta_pdf: &str,
    ruta_html: &str,
) -> Result<()> {
    let ahora = Utc::now().to_rfc3339();

    conn.execute(
        "INSERT INTO libros_generados (token, ruta_pdf, ruta_html, creado_en)
         VALUES (?1, ?2, ?3, ?4)",
        params![token, ruta_pdf, ruta_html, ahora],
    )?;

    Ok(())
}

/// Busca un libro generado por su token.
pub fn obtener_libro_por_token(
    conn: &Connection,
    token: &str,
) -> Result<Option<(String, String)>> {
    let mut stmt = conn.prepare(
        "SELECT ruta_pdf, ruta_html FROM libros_generados WHERE token = ?1"
    )?;

    let resultado = stmt.query_row([token], |row| {
        Ok((row.get(0)?, row.get(1)?))
    }).optional()?;

    Ok(resultado)
}