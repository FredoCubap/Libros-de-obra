use anyhow::{Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::path::Path;

/// Lee una imagen y devuelve una cadena data URL lista para incrustar en HTML.
pub fn imagen_a_data_url(ruta: &Path) -> Result<String> {
    let bytes = std::fs::read(ruta)
        .with_context(|| format!("No se pudo leer la imagen {:?}", ruta))?;
    let encoded = STANDARD.encode(&bytes);
    let mime = mime_de_ruta(ruta);
    Ok(format!("data:{mime};base64,{encoded}"))
}

fn mime_de_ruta(ruta: &Path) -> &'static str {
    match ruta.extension().and_then(|e| e.to_str()) {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        _ => "application/octet-stream",
    }
}

/// Genera libro.html autocontenido a partir de la plantilla de visor.
pub fn generar_visor_html(
    plantilla_html: &str,
    paginas: &[std::path::PathBuf],
    pagina_titulo: &str,
) -> Result<String> {
    let mut slides_html = String::new();
    for (i, p) in paginas.iter().enumerate() {
        let data_url = imagen_a_data_url(p)?;
        let numero = i + 1;
        slides_html.push_str(&format!(
            r#"<div class="page-fallback"><img src="{}" alt="Página {numero}"></div>"#,
            data_url
        ));
    }

    let html = plantilla_html
        .replace("{{titulo}}", pagina_titulo)
        .replace("{{slides}}", &slides_html);

    Ok(html)
}