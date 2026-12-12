use crate::backend::db::{
    DbState, obtener_obra, listar_entradas_obra, listar_archivos_generados, insertar_archivo_generado,
};
use crate::modelo::{Contenido, TipoArchivo};
use anyhow::Result;
use std::path::Path;
use uuid::Uuid;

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
) -> Result<crate::backend::server::GenerarLibroResponse> {
    // 1. Obtener obra y entradas de BD
    let conn = db.lock().unwrap();
    let obra = obtener_obra(&conn, obra_id)?
        .ok_or_else(|| anyhow::anyhow!("Obra {obra_id} no encontrada"))?;
    let entradas = listar_entradas_obra(&conn, obra_id)?;
    drop(conn);
    let incluir_indice = incluir_indice.unwrap_or(obra.config.incluir_indice);

    // 2. Construir array contenido[]: portada, índice (opcional), luego cada entrada
    let mut contenido = vec![Contenido::Portada];
    if incluir_indice {
        contenido.push(Contenido::Indice);
    }
    for (i, _) in entradas.iter().enumerate() {
        contenido.push(Contenido::EntradaBitacora { r#ref: i });
    }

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

    Ok(crate::backend::server::GenerarLibroResponse {
        token: token.clone(),
        ruta_pdf: ruta_pdf.to_string_lossy().to_string(),
        url_pdf: format!("/api/v1/obras/{obra_id}/libro/pdf"),
        ruta_html: None,
        url_html: None,
    })
}

/// Arma el flip-book con las páginas del último PDF generado, que es el aprobado:
/// generar otro PDF o agregar una entrada quita la aprobación. No regenera nada.
pub fn generar_flipbook_desde_pdf(
    db: &DbState,
    obra_id: i64,
) -> Result<crate::backend::server::GenerarLibroResponse> {
    let conn = db.lock().unwrap();
    let obra = obtener_obra(&conn, obra_id)?
        .ok_or_else(|| anyhow::anyhow!("Obra {obra_id} no encontrada"))?;
    let (ruta_pdf, _) = listar_archivos_generados(&conn, obra_id)?
        .into_iter()
        .find(|(_, tipo)| tipo == "pdf")
        .ok_or_else(|| anyhow::anyhow!("La obra {obra_id} no tiene PDF generado"))?;
    drop(conn);

    // Las páginas PNG están junto al PDF, en la carpeta de su generación.
    let carpeta = Path::new(&ruta_pdf).parent()
        .ok_or_else(|| anyhow::anyhow!("Ruta de PDF inválida: {ruta_pdf}"))?;
    let paginas = crate::empaquetar::listar_paginas(&carpeta.join("paginas"))?;
    if paginas.is_empty() {
        anyhow::bail!("No se encontraron las páginas del PDF aprobado en {:?}", carpeta);
    }

    let html = crate::empaquetar::visor_autocontenido(&paginas, &obra.nombre)?;
    // token_acceso es UNIQUE: el HTML lleva su propio token.
    let token = Uuid::new_v4().to_string();
    let ruta_html = carpeta.join(format!("libro-{token}.html"));
    std::fs::write(&ruta_html, &html)?;

    let conn = db.lock().unwrap();
    insertar_archivo_generado(&conn, obra_id, &TipoArchivo::Html, ruta_html.to_str().unwrap(), &token)?;
    drop(conn);

    Ok(crate::backend::server::GenerarLibroResponse {
        token,
        ruta_pdf,
        url_pdf: format!("/api/v1/obras/{obra_id}/libro/pdf"),
        ruta_html: Some(ruta_html.to_string_lossy().to_string()),
        url_html: Some(format!("/api/v1/obras/{obra_id}/libro/html")),
    })
}