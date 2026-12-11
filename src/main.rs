mod cli;
mod empaquetar;
mod modelo;
mod typst;

use anyhow::{Context, Result};
use clap::Parser;
use std::fs;
use std::path::{Path, PathBuf};

fn main() -> Result<()> {
    let cli = cli::Cli::parse();

    match cli.comando {
        cli::Comando::Generar { archivo, salida } => {
            generar(&archivo, &salida)?;
        }
    }
    Ok(())
}

fn generar(entrada: &Path, salida: &Path) -> Result<()> {
    // 1. Leer y validar JSON
    let json = fs::read_to_string(entrada)
        .with_context(|| format!("No se pudo leer {:?}", entrada))?;
    let obra: modelo::Obra = serde_json::from_str(&json)
        .context("El archivo JSON no es válido")?;
    obra.validar()?;

    // 2. Crear carpetas de salida
    fs::create_dir_all(salida)?;
    let paginas_dir = salida.join("paginas");
    fs::create_dir_all(&paginas_dir)?;

    // 3. Generar plantilla .typ
    let plantilla_typ = Path::new("plantillas/libro.typ");
    let salida_typ = salida.join("libro.typ");
    typst::renderizar_typst(&obra, plantilla_typ, &salida_typ)?;

    // 4. Compilar con typst (PDF + PNG por página)
    typst::compilar_typst(&salida_typ, salida, 150)?;

    // 5. Recopilar imágenes generadas (orden numérico)
    let mut paginas: Vec<PathBuf> = fs::read_dir(&paginas_dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("png"))
        .collect();
    paginas.sort();

    if paginas.is_empty() {
        anyhow::bail!("No se generaron imágenes de página. Revisa la salida de typst.");
    }

    // 6. Generar libro.html autocontenido
    let plantilla_html = Path::new("plantillas/visor.html");
    let html_plantilla = fs::read_to_string(plantilla_html)
        .with_context(|| format!("No se pudo leer {:?}", plantilla_html))?;
    let mut html = empaquetar::generar_visor_html(&html_plantilla, &paginas, &obra.obra.nombre)?;

    // 7. Vendorizar page-flip JS inline dentro de libro.html (un solo archivo, sin CDN)
    let page_flip_src = Path::new("plantillas/page-flip.min.js");
    if page_flip_src.exists() {
        let js = fs::read_to_string(page_flip_src)?;
        html = html.replace("<script src=\"page-flip.min.js\"></script>", &format!("<script>{js}</script>"));
    }
    fs::write(salida.join("libro.html"), &html)?;

    // 7. Vendorizar page-flip JS inline dentro de libro.html (un solo archivo, sin CDN)
    let page_flip_src = Path::new("plantillas/page-flip.min.js");
    if page_flip_src.exists() {
        let js = fs::read_to_string(page_flip_src)?;
        html = html.replace("<script src=\"page-flip.min.js\"></script>", &format!("<script>{js}</script>"));
        fs::write(salida.join("libro.html"), &html)?;
    } else {
        fs::write(salida.join("libro.html"), &html)?;
    }

    println!("✅ Libro de obra generado en {:?}", salida);
    println!("   - libro-obra.pdf");
    println!("   - paginas/p-1.png .. p-{}.png", paginas.len());
    println!("   - libro.html (visor autocontenido)");

    Ok(())
}