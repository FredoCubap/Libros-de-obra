use crate::modelo;

/// Construye el bloque Typst para todos los bloques de `contenido[]`,
/// respetando el orden definido por el usuario.
/// Cada bloque se separa con `#pagebreak()` para iniciar en página nueva.
/// Si `incluir_indice` es false, se saltan los bloques de tipo `Indice`.
pub fn construir_contenido_dinamico(obra: &modelo::Obra, incluir_indice: bool) -> String {
    let mut salida = String::new();
    let mut primero = true;

    for (i, bloque) in obra.contenido.iter().enumerate() {
        // Saltar índice si no se incluye
        if matches!(bloque, modelo::Contenido::Indice) && !incluir_indice {
            continue;
        }

        if !primero {
            salida.push_str("#pagebreak()\n");
        }
        primero = false;
        // Marca invisible al inicio del bloque: el índice la usa para saber su folio.
        salida.push_str(&format!("#metadata(none) <pagina-{i}>\n"));

        match bloque {
            modelo::Contenido::Portada => {
                salida.push_str(&render_portada(obra));
            }
            modelo::Contenido::Indice => {
                salida.push_str(&render_indice(obra));
            }
            modelo::Contenido::EntradaBitacora { r#ref } => {
                salida.push_str(&render_entrada_bitacora(obra, *r#ref));
            }
            modelo::Contenido::Foto {
                archivo,
                titulo,
                texto_informativo,
            } => {
                salida.push_str(&render_foto(archivo, titulo, texto_informativo));
            }
            modelo::Contenido::TextoSuelto { titulo, cuerpo } => {
                salida.push_str(&render_texto_suelto(titulo, cuerpo));
            }
        }
    }

    salida
}

/// Renderiza una entrada de bitácora referenciada por índice.
/// Incluye el hash SHA-256 encadenado al final para integridad.
fn render_entrada_bitacora(obra: &modelo::Obra, idx: usize) -> String {
    let e = &obra.entradas_bitacora[idx];
    let mut s = format!("== {} — {}\n", e.fecha, e.clima);

    campo(&mut s, "Personal en obra", &e.personal_en_obra.to_string());
    campo(&mut s, "Trabajos realizados", &e.trabajos_realizados);
    if !e.materiales.is_empty() {
        campo(&mut s, "Materiales", &e.materiales.join(", "));
    }
    if !e.incidencias.trim().is_empty() {
        campo(&mut s, "Incidencias", &e.incidencias);
    }
    if !e.observaciones.trim().is_empty() {
        campo(&mut s, "Observaciones", &e.observaciones);
    }
    if !e.fotos.is_empty() {
        campo(&mut s, "Fotos", &e.fotos.join(", "));
    }
    if let Some(f) = &e.firmado_por {
        campo(&mut s, "Firmado por", f);
    }
    if let Some(h) = &e.hash {
        campo(&mut s, "Hash SHA-256", h);
    }
    s
}

/// Agrega una línea "*Etiqueta:* valor" con salto de línea forzado (`\` en Typst):
/// un salto simple no corta el párrafo y los campos salían todos pegados.
fn campo(s: &mut String, etiqueta: &str, valor: &str) {
    s.push_str(&format!("*{etiqueta}:* {valor} \\\n"));
}

/// Renderiza la portada visual personalizable.
fn render_portada(obra: &modelo::Obra) -> String {
    let mut s = String::new();

    s.push_str("= ");
    s.push_str(&obra.config.titulo_portada);
    s.push('\n');

    if !obra.config.subtitulo_portada.trim().is_empty() {
        s.push_str("*");
        s.push_str(&obra.config.subtitulo_portada);
        s.push('*');
        s.push('\n');
    }

    if let Some(img) = &obra.config.imagen_portada {
        s.push_str("#image(\"");
        s.push_str(img);
        s.push_str("\", width: 60%)\n");
        s.push_str("#v(0.5cm)\n");
    }

    campo(&mut s, "Obra", &obra.nombre);
    campo(&mut s, "Ubicación", &obra.ubicacion);
    campo(&mut s, "Propietario", &obra.propietario);
    campo(&mut s, "Contratista", &obra.contratista);
    campo(&mut s, "Director de obra", &obra.director_obra);
    if let Some(fecha) = &obra.config.fecha_emision {
        campo(&mut s, "Fecha de emisión", fecha);
    }
    if let Some(autor) = &obra.config.autor {
        campo(&mut s, "Autor", autor);
    }

    s
}

/// Renderiza el índice opcional, como lista. El folio de cada bloque lo calcula
/// Typst al compilar, desde la marca `<pagina-N>` que deja `construir_contenido_dinamico`:
/// sale bien aunque una entrada ocupe más de una página.
fn render_indice(obra: &modelo::Obra) -> String {
    let mut s = String::new();

    s.push_str("= Índice\n");
    s.push_str("#v(0.8cm)\n");

    for (i, bloque) in obra.contenido.iter().enumerate() {
        let texto = match bloque {
            modelo::Contenido::Portada => "Portada".to_string(),
            modelo::Contenido::Indice => "Índice".to_string(),
            modelo::Contenido::EntradaBitacora { r#ref } => {
                let entrada = &obra.entradas_bitacora[*r#ref];
                format!("{} — {}", entrada.fecha, entrada.clima)
            }
            modelo::Contenido::Foto { titulo, .. } => titulo.clone().unwrap_or_else(|| "Foto".into()),
            modelo::Contenido::TextoSuelto { titulo, .. } => titulo.clone().unwrap_or_else(|| "Texto".into()),
        };
        s.push_str(&format!(
            "- {texto} — folio #context counter(page).at(<pagina-{i}>).first()\n"
        ));
    }

    s
}

/// Renderiza una página de foto con imagen centrada y texto informativo opcional.
fn render_foto(
    archivo: &str,
    titulo: &Option<String>,
    texto_informativo: &Option<String>,
) -> String {
    let mut s = String::new();

    s.push_str("#image(\"");
    s.push_str(archivo);
    s.push_str("\", width: 80%)\n");
    s.push_str("#v(0.5cm)\n");

    if let Some(t) = titulo {
        if !t.trim().is_empty() {
            s.push_str("== ");
            s.push_str(t);
            s.push('\n');
        }
    }

    if let Some(txt) = texto_informativo {
        if !txt.trim().is_empty() {
            s.push_str(txt);
            s.push('\n');
        }
    }

    s
}

/// Renderiza un bloque de texto suelto con título y cuerpo opcional.
fn render_texto_suelto(titulo: &Option<String>, cuerpo: &str) -> String {
    let mut s = String::new();

    if let Some(t) = titulo {
        if !t.trim().is_empty() {
            s.push_str("== ");
            s.push_str(t);
            s.push('\n');
        }
    }

    s.push_str(cuerpo);
    s.push('\n');

    s
}
#[cfg(test)]
mod tests {
    use super::*;

    fn ejemplo() -> modelo::Obra {
        let valor = serde_json::from_str(include_str!("../ejemplo/obra.json")).unwrap();
        modelo::Obra::desde_json(valor).unwrap()
    }

    #[test]
    fn el_indice_usa_marcas_de_pagina_y_no_marcadores_sin_resolver() {
        let obra = ejemplo();
        let typ = construir_contenido_dinamico(&obra, true);
        // Una marca por bloque, y el índice consulta la de cada uno.
        for i in 0..obra.contenido.len() {
            assert!(typ.contains(&format!("#metadata(none) <pagina-{i}>")), "falta la marca {i}");
            assert!(typ.contains(&format!("counter(page).at(<pagina-{i}>)")), "el índice no consulta {i}");
        }
        assert!(!typ.contains("{{folio"));
        assert!(typ.contains("- Portada — folio"), "el índice debe ser una lista");
    }

    #[test]
    fn los_campos_de_una_entrada_van_en_lineas_separadas() {
        let s = render_entrada_bitacora(&ejemplo(), 0);
        assert!(s.contains("*Personal en obra:* 6 \\\n*Trabajos realizados:*"));
    }
}
