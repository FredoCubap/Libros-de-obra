use anyhow::{Context, Result};
use std::path::Path;
use std::process::Command;

/// Genera el archivo .typ a partir de la plantilla y los datos de la obra.
/// Reemplaza marcadores {{obra.*}} y {{contenido_entradas}}.
pub fn renderizar_typst(
    obra: &crate::modelo::Obra,
    plantilla_path: &Path,
    salida_typ: &Path,
) -> Result<()> {
    let plantilla = std::fs::read_to_string(plantilla_path)
        .with_context(|| format!("No se pudo leer la plantilla {:?}", plantilla_path))?;

    let contenido_entradas = construir_contenido_entradas(obra);

    let resultado = plantilla
        .replace("{{obra.nombre}}", &obra.obra.nombre)
        .replace("{{obra.ubicacion}}", &obra.obra.ubicacion)
        .replace("{{obra.propietario}}", &obra.obra.propietario)
        .replace("{{obra.contratista}}", &obra.obra.contratista)
        .replace("{{obra.director_obra}}", &obra.obra.director_obra)
        .replace("{{contenido_entradas}}", &contenido_entradas);

    std::fs::write(salida_typ, &resultado)
        .with_context(|| format!("No se pudo escribir {:?}", salida_typ))?;

    Ok(())
}

/// Construye el bloque Typst de todas las entradas (texto plano, sin #for de Typst).
fn construir_contenido_entradas(obra: &crate::modelo::Obra) -> String {
    let mut salida = String::new();
    for (i, entrada) in obra.entradas.iter().enumerate() {
        if i > 0 {
            salida.push_str("#v(0.6cm)\n");
        }
        salida.push_str("== ");
        salida.push_str(&entrada.fecha);
        salida.push_str(" — ");
        salida.push_str(&entrada.clima);
        salida.push('\n');
        salida.push_str("*Personal en obra:* ");
        salida.push_str(&entrada.personal_en_obra.to_string());
        salida.push('\n');
        salida.push_str("*Trabajos realizados:* ");
        salida.push_str(&entrada.trabajos_realizados);
        salida.push('\n');
        if !entrada.materiales.is_empty() {
            salida.push_str("*Materiales:* ");
            salida.push_str(&entrada.materiales.join(", "));
            salida.push('\n');
        }
        if !entrada.incidencias.trim().is_empty() {
            salida.push_str("*Incidencias:* ");
            salida.push_str(&entrada.incidencias);
            salida.push('\n');
        }
        if !entrada.observaciones.trim().is_empty() {
            salida.push_str("*Observaciones:* ");
            salida.push_str(&entrada.observaciones);
            salida.push('\n');
        }
        if !entrada.fotos.is_empty() {
            salida.push_str("*Fotos:* ");
            salida.push_str(&entrada.fotos.join(", "));
            salida.push('\n');
        }
        if let Some(f) = &entrada.firmado_por {
            salida.push_str("*Firmado por:* ");
            salida.push_str(f);
            salida.push('\n');
        }
        salida.push_str("#line(length: 100%)\n");
    }
    salida
}

/// Compila el .typ a PDF y exporta cada página como PNG.
pub fn compilar_typst(
    archivo_typ: &Path,
    carpeta_salida: &Path,
    ppi: u32,
) -> Result<()> {
    // PDF principal: current_dir ya es carpeta_salida, así que usamos solo el nombre del archivo
    let typ_name = archivo_typ.file_name().unwrap().to_str().unwrap();
    let status = Command::new("typst")
        .args(["compile", typ_name, "libro-obra.pdf"])
        .current_dir(carpeta_salida)
        .status()
        .context("No se pudo ejecutar 'typst compile'. ¿Está el binario 'typst' instalado?")?;
    anyhow::ensure!(status.success(), "typst compile falló");

    // Exportar páginas individuales
    let status = Command::new("typst")
        .args([
            "compile",
            typ_name,
            "paginas/p-{p}.png",
            "--format",
            "png",
            "--ppi",
            &ppi.to_string(),
        ])
        .current_dir(carpeta_salida)
        .status()
        .context("No se pudo ejecutar 'typst compile' para exportar páginas")?;
    anyhow::ensure!(status.success(), "typst compile --format png falló");

    Ok(())
}