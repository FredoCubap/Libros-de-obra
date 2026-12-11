use anyhow::{Context, Result};
use std::path::Path;
use std::process::Command;

/// Genera el archivo .typ a partir de la plantilla y los datos de la obra.
/// Reemplaza marcadores {{obra.*}} y {{contenido_dinamico}}.
pub fn renderizar_typst(
    obra: &crate::modelo::Obra,
    plantilla_path: &Path,
    salida_typ: &Path,
) -> Result<()> {
    let plantilla = std::fs::read_to_string(plantilla_path)
        .with_context(|| format!("No se pudo leer la plantilla {:?}", plantilla_path))?;

    let contenido_dinamico = construir_contenido_dinamico(obra);

    let resultado = plantilla
        .replace("{{obra.nombre}}", &obra.obra.nombre)
        .replace("{{obra.ubicacion}}", &obra.obra.ubicacion)
        .replace("{{obra.propietario}}", &obra.obra.propietario)
        .replace("{{obra.contratista}}", &obra.obra.contratista)
        .replace("{{obra.director_obra}}", &obra.obra.director_obra)
        .replace("{{contenido_dinamico}}", &contenido_dinamico);

    std::fs::write(salida_typ, &resultado)
        .with_context(|| format!("No se pudo escribir {:?}", salida_typ))?;

    Ok(())
}

/// Construye el bloque Typst de los bloques de contenido (placeholder, se completa en Grupo 3).
fn construir_contenido_dinamico(obra: &crate::modelo::Obra) -> String {
    let mut salida = String::new();
    salida.push_str("# TODO: Renderizado dinámico por bloque de contenido (Grupo 3)\n");
    salida.push_str(&format!(
        "# Bloques definidos: {}\n",
        obra.contenido.len()
    ));
    for (i, bloque) in obra.contenido.iter().enumerate() {
        salida.push_str(&format!("# {}. {:?}\n", i + 1, bloque));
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