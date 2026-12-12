use anyhow::{Context, Result};
use std::path::Path;
use std::process::Command;

use crate::render::escapar;

/// Genera el archivo .typ a partir de la plantilla y los datos de la obra.
/// Reemplaza marcadores {{obra.*}}, {{contenido_dinamico}} y {{hash_primera_entrada}}.
pub fn renderizar_typst(
    obra: &crate::modelo::Obra,
    plantilla_path: &Path,
    salida_typ: &Path,
    incluir_indice: bool,
) -> Result<()> {
    let plantilla = std::fs::read_to_string(plantilla_path)
        .with_context(|| format!("No se pudo leer la plantilla {:?}", plantilla_path))?;

    let contenido_dinamico = construir_contenido_dinamico(obra, incluir_indice);

    // Hash de la primera entrada de bitácora: versión corta (8 chars) para el
    // pie de página, versión completa solo en la página de verificación final.
    let hash_completo = obra
        .entradas_bitacora
        .first()
        .and_then(|e| e.hash.as_deref())
        .unwrap_or("—");
    let hash_corto = if hash_completo.len() > 8 {
        &hash_completo[..8]
    } else {
        hash_completo
    };

    let resultado = plantilla
        .replace("{{obra.nombre}}", &escapar(&obra.nombre))
        .replace("{{obra.ubicacion}}", &escapar(&obra.ubicacion))
        .replace("{{obra.propietario}}", &escapar(&obra.propietario))
        .replace("{{obra.contratista}}", &escapar(&obra.contratista))
        .replace("{{obra.director_obra}}", &escapar(&obra.director_obra))
        .replace("{{contenido_dinamico}}", &contenido_dinamico)
        .replace("{{hash_corto}}", hash_corto);

    std::fs::write(salida_typ, &resultado)
        .with_context(|| format!("No se pudo escribir {:?}", salida_typ))?;

    Ok(())
}

/// Construye el bloque Typst de los bloques de contenido usando render.rs.
fn construir_contenido_dinamico(obra: &crate::modelo::Obra, incluir_indice: bool) -> String {
    crate::render::construir_contenido_dinamico(obra, incluir_indice)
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