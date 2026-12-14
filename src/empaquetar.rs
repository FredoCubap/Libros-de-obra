use anyhow::{Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::path::{Path, PathBuf};

use crate::modelo::{Contenido, Obra};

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
pub fn visor_autocontenido(
    paginas: &[PathBuf],
    obra: &Obra,
    fotos_dir: &Path,
) -> Result<String> {
    let plantilla_html = Path::new("plantillas/visor.html");
    let html_plantilla = std::fs::read_to_string(plantilla_html)
        .with_context(|| format!("No se pudo leer {:?}", plantilla_html))?;
    let mut html = generar_visor_html(&html_plantilla, paginas, obra, fotos_dir)?;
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
    match ruta.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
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
    obra: &Obra,
    fotos_dir: &Path,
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
    let contenido_lectura = generar_contenido_lectura(obra, fotos_dir)?;

    let html = plantilla_html
        .replace("{{titulo}}", &escapar_html(&obra.nombre))
        .replace("{{slides}}", &slides_html)
        .replace("{{contenido_lectura}}", &contenido_lectura);

    Ok(html)
}

fn generar_contenido_lectura(obra: &Obra, fotos_dir: &Path) -> Result<String> {
    let mut html = String::from("<article class=\"reader-document\">");

    for (indice, bloque) in obra.contenido.iter().enumerate() {
        if matches!(bloque, Contenido::Indice) && !obra.config.incluir_indice {
            continue;
        }

        html.push_str(&format!(
            "<section class=\"reader-page\" id=\"lectura-pagina-{indice}\">"
        ));
        match bloque {
            Contenido::Portada => {
                if let Some(imagen) = &obra.config.imagen_portada {
                    html.push_str(&html_imagen(
                        fotos_dir,
                        imagen,
                        "Imagen de portada",
                        "reader-cover-image",
                    )?);
                }
                html.push_str("<p class=\"reader-subtitle\">");
                html.push_str(&escapar_html(&obra.config.subtitulo_portada));
                html.push_str("</p><h2>");
                html.push_str(&escapar_html(&obra.config.titulo_portada));
                html.push_str("</h2><dl class=\"reader-fields\">");
                agregar_campo(&mut html, "Obra", &obra.nombre);
                agregar_campo(&mut html, "Ubicación", &obra.ubicacion);
                agregar_campo(&mut html, "Propietario", &obra.propietario);
                agregar_campo(&mut html, "Contratista", &obra.contratista);
                agregar_campo(&mut html, "Director de obra", &obra.director_obra);
                if let Some(fecha) = &obra.config.fecha_emision {
                    agregar_campo(&mut html, "Fecha de emisión", fecha);
                }
                if let Some(autor) = &obra.config.autor {
                    agregar_campo(&mut html, "Autor", autor);
                }
                html.push_str("</dl>");
            }
            Contenido::Indice => {
                html.push_str("<h2>Índice</h2><ol class=\"reader-index\">");
                for (i, entrada) in obra.contenido.iter().enumerate() {
                    if matches!(entrada, Contenido::Portada | Contenido::Indice) {
                        continue;
                    }
                    let titulo = titulo_bloque(obra, entrada)?;
                    html.push_str(&format!(
                        "<li><a href=\"#lectura-pagina-{i}\">{}</a></li>",
                        escapar_html(&titulo)
                    ));
                }
                html.push_str("</ol>");
            }
            Contenido::EntradaBitacora { r#ref } => {
                let entrada = obra.entradas_bitacora.get(*r#ref).with_context(|| {
                    format!("Referencia de entrada_bitacora fuera de rango: {ref}")
                })?;
                html.push_str("<h2>");
                html.push_str(&escapar_html(&entrada.fecha));
                if !entrada.clima.trim().is_empty() {
                    html.push_str(" · ");
                    html.push_str(&escapar_html(&entrada.clima));
                }
                html.push_str("</h2><dl class=\"reader-fields\">");
                agregar_campo(
                    &mut html,
                    "Personal en obra",
                    &entrada.personal_en_obra.to_string(),
                );
                agregar_campo(&mut html, "Trabajos realizados", &entrada.trabajos_realizados);
                if !entrada.materiales.is_empty() {
                    agregar_campo(&mut html, "Materiales", &entrada.materiales.join(", "));
                }
                agregar_campo(&mut html, "Incidencias", &entrada.incidencias);
                agregar_campo(&mut html, "Observaciones", &entrada.observaciones);
                if let Some(firmado_por) = &entrada.firmado_por {
                    agregar_campo(&mut html, "Firmado por", firmado_por);
                }
                html.push_str("</dl>");
                for foto in &entrada.fotos {
                    html.push_str(&html_imagen(
                        fotos_dir,
                        foto,
                        "Fotografía de la entrada",
                        "reader-photo",
                    )?);
                }
            }
            Contenido::Foto {
                archivo,
                titulo,
                texto_informativo,
            } => {
                if let Some(titulo) = titulo.as_deref().filter(|s| !s.trim().is_empty()) {
                    html.push_str("<h2>");
                    html.push_str(&escapar_html(titulo));
                    html.push_str("</h2>");
                }
                html.push_str(&html_imagen(
                    fotos_dir,
                    archivo,
                    titulo.as_deref().unwrap_or("Fotografía de la obra"),
                    "reader-photo",
                )?);
                if let Some(texto) = texto_informativo.as_deref().filter(|s| !s.trim().is_empty()) {
                    html.push_str("<p>");
                    html.push_str(&escapar_html(texto));
                    html.push_str("</p>");
                }
            }
            Contenido::TextoSuelto { titulo, cuerpo } => {
                if let Some(titulo) = titulo.as_deref().filter(|s| !s.trim().is_empty()) {
                    html.push_str("<h2>");
                    html.push_str(&escapar_html(titulo));
                    html.push_str("</h2>");
                }
                html.push_str("<p>");
                html.push_str(&escapar_html(cuerpo));
                html.push_str("</p>");
            }
        }
        html.push_str("</section>");
    }

    html.push_str("</article>");
    Ok(html)
}

fn titulo_bloque(obra: &Obra, bloque: &Contenido) -> Result<String> {
    Ok(match bloque {
        Contenido::EntradaBitacora { r#ref } => {
            let entrada = obra.entradas_bitacora.get(*r#ref).with_context(|| {
                format!("Referencia de entrada_bitacora fuera de rango: {ref}")
            })?;
            format!("{} · {}", entrada.fecha, entrada.clima)
        }
        Contenido::Foto { titulo, .. } => titulo.clone().unwrap_or_else(|| "Fotografía".into()),
        Contenido::TextoSuelto { titulo, .. } => {
            titulo.clone().unwrap_or_else(|| "Texto".into())
        }
        Contenido::Portada => obra.config.titulo_portada.clone(),
        Contenido::Indice => "Índice".into(),
    })
}

fn agregar_campo(html: &mut String, etiqueta: &str, valor: &str) {
    if valor.trim().is_empty() {
        return;
    }
    html.push_str("<dt>");
    html.push_str(&escapar_html(etiqueta));
    html.push_str("</dt><dd>");
    html.push_str(&escapar_html(valor));
    html.push_str("</dd>");
}

fn html_imagen(
    fotos_dir: &Path,
    referencia: &str,
    alt: &str,
    clase: &str,
) -> Result<String> {
    let nombre = Path::new(referencia)
        .file_name()
        .and_then(|nombre| nombre.to_str())
        .filter(|nombre| !nombre.is_empty() && *nombre != "." && *nombre != ".." && !nombre.contains(".."))
        .with_context(|| format!("Referencia de imagen inválida: {referencia}"))?;
    let ruta = fotos_dir.join(nombre);
    let data_url = imagen_a_data_url(&ruta)?;
    Ok(format!(
        "<img class=\"{clase}\" src=\"{data_url}\" alt=\"{}\" loading=\"lazy\">",
        escapar_html(alt)
    ))
}

fn escapar_html(texto: &str) -> String {
    texto
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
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

    #[test]
    fn lector_escapa_texto_y_respeta_el_orden_de_contenido() {
        let obra = Obra {
            id: None,
            nombre: "Obra".into(),
            ubicacion: String::new(),
            propietario: String::new(),
            contratista: String::new(),
            director_obra: String::new(),
            estado: crate::modelo::EstadoObra::Borrador,
            fecha_creacion: String::new(),
            config: crate::modelo::ConfigObra {
                titulo_portada: "Título".into(),
                subtitulo_portada: String::new(),
                imagen_portada: None,
                incluir_indice: false,
                incluir_flipbook: true,
                autor: None,
                fecha_emision: None,
            },
            entradas_bitacora: Vec::new(),
            contenido: vec![
                Contenido::TextoSuelto {
                    titulo: Some("<script>primero</script>".into()),
                    cuerpo: "Texto & detalle".into(),
                },
                Contenido::TextoSuelto {
                    titulo: Some("Segundo".into()),
                    cuerpo: "Final".into(),
                },
            ],
        };
        let html = generar_contenido_lectura(&obra, Path::new("fotos")).unwrap();

        assert!(html.contains("&lt;script&gt;primero&lt;/script&gt;"));
        assert!(html.contains("Texto &amp; detalle"));
        assert!(!html.contains("<script>primero"));
        assert!(html.find("Texto &amp; detalle").unwrap() < html.find("Final").unwrap());
    }

    #[test]
    fn lector_incrusta_imagenes_de_obra_como_data_url() {
        let dir = std::env::temp_dir().join(format!("libro-obra-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("foto.JPG"), b"foto").unwrap();
        let obra = Obra {
            id: None,
            nombre: "Obra".into(),
            ubicacion: String::new(),
            propietario: String::new(),
            contratista: String::new(),
            director_obra: String::new(),
            estado: crate::modelo::EstadoObra::Borrador,
            fecha_creacion: String::new(),
            config: crate::modelo::ConfigObra {
                titulo_portada: "Título".into(),
                subtitulo_portada: String::new(),
                imagen_portada: None,
                incluir_indice: false,
                incluir_flipbook: true,
                autor: None,
                fecha_emision: None,
            },
            entradas_bitacora: Vec::new(),
            contenido: vec![Contenido::Foto {
                archivo: "fotos/foto.JPG".into(),
                titulo: Some("Foto".into()),
                texto_informativo: None,
            }],
        };
        let html = generar_contenido_lectura(&obra, &dir).unwrap();

        assert!(html.contains("data:image/jpeg;base64,Zm90bw=="));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
