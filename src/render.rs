use crate::modelo;

/// Escapa texto del usuario para el marcado de Typst: se muestra literal y no
/// abre matemática ($), código (#), negrita (*), listas (- + 1.), comentarios
/// (//), etiquetas (<>), referencias (@)… Sin esto, un "$200" en una entrada
/// impedía generar el PDF. Los saltos de línea pasan a saltos forzados.
pub fn escapar(texto: &str) -> String {
    let mut s = String::with_capacity(texto.len() + 8);
    for c in texto.chars() {
        match c {
            '\\' | '#' | '$' | '*' | '_' | '`' | '<' | '>' | '@' | '[' | ']' | '~' | '=' | '-'
            | '+' | '/' | '.' => {
                s.push('\\');
                s.push(c);
            }
            '\r' => {}
            '\n' => s.push_str(" \\\n"),
            _ => s.push(c),
        }
    }
    s
}

/// Escapa una ruta para un literal de cadena de Typst ("...").
fn cadena(texto: &str) -> String {
    texto.replace('\\', "\\\\").replace('"', "\\\"")
}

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

    // Página final de verificación de integridad (hashes completos de cada entrada).
    if !obra.entradas_bitacora.is_empty() {
        salida.push_str(&render_verificacion(obra));
    }

    salida
}

/// Renderiza una entrada de bitácora referenciada por índice.
/// Mejor maquetado: fecha y clima como encabezado de sección, campos con aire
/// entre ellos, materiales en lista. El hash SHA-256 va solo en la página de
/// verificación final, no repetido en cada entrada.
fn render_entrada_bitacora(obra: &modelo::Obra, idx: usize) -> String {
    let e = &obra.entradas_bitacora[idx];
    let mut s = format!("== {} · {}\n", escapar(&e.fecha), escapar(&e.clima));
    s.push_str("#v(0.3cm)\n");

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
    s.push_str("#v(0.6cm)\n");
    s
}

/// Agrega un campo con separación vertical y salto de línea explícito.
fn campo(s: &mut String, etiqueta: &str, valor: &str) {
    s.push_str(&format!("*{etiqueta}:* {} \\\n", escapar(valor)));
    s.push_str("#v(0.12cm)\n");
}

/// Renderiza la portada visual personalizable.
/// La imagen se mantiene como fondo, pero el contenido conserva los márgenes
/// definidos en la plantilla para que ningún texto ni pie quede fuera de página.
fn render_portada(obra: &modelo::Obra) -> String {
    let mut s = String::new();

    if let Some(img) = &obra.config.imagen_portada {
        s.push_str("#set page(background: image(\"");
        s.push_str(&cadena(img));
        s.push_str("\", fit: \"cover\", width: 210mm, height: 297mm))\n");
        s.push_str("#v(0.5cm)\n");
    }

    s.push_str("= Libro de Obra\n");
    s.push_str("#v(0.3cm)\n");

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

    if obra.config.imagen_portada.is_some() {
        s.push_str("#set page(background: none)\n");
    }

    s
}

/// Renderiza el índice opcional, como lista. Salta la portada y el índice
/// mismo (no se listan a sí mismos). El folio de cada bloque lo calcula Typst
/// al compilar, desde la marca `<pagina-N>` que deja `construir_contenido_dinamico`.
fn render_indice(obra: &modelo::Obra) -> String {
    let mut s = String::new();

    s.push_str("= Índice\n");
    s.push_str("#v(0.8cm)\n");

    for (i, bloque) in obra.contenido.iter().enumerate() {
        // No listar portada ni índice como entradas del índice.
        if matches!(bloque, modelo::Contenido::Portada | modelo::Contenido::Indice) {
            continue;
        }
        let texto = match bloque {
            modelo::Contenido::EntradaBitacora { r#ref } => {
                let entrada = &obra.entradas_bitacora[*r#ref];
                format!("{} — {}", escapar(&entrada.fecha), escapar(&entrada.clima))
            }
            modelo::Contenido::Foto { titulo, .. } => {
                titulo.as_deref().map(escapar).unwrap_or_else(|| "Foto".into())
            }
            modelo::Contenido::TextoSuelto { titulo, .. } => {
                titulo.as_deref().map(escapar).unwrap_or_else(|| "Texto".into())
            }
            _ => continue,
        };
        s.push_str(&format!(
            "- {texto} — folio #context counter(page).at(<pagina-{i}>).first()\n"
        ));
    }

    s
}

/// Renderiza una foto dentro del área imprimible y deja que el texto fluya
/// naturalmente si el título o la descripción requieren más espacio.
fn render_foto(
    archivo: &str,
    titulo: &Option<String>,
    texto_informativo: &Option<String>,
) -> String {
    let mut s = String::new();

    if let Some(t) = titulo {
        if !t.trim().is_empty() {
            s.push_str(&format!("== {}\n", escapar(t)));
            s.push_str("#v(0.3cm)\n");
        }
    }
    s.push_str(&format!(
        "#image(\"{}\", width: 100%, height: 185mm, fit: \"contain\")\n",
        &cadena(archivo)
    ));
    if let Some(txt) = texto_informativo {
        if !txt.trim().is_empty() {
            s.push_str("#v(0.3cm)\n");
            s.push_str(&format!("{}\n", escapar(txt)));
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
            s.push_str(&escapar(t));
            s.push('\n');
            s.push_str("#v(0.3cm)\n");
        }
    }

    s.push_str(&escapar(cuerpo));
    s.push('\n');

    s
}

/// Renderiza la página final de verificación de integridad.
/// Lista el hash SHA-256 completo (64 chars) de cada entrada de bitácora.
fn render_verificacion(obra: &modelo::Obra) -> String {
    let mut s = String::new();

    s.push_str("#pagebreak()\n");
    s.push_str("= Verificación de integridad\n");
    s.push_str("#v(0.8cm)\n");

    let entradas_con_hash: Vec<&modelo::EntradaBitacora> = obra
        .entradas_bitacora
        .iter()
        .filter(|e| e.hash.is_some())
        .collect();

    if entradas_con_hash.is_empty() {
        s.push_str("No hay entradas con hash para verificar.\n");
        return s;
    }

    s.push_str("Cada entrada de bitácora lleva un hash SHA-256 encadenado que permite\n");
    s.push_str("verificar que el contenido no ha sido alterado tras su generación.\n");
    s.push_str("#v(0.6cm)\n");

    for e in &entradas_con_hash {
        let fecha = escapar(&e.fecha);
        let clima = escapar(&e.clima);
        let hash = e.hash.as_deref().unwrap_or("—");
        s.push_str(&format!(
            "- {} · {} — {}\n",
            fecha,
            clima,
            hash
        ));
    }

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
        // Cada bloque tiene su marca <pagina-i>, incluso portada e índice.
        for i in 0..obra.contenido.len() {
            assert!(typ.contains(&format!("#metadata(none) <pagina-{i}>")), "falta la marca {i}");
        }
        // El índice consulta la marca de cada bloque que lista (no portada ni índice).
        for (i, bloque) in obra.contenido.iter().enumerate() {
            if matches!(bloque, modelo::Contenido::Portada | modelo::Contenido::Indice) {
                continue;
            }
            assert!(typ.contains(&format!("counter(page).at(<pagina-{i}>)")), "el índice no consulta {i}");
        }
        assert!(!typ.contains("{{folio"));
        // El índice no debe listar "Portada" ni "Índice" como entradas de lista.
        assert!(!typ.contains("\n- Portada"), "el índice no lista portada");
        assert!(!typ.contains("\n- Índice"), "el índice no lista a sí mismo");
        assert!(typ.contains("folio"), "el índice tiene folios");
    }

    #[test]
    fn los_campos_de_una_entrada_van_en_lineas_separadas() {
        let s = render_entrada_bitacora(&ejemplo(), 0);
        assert!(s.contains("*Personal en obra:* 6 \\\n#v(0.12cm)\n*Trabajos realizados:*"));
    }

    #[test]
    fn la_portada_con_imagen_no_elimina_los_margenes_de_pagina() {
        let obra = ejemplo();
        let portada = render_portada(&obra);

        assert!(portada.contains("#set page(background: image("));
        assert!(!portada.contains("margin: (top: 0mm"));
        assert!(portada.contains("#set page(background: none)"));
    }

    #[test]
    fn las_fotos_se_ajustan_al_area_imprimible_sin_recortarse() {
        let foto = render_foto(
            "foto.jpg",
            &Some("Detalle".into()),
            &Some("Descripción".into()),
        );

        assert!(foto.contains("width: 100%, height: 185mm, fit: \"contain\""));
        assert!(foto.find("== Detalle").unwrap() < foto.find("#image(").unwrap());
        assert!(foto.contains("Descripción"));
        assert!(!foto.contains("#stack("));
    }

    #[test]
    fn escapar_deja_literal_el_marcado_de_typst() {
        assert_eq!(escapar("Cemento $200 #3 *a* _b_"), "Cemento \\$200 \\#3 \\*a\\* \\_b\\_");
        assert_eq!(escapar("ver <ref> @ing // nota"), "ver \\<ref\\> \\@ing \\/\\/ nota");
        assert_eq!(escapar("1. uno\n- dos"), "1\\. uno \\\n\\- dos");
        assert_eq!(escapar("ñandú “ok”"), "ñandú “ok”");
        assert_eq!(cadena(r#"fotos\a"b.jpg"#), r#"fotos\\a\"b.jpg"#);
    }
}
