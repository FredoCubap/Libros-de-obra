use crate::backend::db::{DbState, insertar_libro_generado, listar_entradas};
use crate::modelo::{Contenido, Obra, Config, DatosObra};
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Genera un Libro de obra (PDF + visor HTML) a partir de las entradas guardadas en SQLite.
/// Devuelve el token, rutas de archivo y URLs de descarga.
pub fn generar_libro_desde_bd(
    db: &DbState,
    incluir_indice: bool,
    incluir_flipbook: bool,
    ppi: u32,
    salida: &str,
) -> Result<crate::backend::server::GenerarLibroResponse> {
    // 1. Obtener entradas de BD
    let conn = db.lock().unwrap();
    let entradas_bd = listar_entradas(&conn)?;
    drop(conn);

    // 2. Construir configuración por defecto
    let config = Config {
        titulo_portada: "Libro de Obra".to_string(),
        subtitulo_portada: "Bitácora de construcción".to_string(),
        imagen_portada: None,
        incluir_indice,
        incluir_flipbook,
        autor: None,
        fecha_emision: None,
    };

    let obra_datos = DatosObra {
        nombre: "Libro de Obra Generado".to_string(),
        ubicacion: "—".to_string(),
        propietario: "—".to_string(),
        contratista: "—".to_string(),
        director_obra: "—".to_string(),
    };

    // 3. Construir array contenido[]: portada, índice (opcional), luego cada entrada
    let mut contenido = vec![Contenido::Portada];
    if incluir_indice {
        contenido.push(Contenido::Indice);
    }
    for _ in &entradas_bd {
        // Usaremos un contador para ref; se llena después
    }
    for (i, _) in entradas_bd.iter().enumerate() {
        contenido.push(Contenido::EntradaBitacora { r#ref: i });
    }

    // 4. Construir Obra completa
    let mut obra = Obra {
        config,
        obra: obra_datos,
        entradas_bitacora: entradas_bd,
        contenido,
    };

    // 5. Calcular hashes SHA-256 encadenados
    obra.calcular_hashes_encadenados();

    // 6. Crear directorio de salida
    let salida_path = Path::new(salida);
    std::fs::create_dir_all(salida_path)?;
    let paginas_dir = salida_path.join("paginas");
    std::fs::create_dir_all(&paginas_dir)?;

    // 7. Generar plantilla .typ
    let plantilla_typ = Path::new("plantillas/libro.typ");
    let salida_typ = salida_path.join("libro_generado.typ");
    crate::typst::renderizar_typst(&obra, plantilla_typ, &salida_typ, incluir_indice)?;

    // 8. Compilar con Typst (PDF + PNG por página)
    crate::typst::compilar_typst(&salida_typ, salida_path, ppi)?;

    // 9. Recopilar imágenes generadas
    let mut paginas: Vec<PathBuf> = std::fs::read_dir(&paginas_dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("png"))
        .collect();
    paginas.sort();

    if paginas.is_empty() {
        anyhow::bail!("No se generaron imágenes de página");
    }

    // 10. Generar libro.html autocontenido
    let plantilla_html = Path::new("plantillas/visor.html");
    let html_plantilla = std::fs::read_to_string(plantilla_html)
        .with_context(|| format!("No se pudo leer {:?}", plantilla_html))?;
    let html = crate::empaquetar::generar_visor_html(&html_plantilla, &paginas, &obra.obra.nombre)?;

    // 11. Vendorizar page-flip JS inline
    let page_flip_src = Path::new("plantillas/page-flip.min.js");
    let mut html_final = html;
    if page_flip_src.exists() {
        let js = std::fs::read_to_string(page_flip_src)?;
        html_final = html_final.replace("<script src=\"page-flip.min.js\"></script>", &format!("<script>{js}</script>"));
    }

    // 12. Escribir archivos finales
    let token = Uuid::new_v4().to_string();
    let nombre_base = format!("libro-{token}");
    let ruta_pdf = salida_path.join(format!("{nombre_base}.pdf"));
    let ruta_html = salida_path.join(format!("{nombre_base}.html"));

    // Renombrar libro-obra.pdf -> libro-{token}.pdf
    let pdf_origen = salida_path.join("libro-obra.pdf");
    if pdf_origen.exists() {
        std::fs::rename(&pdf_origen, &ruta_pdf)?;
    } else {
        anyhow::bail!("No se generó el archivo libro-obra.pdf");
    }

    std::fs::write(&ruta_html, &html_final)?;

    // 11. Registrar libro generado en BD
    let conn = db.lock().unwrap();
    insertar_libro_generado(&conn, &token, ruta_pdf.to_str().unwrap(), ruta_html.to_str().unwrap())?;
    drop(conn);

    Ok(crate::backend::server::GenerarLibroResponse {
        token: token.clone(),
        ruta_pdf: ruta_pdf.to_string_lossy().to_string(),
        ruta_html: ruta_html.to_string_lossy().to_string(),
        url_pdf: format!("/api/v1/libro/{token}?formato=pdf"),
        url_html: format!("/api/v1/libro/{token}?formato=html"),
    })
}