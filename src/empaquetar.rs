use anyhow::{Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::path::{Path, PathBuf};

/// Páginas PNG de `dir` en orden numérico: p-2 va antes que p-10
/// (el orden alfabético las desordenaba a partir de la página 10).
pub fn listar_paginas(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut paginas: Vec<PathBuf> = std::fs::read_dir(dir)
        .with_context(|| format!("No se pudo leer {:?}", dir))?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("png"))
        .collect();
    paginas.sort_by_key(|p| {
        let numero = p.file_stem().and_then(|s| s.to_str())
            .and_then(|s| s.rsplit('-').next())
            .and_then(|n| n.parse::<u32>().ok());
        (numero, p.clone())
    });
    Ok(paginas)
}

/// Visor HTML autocontenido (plantilla + páginas en base64 + page-flip inline, sin CDN).
pub fn visor_autocontenido(paginas: &[PathBuf], titulo: &str) -> Result<String> {
    let plantilla_html = Path::new("plantillas/visor.html");
    let html_plantilla = std::fs::read_to_string(plantilla_html)
        .with_context(|| format!("No se pudo leer {:?}", plantilla_html))?;
    let mut html = generar_visor_html(&html_plantilla, paginas, titulo)?;
    let page_flip_src = Path::new("plantillas/page-flip.min.js");
    if page_flip_src.exists() {
        let js = std::fs::read_to_string(page_flip_src)?;
        html = html.replace("<script src=\"page-flip.min.js\"></script>", &format!("<script>{js}</script>"));
    }
    Ok(html)
}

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
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listar_paginas_ordena_por_numero() {
        let dir = std::env::temp_dir().join(format!("libro-obra-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        for n in [1, 2, 10, 11, 3] {
            std::fs::write(dir.join(format!("p-{n}.png")), b"").unwrap();
        }
        std::fs::write(dir.join("notas.txt"), b"").unwrap();
        let nombres: Vec<String> = listar_paginas(&dir).unwrap().iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(nombres, ["p-1.png", "p-2.png", "p-3.png", "p-10.png", "p-11.png"]);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
