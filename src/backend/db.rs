use crate::modelo::{ConfigObra, Contenido, EntradaBitacora, EstadoObra, Obra, TipoArchivo};
use anyhow::Result;
use rusqlite::{Connection, params, OptionalExtension};
use std::path::Path;
use std::sync::{Arc, Mutex};
use chrono::Utc;

pub type DbState = Arc<Mutex<Connection>>;

pub fn init_db<P: AsRef<Path>>(ruta_db: P) -> Result<DbState> {
    let conn = Connection::open(&ruta_db)
        .map_err(|e| anyhow::Error::msg(e.to_string()))?;
    // SQLite no aplica las FOREIGN KEY si no se activan en cada conexión.
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    conn.execute(
        "CREATE TABLE IF NOT EXISTS obras (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            nombre TEXT NOT NULL,
            ubicacion TEXT NOT NULL,
            propietario TEXT NOT NULL,
            contratista TEXT NOT NULL,
            director_obra TEXT NOT NULL,
            estado TEXT NOT NULL DEFAULT 'borrador',
            fecha_creacion TEXT NOT NULL
        )",
        [],
    )?;
    conn.execute(
        "CREATE TABLE IF NOT EXISTS config_obra (
            obra_id INTEGER PRIMARY KEY,
            titulo_portada TEXT NOT NULL,
            subtitulo_portada TEXT NOT NULL,
            imagen_portada TEXT,
            incluir_indice INTEGER NOT NULL DEFAULT 1,
            incluir_flipbook INTEGER NOT NULL DEFAULT 1,
            autor TEXT,
            fecha_emision TEXT,
            FOREIGN KEY (obra_id) REFERENCES obras(id) ON DELETE CASCADE
        )",
        [],
    )?;
    conn.execute(
        "CREATE TABLE IF NOT EXISTS entradas_bitacora (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            obra_id INTEGER NOT NULL,
            orden INTEGER,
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
            creado_en TEXT NOT NULL,
            FOREIGN KEY (obra_id) REFERENCES obras(id) ON DELETE CASCADE
        )",
        [],
    )?;
    conn.execute(
        "CREATE TABLE IF NOT EXISTS archivos_generados (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            obra_id INTEGER NOT NULL,
            tipo TEXT NOT NULL,
            ruta_archivo TEXT NOT NULL,
            token_acceso TEXT NOT NULL UNIQUE,
            generado_en TEXT NOT NULL,
            FOREIGN KEY (obra_id) REFERENCES obras(id) ON DELETE CASCADE
        )",
        [],
    )?;
    // Orden de páginas definido en el editor: el contenido[] de la obra en JSON.
    // En los bloques entrada_bitacora, `ref` es el id de la entrada en la BD.
    conn.execute(
        "CREATE TABLE IF NOT EXISTS paginas_obra (
            obra_id INTEGER PRIMARY KEY,
            contenido TEXT NOT NULL,
            FOREIGN KEY (obra_id) REFERENCES obras(id) ON DELETE CASCADE
        )",
        [],
    )?;
    // Fotos subidas a cada obra; el archivo está en dir_fotos()/<archivo>.
    conn.execute(
        "CREATE TABLE IF NOT EXISTS fotos_obra (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            obra_id INTEGER NOT NULL,
            archivo TEXT NOT NULL UNIQUE,
            bytes INTEGER NOT NULL,
            subida_en TEXT NOT NULL,
            FOREIGN KEY (obra_id) REFERENCES obras(id) ON DELETE CASCADE
        )",
        [],
    )?;
    Ok(Arc::new(Mutex::new(conn)))
}

/// Carpeta de las fotos subidas, junto a la base. Los nombres (`<uuid>.<ext>`)
/// son únicos, así que no hace falta una subcarpeta por obra. Los tests usan una
/// carpeta temporal: nunca tocan las fotos reales.
///
/// En producción respeta la variable de entorno `LIBRO_OBRA_FOTOS_DIR` para no
/// depender del working directory del proceso. Si no está definida, se usa
/// `fotos/` relativo al CWD (comportamiento histórico).
pub fn dir_fotos() -> std::path::PathBuf {
    if cfg!(test) {
        std::env::temp_dir().join("libro-obra-tests-fotos")
    } else if let Ok(dir) = std::env::var("LIBRO_OBRA_FOTOS_DIR") {
        std::path::PathBuf::from(dir)
    } else {
        std::path::PathBuf::from("fotos")
    }
}
/// Tamaño máximo de una foto (10 MB).
pub const MAX_BYTES_FOTO: usize = 10 * 1024 * 1024;
/// Límite interno de la versión gratuita 1.0.0: fotos por obra, contando la
/// portada. Se quita al salir de la 1.0.0.
pub const MAX_FOTOS_POR_OBRA: usize = 6;

/// Una foto subida a una obra. `archivo` es el nombre en disco (`<uuid>.<ext>`);
/// en el libro se nombra `fotos/<archivo>`.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Foto {
    pub id: i64,
    pub archivo: String,
    pub bytes: i64,
}

pub fn insertar_foto(conn: &Connection, obra_id: i64, archivo: &str, bytes: usize) -> Result<i64> {
    if obtener_obra(conn, obra_id)?.is_none() {
        return Err(anyhow::anyhow!("La obra {obra_id} no existe"));
    }
    conn.execute(
        "INSERT INTO fotos_obra (obra_id, archivo, bytes, subida_en) VALUES (?1, ?2, ?3, ?4)",
        params![obra_id, archivo, bytes as i64, Utc::now().to_rfc3339()],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Fotos de la obra, de la más vieja a la más nueva.
pub fn listar_fotos(conn: &Connection, obra_id: i64) -> Result<Vec<Foto>> {
    let mut stmt = conn.prepare("SELECT id, archivo, bytes FROM fotos_obra WHERE obra_id = ?1 ORDER BY id")?;
    let fotos = stmt.query_map([obra_id], |r| Ok(Foto { id: r.get(0)?, archivo: r.get(1)?, bytes: r.get(2)? }))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(fotos)
}

/// Foto por id, solo si es de la obra indicada.
pub fn obtener_foto(conn: &Connection, obra_id: i64, foto_id: i64) -> Result<Option<Foto>> {
    Ok(conn.query_row(
        "SELECT id, archivo, bytes FROM fotos_obra WHERE id = ?1 AND obra_id = ?2",
        [foto_id, obra_id],
        |r| Ok(Foto { id: r.get(0)?, archivo: r.get(1)?, bytes: r.get(2)? }),
    ).optional()?)
}

pub fn eliminar_foto(conn: &Connection, foto_id: i64) -> Result<()> {
    conn.execute("DELETE FROM fotos_obra WHERE id = ?1", [foto_id])?;
    Ok(())
}

/// Guarda (o reemplaza) el orden de páginas de la obra.
pub fn guardar_contenido(conn: &Connection, obra_id: i64, contenido: &[Contenido]) -> Result<()> {
    conn.execute(
        "INSERT INTO paginas_obra (obra_id, contenido) VALUES (?1, ?2)
         ON CONFLICT(obra_id) DO UPDATE SET contenido = excluded.contenido",
        params![obra_id, serde_json::to_string(contenido)?],
    )?;
    Ok(())
}

/// Orden de páginas guardado de la obra, o None si nunca se guardó.
pub fn obtener_contenido(conn: &Connection, obra_id: i64) -> Result<Option<Vec<Contenido>>> {
    let json: Option<String> = conn.query_row(
        "SELECT contenido FROM paginas_obra WHERE obra_id = ?1", [obra_id], |r| r.get(0),
    ).optional()?;
    Ok(json.map(|j| serde_json::from_str(&j)).transpose()?)
}

pub fn crear_obra(conn: &Connection, obra: &Obra) -> Result<i64> {
    let ahora = Utc::now().to_rfc3339();
    // Obra y config van juntas: si falla una, no queda ninguna.
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO obras (nombre, ubicacion, propietario, contratista, director_obra, estado, fecha_creacion)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            obra.nombre,
            obra.ubicacion,
            obra.propietario,
            obra.contratista,
            obra.director_obra,
            // Toda obra nueva nace en borrador, diga lo que diga el payload.
            EstadoObra::Borrador.to_string(),
            ahora,
        ],
    )?;
    let id = tx.last_insert_rowid();
    tx.execute(
        "INSERT INTO config_obra (obra_id, titulo_portada, subtitulo_portada, imagen_portada, incluir_indice, incluir_flipbook, autor, fecha_emision)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            id,
            obra.config.titulo_portada,
            obra.config.subtitulo_portada,
            obra.config.imagen_portada,
            obra.config.incluir_indice as i32,
            obra.config.incluir_flipbook as i32,
            obra.config.autor,
            obra.config.fecha_emision,
        ],
    )?;
    tx.commit()?;
    Ok(id)
}

/// Actualiza los datos y la config de la obra (no el estado ni la fecha de creación).
/// Devuelve false si la obra no existe.
pub fn actualizar_obra(conn: &Connection, obra_id: i64, obra: &Obra) -> Result<bool> {
    let tx = conn.unchecked_transaction()?;
    let filas = tx.execute(
        "UPDATE obras SET nombre = ?1, ubicacion = ?2, propietario = ?3, contratista = ?4, director_obra = ?5
         WHERE id = ?6",
        params![obra.nombre, obra.ubicacion, obra.propietario, obra.contratista, obra.director_obra, obra_id],
    )?;
    if filas == 0 {
        return Ok(false);
    }
    tx.execute(
        "UPDATE config_obra SET titulo_portada = ?1, subtitulo_portada = ?2, imagen_portada = ?3,
         incluir_indice = ?4, incluir_flipbook = ?5, autor = ?6, fecha_emision = ?7
         WHERE obra_id = ?8",
        params![
            obra.config.titulo_portada,
            obra.config.subtitulo_portada,
            obra.config.imagen_portada,
            obra.config.incluir_indice as i32,
            obra.config.incluir_flipbook as i32,
            obra.config.autor,
            obra.config.fecha_emision,
            obra_id,
        ],
    )?;
    tx.commit()?;
    Ok(true)
}

/// Elimina la obra; por ON DELETE CASCADE caen su config, entradas y registros de
/// archivos generados. Los archivos en disco (dist/<token>/) no se borran.
/// Devuelve false si la obra no existe.
pub fn eliminar_obra(conn: &Connection, obra_id: i64) -> Result<bool> {
    Ok(conn.execute("DELETE FROM obras WHERE id = ?1", [obra_id])? > 0)
}

pub fn listar_obras(conn: &Connection) -> Result<Vec<Obra>> {
    let mut stmt = conn.prepare(
        "SELECT id, nombre, ubicacion, propietario, contratista, director_obra, estado, fecha_creacion
         FROM obras ORDER BY id DESC"
    )?;
    let obras = stmt.query_map([], |row| {
        Ok(Obra {
            id: Some(row.get(0)?),
            nombre: row.get(1)?,
            ubicacion: row.get(2)?,
            propietario: row.get(3)?,
            contratista: row.get(4)?,
            director_obra: row.get(5)?,
            estado: match row.get::<_, String>(6)?.as_str() {
                "borrador" => EstadoObra::Borrador,
                "pdf_generado" => EstadoObra::PdfGenerado,
                "aprobado" => EstadoObra::Aprobado,
                "flipbook_creado" => EstadoObra::FlipbookCreado,
                "archivado" => EstadoObra::Archivado,
                _ => EstadoObra::Borrador,
            },
            fecha_creacion: row.get(7)?,
            config: ConfigObra {
                titulo_portada: String::new(),
                subtitulo_portada: String::new(),
                imagen_portada: None,
                incluir_indice: true,
                incluir_flipbook: true,
                autor: None,
                fecha_emision: None,
            },
            entradas_bitacora: Vec::new(),
            contenido: Vec::new(),
        })
    })?.collect::<Result<Vec<_>, _>>()?;
    let mut obras = obras;
    for obra in obras.iter_mut() {
        obra.config = obtener_config_obra(conn, obra.id.unwrap_or_default())?;
    }
    Ok(obras)
}

pub fn obtener_obra(conn: &Connection, obra_id: i64) -> Result<Option<Obra>> {
    let mut stmt = conn.prepare(
        "SELECT id, nombre, ubicacion, propietario, contratista, director_obra, estado, fecha_creacion
         FROM obras WHERE id = ?1"
    )?;
    let obra = stmt.query_row([obra_id], |row| {
        let id: i64 = row.get(0)?;
        let nombre: String = row.get(1)?;
        let ubicacion: String = row.get(2)?;
        let propietario: String = row.get(3)?;
        let contratista: String = row.get(4)?;
        let director_obra: String = row.get(5)?;
        let estado_str: String = row.get(6)?;
        let fecha_creacion: String = row.get(7)?;
        let estado = match estado_str.as_str() {
            "borrador" => EstadoObra::Borrador,
            "pdf_generado" => EstadoObra::PdfGenerado,
            "aprobado" => EstadoObra::Aprobado,
            "flipbook_creado" => EstadoObra::FlipbookCreado,
            "archivado" => EstadoObra::Archivado,
            _ => EstadoObra::Borrador,
        };
        let config = ConfigObra {
            titulo_portada: String::new(),
            subtitulo_portada: String::new(),
            imagen_portada: None,
            incluir_indice: true,
            incluir_flipbook: true,
            autor: None,
            fecha_emision: None,
        };
        let entradas_bitacora: Vec<EntradaBitacora> = Vec::new();
        let contenido: Vec<Contenido> = Vec::new();
        Ok(Obra {
            id: Some(id),
            nombre,
            ubicacion,
            propietario,
            contratista,
            director_obra,
            estado,
            fecha_creacion,
            config,
            entradas_bitacora,
            contenido,
        })
    }).optional()?;
    let mut obra = obra;
    if let Some(o) = obra.as_mut() {
        o.config = obtener_config_obra(conn, obra_id)?;
    }
    Ok(obra)
}

pub fn actualizar_estado_obra(conn: &Connection, obra_id: i64, estado: &EstadoObra) -> Result<()> {
    conn.execute(
        "UPDATE obras SET estado = ?1 WHERE id = ?2",
        params![estado.to_string(), obra_id],
    )?;
    Ok(())
}

pub fn obtener_config_obra(conn: &Connection, obra_id: i64) -> Result<ConfigObra> {
    let mut stmt = conn.prepare(
        "SELECT titulo_portada, subtitulo_portada, imagen_portada, incluir_indice, incluir_flipbook, autor, fecha_emision
         FROM config_obra WHERE obra_id = ?1"
    )?;
    let row = stmt.query_row([obra_id], |row| {
        Ok(ConfigObra {
            titulo_portada: row.get(0)?,
            subtitulo_portada: row.get(1)?,
            imagen_portada: row.get(2)?,
            incluir_indice: row.get(3)?,
            incluir_flipbook: row.get(4)?,
            autor: row.get(5)?,
            fecha_emision: row.get(6)?,
        })
    })?;
    Ok(row)
}

pub fn insertar_entrada(conn: &Connection, obra_id: i64, entrada: &EntradaBitacora) -> Result<i64> {
    let materiales = serde_json::to_string(&entrada.materiales)?;
    let fotos = serde_json::to_string(&entrada.fotos)?;
    let ahora = Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO entradas_bitacora (obra_id, orden, fecha, clima, personal_en_obra, trabajos_realizados, materiales, incidencias, observaciones, fotos, firmado_por, hash, creado_en)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            obra_id,
            entrada.orden,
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
    Ok(conn.last_insert_rowid())
}

pub fn listar_entradas_obra(conn: &Connection, obra_id: i64) -> Result<Vec<EntradaBitacora>> {
    let mut stmt = conn.prepare(
        "SELECT id, obra_id, orden, fecha, clima, personal_en_obra, trabajos_realizados, materiales, incidencias, observaciones, fotos, firmado_por, hash
         FROM entradas_bitacora WHERE obra_id = ?1 ORDER BY orden, id"
    )?;
    let entradas = stmt.query_map([obra_id], |row| {
        Ok(EntradaBitacora {
            id: row.get(0)?,
            obra_id: row.get(1)?,
            orden: row.get(2)?,
            fecha: row.get(3)?,
            clima: row.get(4)?,
            personal_en_obra: row.get(5)?,
            trabajos_realizados: row.get(6)?,
            materiales: serde_json::from_str(&row.get::<_, String>(7)?).unwrap_or_default(),
            incidencias: row.get(8)?,
            observaciones: row.get(9)?,
            fotos: serde_json::from_str(&row.get::<_, String>(10)?).unwrap_or_default(),
            firmado_por: row.get(11)?,
            hash: row.get(12)?,
        })
    })?.collect::<Result<Vec<_>, _>>()?;
    Ok(entradas)
}

pub fn obtener_entrada(conn: &Connection, obra_id: i64, id: i64) -> Result<Option<EntradaBitacora>> {
    let mut stmt = conn.prepare(
        "SELECT id, obra_id, orden, fecha, clima, personal_en_obra, trabajos_realizados, materiales, incidencias, observaciones, fotos, firmado_por, hash
         FROM entradas_bitacora WHERE id = ?1 AND obra_id = ?2"
    )?;
    let entrada = stmt.query_row([id, obra_id], |row| {
        Ok(EntradaBitacora {
            id: row.get(0)?,
            obra_id: row.get(1)?,
            orden: row.get(2)?,
            fecha: row.get(3)?,
            clima: row.get(4)?,
            personal_en_obra: row.get(5)?,
            trabajos_realizados: row.get(6)?,
            materiales: serde_json::from_str(&row.get::<_, String>(7)?).unwrap_or_default(),
            incidencias: row.get(8)?,
            observaciones: row.get(9)?,
            fotos: serde_json::from_str(&row.get::<_, String>(10)?).unwrap_or_default(),
            firmado_por: row.get(11)?,
            hash: row.get(12)?,
        })
    }).optional()?;
    Ok(entrada)
}

pub fn insertar_archivo_generado(conn: &Connection, obra_id: i64, tipo: &TipoArchivo, ruta_archivo: &str, token_acceso: &str) -> Result<()> {
    let ahora = Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO archivos_generados (obra_id, tipo, ruta_archivo, token_acceso, generado_en)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            obra_id,
            tipo.to_string(),
            ruta_archivo,
            token_acceso,
            ahora,
        ],
    )?;
    Ok(())
}

/// Archivo generado por su token, solo si es de la obra indicada: (ruta, tipo).
pub fn obtener_archivo_por_token(conn: &Connection, obra_id: i64, token_acceso: &str) -> Result<Option<(String, String)>> {
    Ok(conn.query_row(
        "SELECT ruta_archivo, tipo FROM archivos_generados WHERE token_acceso = ?1 AND obra_id = ?2",
        params![token_acceso, obra_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    ).optional()?)
}

/// Archivos generados de la obra, del más reciente al más viejo: (ruta, tipo, token).
pub fn listar_archivos_generados(conn: &Connection, obra_id: i64) -> Result<Vec<(String, String, String)>> {
    let mut stmt = conn.prepare(
        "SELECT ruta_archivo, tipo, token_acceso FROM archivos_generados WHERE obra_id = ?1 ORDER BY id DESC"
    )?;
    let archivos = stmt.query_map([obra_id], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })?.collect::<Result<Vec<_>, _>>()?;
    Ok(archivos)
}