use crate::backend::db::{
    DbState, obtener_obra, listar_entradas_obra, insertar_archivo_generado,
};
use crate::modelo::{Contenido, TipoArchivo};
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Genera un Libro de obra (PDF + visor HTML) a partir de las entradas guardadas en SQLite.
/// Cada generación usa su propia carpeta `salida/<token>/`, para que dos obras
/// (o dos generaciones) no se pisen las páginas ni el PDF.
/// `incluir_indice: None` toma el valor guardado en la config de la obra.
/// Devuelve el token, rutas de archivo y URLs de descarga.
pub fn generar_libro_desde_bd(
    db: &DbState,
    obra_id: i64,
    incluir_indice: Option<bool>,
    incluir_flipbook: bool,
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

    // 8. Recopilar imágenes generadas
    let mut paginas: Vec<PathBuf> = std::fs::read_dir(&paginas_dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("png"))
        .collect();
    paginas.sort();

    if paginas.is_empty() {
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

    // 9. Visor HTML (flip-book): solo si se pide; la ruta /pdf no lo genera
    let ruta_html = if incluir_flipbook {
        let plantilla_html = Path::new("plantillas/visor.html");
        let html_plantilla = std::fs::read_to_string(plantilla_html)
            .with_context(|| format!("No se pudo leer {:?}", plantilla_html))?;
        let mut html = crate::empaquetar::generar_visor_html(&html_plantilla, &paginas, &obra_con_contenido.nombre)?;
        let page_flip_src = Path::new("plantillas/page-flip.min.js");
        if page_flip_src.exists() {
            let js = std::fs::read_to_string(page_flip_src)?;
            html = html.replace(
                "<script src=\"page-flip.min.js\"></script>",
                &format!("<script>{js}</script>"),
            );
        }
        let ruta = salida_path.join(format!("{nombre_base}.html"));
        std::fs::write(&ruta, &html)?;
        Some(ruta)
    } else {
        None
    };

    // 10. Registrar archivos generados en BD
    let conn = db.lock().unwrap();
    insertar_archivo_generado(
        &conn,
        obra_id,
        &TipoArchivo::Pdf,
        ruta_pdf.to_str().unwrap(),
        &token,
    )?;
    if let Some(ruta) = &ruta_html {
        // token_acceso es UNIQUE: el HTML lleva su propio token.
        let token_html = Uuid::new_v4().to_string();
        insertar_archivo_generado(&conn, obra_id, &TipoArchivo::Html, ruta.to_str().unwrap(), &token_html)?;
    }
    drop(conn);

    Ok(crate::backend::server::GenerarLibroResponse {
        token: token.clone(),
        ruta_pdf: ruta_pdf.to_string_lossy().to_string(),
        url_pdf: format!("/api/v1/obras/{obra_id}/libro/pdf"),
        url_html: ruta_html.as_ref().map(|_| format!("/api/v1/obras/{obra_id}/libro/html")),
        ruta_html: ruta_html.map(|r| r.to_string_lossy().to_string()),
    })
}