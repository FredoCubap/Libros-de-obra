use crate::modelo;

/// Construye el bloque Typst para todos los bloques de `contenido[]`,
/// respetando el orden definido por el usuario.
/// Cada bloque se separa con `#pagebreak()` para iniciar en página nueva.
/// Si `incluir_indice` es false, se saltan los bloques de tipo `Indice`.
pub fn construir_contenido_dinamico(obra: &modelo::Obra, incluir_indice: bool) -> String {
    let mut salida = String::new();
    let mut primero = true;

    for bloque in obra.contenido.iter() {
        // Saltar índice si no se incluye
        if matches!(bloque, modelo::Contenido::Indice) && !incluir_indice {
            continue;
        }

        if !primero {
            salida.push_str("#pagebreak()\n");
        }
        primero = false;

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
    let mut s = String::new();

    s.push_str("== ");
    s.push_str(&e.fecha);
    s.push_str(" — ");
    s.push_str(&e.clima);
    s.push('\n');

    s.push_str("*Personal en obra:* ");
    s.push_str(&e.personal_en_obra.to_string());
    s.push('\n');

    s.push_str("*Trabajos realizados:* ");
    s.push_str(&e.trabajos_realizados);
    s.push('\n');

    if !e.materiales.is_empty() {
        s.push_str("*Materiales:* ");
        s.push_str(&e.materiales.join(", "));
        s.push('\n');
    }

    if !e.incidencias.trim().is_empty() {
        s.push_str("*Incidencias:* ");
        s.push_str(&e.incidencias);
        s.push('\n');
    }

    if !e.observaciones.trim().is_empty() {
        s.push_str("*Observaciones:* ");
        s.push_str(&e.observaciones);
        s.push('\n');
    }

    if !e.fotos.is_empty() {
        s.push_str("*Fotos:* ");
        s.push_str(&e.fotos.join(", "));
        s.push('\n');
    }

    if let Some(f) = &e.firmado_por {
        s.push_str("*Firmado por:* ");
        s.push_str(f);
        s.push('\n');
    }

    if let Some(h) = &e.hash {
        s.push_str("*Hash SHA-256:* ");
        s.push_str(h);
        s.push('\n');
    }

    s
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

    s.push_str("*Obra:* ");
    s.push_str(&obra.obra.nombre);
    s.push('\n');
    s.push_str("*Ubicación:* ");
    s.push_str(&obra.obra.ubicacion);
    s.push('\n');
    s.push_str("*Propietario:* ");
    s.push_str(&obra.obra.propietario);
    s.push('\n');
    s.push_str("*Contratista:* ");
    s.push_str(&obra.obra.contratista);
    s.push('\n');
    s.push_str("*Director de obra:* ");
    s.push_str(&obra.obra.director_obra);
    s.push('\n');

    if let Some(fecha) = &obra.config.fecha_emision {
        s.push_str("*Fecha de emisión:* ");
        s.push_str(fecha);
        s.push('\n');
    }

    if let Some(autor) = &obra.config.autor {
        s.push_str("*Autor:* ");
        s.push_str(autor);
        s.push('\n');
    }

    s
}

/// Renderiza el índice opcional.
/// Los folios se resuelven con un marcador `{{folio:N}}` que el CLI reemplaza
/// tras la compilación de Typst (dos pasadas).
fn render_indice(obra: &modelo::Obra) -> String {
    let mut s = String::new();

    s.push_str("= Índice\n");
    s.push_str("#v(0.8cm)\n");

    for (i, bloque) in obra.contenido.iter().enumerate() {
        match bloque {
            modelo::Contenido::Portada => {
                s.push_str("• Portada — folio {{folio:");
                s.push_str(&(i + 1).to_string());
                s.push_str("}}\n");
            }
            modelo::Contenido::Indice => {
                s.push_str("• Índice — folio {{folio:");
                s.push_str(&(i + 1).to_string());
                s.push_str("}}\n");
            }
            modelo::Contenido::EntradaBitacora { r#ref } => {
                let entrada = &obra.entradas_bitacora[*r#ref];
                s.push_str("• ");
                s.push_str(&entrada.fecha);
                s.push_str(" — ");
                s.push_str(&entrada.clima);
                s.push_str(" — folio {{folio:");
                s.push_str(&(i + 1).to_string());
                s.push_str("}}\n");
            }
            modelo::Contenido::Foto { titulo, .. } => {
                s.push_str("• ");
                match titulo {
                    Some(t) => s.push_str(t),
                    None => s.push_str("Foto"),
                }
                s.push_str(" — folio {{folio:");
                s.push_str(&(i + 1).to_string());
                s.push_str("}}\n");
            }
            modelo::Contenido::TextoSuelto { titulo, .. } => {
                s.push_str("• ");
                match titulo {
                    Some(t) => s.push_str(t),
                    None => s.push_str("Texto"),
                }
                s.push_str(" — folio {{folio:");
                s.push_str(&(i + 1).to_string());
                s.push_str("}}\n");
            }
        }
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