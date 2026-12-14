use crate::backend::db::{
    DbState, obtener_obra, obtener_contenido, listar_entradas_obra, listar_archivos_generados,
    insertar_archivo_generado,
};
use crate::backend::server::GenerarLibroResponse;
use crate::modelo::{Contenido, EntradaBitacora, EstadoObra, Obra, TipoArchivo};
use anyhow::Result;
use std::path::Path;
use uuid::Uuid;

/// Carpeta donde se generan los libros (servidor y CLI `obra`).
pub const SALIDA: &str = "./dist";

/// Fotos que usa el libro de la obra: la de portada, las de las páginas de foto
/// y las referenciadas en las entradas de bitácora (`entrada.fotos`),
/// tal como las nombra el libro (`fotos/<archivo>`).
pub fn referencias_a_fotos(obra: &Obra) -> Vec<&str> {
    let paginas = obra.contenido.iter().filter_map(|b| match b {
        Contenido::Foto { archivo, .. } => Some(archivo.as_str()),
        _ => None,
    });
    let entradas = obra.entradas_bitacora.iter()
        .flat_map(|e| e.fotos.iter().map(|s| s.as_str()));
    obra.config.imagen_portada.as_deref().into_iter()
        .chain(paginas)
        .chain(entradas)
        .collect()
}

/// Nombre en disco de una referencia `fotos/<archivo>`. None si no tiene esa forma
/// o si el nombre podría salir de la carpeta (separadores, "..").
pub fn nombre_de_foto(referencia: &str) -> Option<&str> {
    let nombre = referencia.strip_prefix("fotos/")?;
    let valido = !nombre.is_empty() && !nombre.contains(['/', '\\']) && !nombre.contains("..");
    valido.then_some(nombre)
}

/// Error de una operación del flujo de una obra. El servidor lo traduce a
/// 404 / 409 / 500; el CLI lo muestra tal cual.
#[derive(Debug, thiserror::Error)]
pub enum ErrorFlujo {
    #[error("Obra no encontrada")]
    NoEncontrada,
    #[error("{0}")]
    Conflicto(String),
    #[error(transparent)]
    Otro(#[from] anyhow::Error),
}

fn estado(db: &DbState, obra_id: i64) -> Result<EstadoObra, ErrorFlujo> {
    let conn = db.lock().unwrap();
    Ok(obtener_obra(&conn, obra_id)?.ok_or(ErrorFlujo::NoEncontrada)?.estado)
}

/// Pasa la obra a `nuevo` solo si su estado actual cumple `permitido`.
/// Lee y escribe bajo el mismo lock, así nadie cambia el estado en medio.
pub fn transicion(
    db: &DbState,
    obra_id: i64,
    permitido: fn(&EstadoObra) -> bool,
    nuevo: EstadoObra,
    motivo: &str,
) -> Result<(), ErrorFlujo> {
    let conn = db.lock().unwrap();
    let obra = obtener_obra(&conn, obra_id)?.ok_or(ErrorFlujo::NoEncontrada)?;
    if !permitido(&obra.estado) {
        return Err(ErrorFlujo::Conflicto(format!("{motivo} (estado actual: {})", obra.estado)));
    }
    crate::backend::db::actualizar_estado_obra(&conn, obra_id, &nuevo)?;
    Ok(())
}

/// Genera el PDF y deja la obra en pdf_generado (exige aprobar de nuevo).
/// Una obra archivada no se toca, tampoco si la archivan mientras se genera.
pub fn generar_pdf(
    db: &DbState,
    obra_id: i64,
    incluir_indice: Option<bool>,
    ppi: u32,
) -> Result<GenerarLibroResponse, ErrorFlujo> {
    if estado(db, obra_id)? == EstadoObra::Archivado {
        return Err(ErrorFlujo::Conflicto("La obra está archivada".into()));
    }
    let resultado = generar_libro_desde_bd(db, obra_id, incluir_indice, ppi, SALIDA)?;
    transicion(db, obra_id, |e| *e != EstadoObra::Archivado, EstadoObra::PdfGenerado,
        "La obra se archivó durante la generación")?;
    Ok(resultado)
}

/// Aprueba el PDF: solo desde pdf_generado.
pub fn aprobar(db: &DbState, obra_id: i64) -> Result<(), ErrorFlujo> {
    transicion(db, obra_id, |e| *e == EstadoObra::PdfGenerado, EstadoObra::Aprobado,
        "Solo se aprueba una obra con el PDF generado")
}

/// Crea el flip-book del PDF aprobado: solo desde aprobado.
pub fn crear_flipbook(db: &DbState, obra_id: i64) -> Result<GenerarLibroResponse, ErrorFlujo> {
    let actual = estado(db, obra_id)?;
    if actual != EstadoObra::Aprobado {
        return Err(ErrorFlujo::Conflicto(format!(
            "Primero se debe aprobar el PDF (estado actual: {actual})")));
    }
    let resultado = generar_flipbook_desde_pdf(db, obra_id)?;
    // Si regeneraron el PDF mientras tanto, la aprobación ya no vale.
    transicion(db, obra_id, |e| *e == EstadoObra::Aprobado, EstadoObra::FlipbookCreado,
        "La obra dejó de estar aprobada durante la generación")?;
    Ok(resultado)
}

/// Genera el PDF del Libro de obra a partir de las entradas guardadas en SQLite.
/// El flip-book no se genera aquí: sale de `generar_flipbook_desde_pdf`, tras aprobar.
/// Cada generación usa su propia carpeta `salida/<token>/`, para que dos obras
/// (o dos generaciones) no se pisen las páginas ni el PDF.
/// `incluir_indice: None` toma el valor guardado en la config de la obra.
/// Devuelve el token, rutas de archivo y URLs de descarga.
pub fn generar_libro_desde_bd(
    db: &DbState,
    obra_id: i64,
    incluir_indice: Option<bool>,
    ppi: u32,
    salida: &str,
) -> Result<GenerarLibroResponse> {
    // 1. Obtener obra y entradas de BD
    let conn = db.lock().unwrap();
    let obra = obtener_obra(&conn, obra_id)?
        .ok_or_else(|| anyhow::anyhow!("Obra {obra_id} no encontrada"))?;
    let entradas = listar_entradas_obra(&conn, obra_id)?;
    let guardado = obtener_contenido(&conn, obra_id)?;
    drop(conn);
    let incluir_indice = incluir_indice.unwrap_or(obra.config.incluir_indice);

    // 2. Orden de páginas: el guardado en el editor (o el de siempre), pasado de
    //    ids de entrada a posiciones. Sin índice, render.rs salta el bloque Indice.
    let contenido = a_posiciones(&contenido_por_ids(guardado, &entradas), &entradas);

    // 3. Construir Obra completa con entradas y contenido
    let mut obra_con_contenido = obra;
    obra_con_contenido.entradas_bitacora = entradas;
    obra_con_contenido.contenido = contenido;

    // 4. Calcular hashes SHA-256 encadenados
    obra_con_contenido.calcular_hashes_encadenados();

    // 5. Crear directorio de salida, único para esta generación
    // ponytail: las carpetas viejas se acumulan en ./dist; limpiar si el disco importa
    let token = Uuid::new_v4().to_string();
    let salida_dir = Path::new(salida).join(&token);
    let salida_path = salida_dir.as_path();
    std::fs::create_dir_all(salida_path)?;
    let paginas_dir = salida_path.join("paginas");
    std::fs::create_dir_all(&paginas_dir)?;

    // 5b. Fotos del libro (portada y páginas): se copian junto al .typ, donde
    //     typst las busca como fotos/<archivo>.
    for referencia in referencias_a_fotos(&obra_con_contenido) {
        let nombre = nombre_de_foto(referencia)
            .ok_or_else(|| anyhow::anyhow!("Referencia de foto inválida: {referencia}"))?;
        let origen = crate::backend::db::dir_fotos().join(nombre);
        std::fs::create_dir_all(salida_path.join("fotos"))?;
        std::fs::copy(&origen, salida_path.join("fotos").join(nombre))
            .map_err(|e| anyhow::anyhow!("No se encontró la foto {referencia} en el servidor: {e}"))?;
    }
    let fotos_copiadas = salida_path.join("fotos");

    // Pasos 6-8b: si fallan después de copiar las fotos, limpiamos la carpeta
    // de fotos para no dejar huérfanos en dist/.
    let ruta_pdf = (|| {
        // 6. Generar plantilla .typ
        let plantilla_typ = Path::new("plantillas/libro.typ");
        let salida_typ = salida_path.join("libro_generado.typ");
        crate::typst::renderizar_typst(&obra_con_contenido, plantilla_typ, &salida_typ, incluir_indice)?;

        // 7. Compilar con Typst (PDF + PNG por página)
        crate::typst::compilar_typst(&salida_typ, salida_path, ppi)?;

        // 8. Comprobar que se generaron las imágenes (el flip-book las usará después)
        if crate::empaquetar::listar_paginas(&paginas_dir)?.is_empty() {
            anyhow::bail!("No se generaron imágenes de página");
        }

        // 8b. Escribir PDF final
        let nombre_base = format!("libro-{token}");
        let ruta_pdf = salida_path.join(format!("{nombre_base}.pdf"));

        // Renombrar libro-obra.pdf -> libro-{token}.pdf
        let pdf_origen = salida_path.join("libro-obra.pdf");
        if pdf_origen.exists() {
            std::fs::rename(&pdf_origen, &ruta_pdf)?;
        } else {
            anyhow::bail!("No se generó el archivo libro-obra.pdf");
        }

        Ok(ruta_pdf)
    })().map_err(|e| {
        let _ = std::fs::remove_dir_all(&fotos_copiadas);
        e
    })?;

    // 10. Registrar archivos generados en BD
    let conn = db.lock().unwrap();
    insertar_archivo_generado(
        &conn,
        obra_id,
        &TipoArchivo::Pdf,
        ruta_pdf.to_str().unwrap(),
        &token,
    )?;
    drop(conn);

    Ok(GenerarLibroResponse {
        token: token.clone(),
        ruta_pdf: ruta_pdf.to_string_lossy().to_string(),
        url_pdf: format!("/api/v1/obras/{obra_id}/libro/pdf?token={token}"),
        ruta_html: None,
        url_html: None,
    })
}

/// Orden de páginas efectivo de una obra, con las entradas referidas por su id.
/// Sin orden guardado: portada, índice y las entradas (ya vienen por `orden`, id).
/// Con orden guardado: se quitan las entradas que ya no existen y se agregan al
/// final las que no figuran, para que ninguna quede fuera del libro.
pub fn contenido_por_ids(guardado: Option<Vec<Contenido>>, entradas: &[EntradaBitacora]) -> Vec<Contenido> {
    let mut contenido = guardado.unwrap_or_else(|| vec![Contenido::Portada, Contenido::Indice]);
    let existe = |id: usize| entradas.iter().any(|e| e.id == Some(id as i64));
    contenido.retain(|b| !matches!(b, Contenido::EntradaBitacora { r#ref } if !existe(*r#ref)));
    for e in entradas {
        let id = e.id.unwrap_or_default() as usize;
        if !contenido.iter().any(|b| matches!(b, Contenido::EntradaBitacora { r#ref } if *r#ref == id)) {
            contenido.push(Contenido::EntradaBitacora { r#ref: id });
        }
    }
    contenido
}

/// Traduce los `ref` de id de entrada a posición en `entradas`, que es lo que usa el render.
fn a_posiciones(contenido: &[Contenido], entradas: &[EntradaBitacora]) -> Vec<Contenido> {
    contenido.iter().filter_map(|b| match b {
        Contenido::EntradaBitacora { r#ref } => entradas.iter()
            .position(|e| e.id == Some(*r#ref as i64))
            .map(|i| Contenido::EntradaBitacora { r#ref: i }),
        otro => Some(otro.clone()),
    }).collect()
}

/// Arma el flip-book con las páginas del último PDF generado, que es el aprobado:
/// generar otro PDF o agregar una entrada quita la aprobación. No regenera nada.
pub fn generar_flipbook_desde_pdf(
    db: &DbState,
    obra_id: i64,
) -> Result<GenerarLibroResponse> {
    let conn = db.lock().unwrap();
    let mut obra = obtener_obra(&conn, obra_id)?
        .ok_or_else(|| anyhow::anyhow!("Obra {obra_id} no encontrada"))?;
    let (ruta_pdf, _, token_pdf) = listar_archivos_generados(&conn, obra_id)?
        .into_iter()
        .find(|(_, tipo, _)| tipo == "pdf")
        .ok_or_else(|| anyhow::anyhow!("La obra {obra_id} no tiene PDF generado"))?;
    let entradas = listar_entradas_obra(&conn, obra_id)?;
    let contenido = contenido_por_ids(obtener_contenido(&conn, obra_id)?, &entradas);
    drop(conn);
    obra.contenido = a_posiciones(&contenido, &entradas);
    obra.entradas_bitacora = entradas;
    obra.calcular_hashes_encadenados();

    // Las páginas PNG están junto al PDF, en la carpeta de su generación.
    let carpeta = Path::new(&ruta_pdf).parent()
        .ok_or_else(|| anyhow::anyhow!("Ruta de PDF inválida: {ruta_pdf}"))?;
    let paginas = crate::empaquetar::listar_paginas(&carpeta.join("paginas"))?;
    if paginas.is_empty() {
        anyhow::bail!("No se encontraron las páginas del PDF aprobado en {:?}", carpeta);
    }

    let html = crate::empaquetar::visor_autocontenido(&paginas, &obra, &carpeta.join("fotos"))?;
    // token_acceso es UNIQUE: el HTML lleva su propio token.
    let token = Uuid::new_v4().to_string();
    let ruta_html = carpeta.join(format!("libro-{token}.html"));
    std::fs::write(&ruta_html, &html)?;

    let conn = db.lock().unwrap();
    insertar_archivo_generado(&conn, obra_id, &TipoArchivo::Html, ruta_html.to_str().unwrap(), &token)?;
    drop(conn);

    Ok(GenerarLibroResponse {
        ruta_pdf,
        url_pdf: format!("/api/v1/obras/{obra_id}/libro/pdf?token={token_pdf}"),
        ruta_html: Some(ruta_html.to_string_lossy().to_string()),
        url_html: Some(format!("/api/v1/obras/{obra_id}/libro/html?token={token}")),
        token,
    })
}
#[cfg(test)]
mod tests {
    use super::*;

    fn entrada(id: i64) -> EntradaBitacora {
        EntradaBitacora {
            id: Some(id), obra_id: 1, orden: None, fecha: "f".into(), clima: "c".into(),
            personal_en_obra: 1, trabajos_realizados: "t".into(), materiales: vec![],
            incidencias: "".into(), observaciones: "".into(), fotos: vec![], firmado_por: None, hash: None,
        }
    }

    fn tipos(c: &[Contenido]) -> Vec<String> {
        c.iter().map(|b| match b {
            Contenido::Portada => "portada".into(),
            Contenido::Indice => "indice".into(),
            Contenido::EntradaBitacora { r#ref } => format!("e{ref}"),
            Contenido::Foto { .. } => "foto".into(),
            Contenido::TextoSuelto { .. } => "texto".into(),
        }).collect()
    }

    #[test]
    fn nombre_de_foto_solo_acepta_fotos_de_la_carpeta() {
        assert_eq!(nombre_de_foto("fotos/ab12.jpg"), Some("ab12.jpg"));
        for malo in ["ab12.jpg", "fotos/", "fotos/../libros.db", "fotos/a/b.jpg", "fotos/..\\x", "/etc/passwd"] {
            assert_eq!(nombre_de_foto(malo), None, "{malo}");
        }
    }

    #[test]
    fn sin_orden_guardado_usa_el_de_siempre() {
        let entradas = [entrada(7), entrada(3)];
        assert_eq!(tipos(&contenido_por_ids(None, &entradas)), ["portada", "indice", "e7", "e3"]);
    }

    #[test]
    fn respeta_el_orden_guardado_quita_las_borradas_y_agrega_las_nuevas() {
        let entradas = [entrada(7), entrada(3), entrada(9)];
        let guardado = vec![
            Contenido::Portada,
            Contenido::EntradaBitacora { r#ref: 3 },
            Contenido::TextoSuelto { titulo: None, cuerpo: "x".into() },
            Contenido::EntradaBitacora { r#ref: 42 }, // ya no existe
            Contenido::EntradaBitacora { r#ref: 7 },
        ];
        let c = contenido_por_ids(Some(guardado), &entradas);
        assert_eq!(tipos(&c), ["portada", "e3", "texto", "e7", "e9"]);
        // Al render le llegan posiciones: 3 está en la 1, 7 en la 0, 9 en la 2.
        assert_eq!(tipos(&a_posiciones(&c, &entradas)), ["portada", "e1", "texto", "e0", "e2"]);
    }
}
