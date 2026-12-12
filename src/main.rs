mod backend;
mod cli;
mod empaquetar;
mod modelo;
mod render;
mod typst;

use anyhow::{Context, Result};
use clap::Parser;
use std::fs;
use std::path::{Path, PathBuf};

fn main() -> Result<()> {
    let cli = cli::Cli::parse();

    match cli.comando {
        cli::Comando::Generar {
            archivo,
            salida,
            no_indice,
            no_flipbook,
            ppi,
        } => {
            generar(&archivo, &salida, no_indice, no_flipbook, ppi)?;
        }
        cli::Comando::Servir { puerto } => {
            iniciar_servidor(puerto)?;
        }
    }
    Ok(())
}

/// Lee un `obra.json`. Acepta el formato del MVP (y del formulario), con los datos
/// de la obra anidados en "obra"; el modelo 1.0.0 los tiene en el nivel superior.
fn leer_obra_json(json: &str) -> Result<modelo::Obra> {
    let mut valor: serde_json::Value = serde_json::from_str(json)
        .context("El archivo JSON no es válido")?;
    if let Some(serde_json::Value::Object(datos)) =
        valor.as_object_mut().and_then(|o| o.remove("obra"))
    {
        if let Some(raiz) = valor.as_object_mut() {
            raiz.extend(datos);
        }
    }
    serde_json::from_value(valor).context("El archivo JSON no es válido")
}

fn generar(
    entrada: &Path,
    salida: &Path,
    no_indice: bool,
    no_flipbook: bool,
    ppi: u32,
) -> Result<()> {
    // 1. Leer y validar JSON
    let json = fs::read_to_string(entrada)
        .with_context(|| format!("No se pudo leer {:?}", entrada))?;
    let mut obra = leer_obra_json(&json)?;
    obra.validar()?;

    // 2. Aplicar flags de sobrescritura sobre la configuración del JSON
    let incluir_indice = obra.config.incluir_indice && !no_indice;
    let incluir_flipbook = obra.config.incluir_flipbook && !no_flipbook;
    obra.config.incluir_indice = incluir_indice;
    obra.config.incluir_flipbook = incluir_flipbook;

    // 2b. Calcular hashes SHA-256 encadenados para las entradas de bitácora
    obra.calcular_hashes_encadenados();

    // 3. Crear carpetas de salida
    fs::create_dir_all(salida)?;
    let paginas_dir = salida.join("paginas");
    fs::create_dir_all(&paginas_dir)?;

    // 3b. Copiar imágenes referenciadas al directorio de salida para que typst las encuentre
    copiar_imagenes_referenciadas(entrada, salida, &obra)?;

    // 4. Generar plantilla .typ
    let plantilla_typ = Path::new("plantillas/libro.typ");
    let salida_typ = salida.join("libro.typ");
    typst::renderizar_typst(&obra, plantilla_typ, &salida_typ, incluir_indice)?;

    // 5. Compilar con typst (PDF + PNG por página)
    typst::compilar_typst(&salida_typ, salida, ppi)?;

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

    // 6. Generar libro.html autocontenido (si flip-book habilitado)
    if incluir_flipbook {
        let plantilla_html = Path::new("plantillas/visor.html");
        let html_plantilla = fs::read_to_string(plantilla_html)
            .with_context(|| format!("No se pudo leer {:?}", plantilla_html))?;
        let mut html = empaquetar::generar_visor_html(&html_plantilla, &paginas, &obra.nombre)?;

        // Vendorizar page-flip JS inline dentro de libro.html (un solo archivo, sin CDN)
        let page_flip_src = Path::new("plantillas/page-flip.min.js");
        if page_flip_src.exists() {
            let js = fs::read_to_string(page_flip_src)?;
            html = html.replace("<script src=\"page-flip.min.js\"></script>", &format!("<script>{js}</script>"));
        }
        fs::write(salida.join("libro.html"), &html)?;
    }

    println!("✅ Libro de obra generado en {:?}", salida);
    println!("   - libro-obra.pdf");
    println!("   - paginas/p-1.png .. p-{}.png", paginas.len());
    if incluir_flipbook {
        println!("   - libro.html (visor autocontenido)");
    }

    Ok(())
}

/// Inicia el servidor HTTP Axum con SQLite.
fn iniciar_servidor(puerto: u16) -> Result<()> {
    let db = backend::db::init_db("libros.db")?;
    let runtime = tokio::runtime::Runtime::new()?;
    runtime.block_on(backend::server::iniciar_servidor(db, puerto))
}

/// Copia las imágenes referenciadas en `config.imagen_portada` y `contenido[].archivo`
/// al directorio de salida (subcarpeta `fotos/`) para que typst pueda encontrarlas.
/// Las rutas se resuelven relativas al directorio del archivo obra.json.
fn copiar_imagenes_referenciadas(
    entrada: &Path,
    salida: &Path,
    obra: &modelo::Obra,
) -> Result<()> {
    let base_dir = entrada.parent().unwrap_or_else(|| Path::new("."));
    let mut imagenes: Vec<&Path> = Vec::new();

    if let Some(img) = &obra.config.imagen_portada {
        imagenes.push(Path::new(img));
    }

    for bloque in &obra.contenido {
        if let modelo::Contenido::Foto { archivo, .. } = bloque {
            imagenes.push(Path::new(archivo));
        }
    }

    let fotos_dir = salida.join("fotos");
    fs::create_dir_all(&fotos_dir)?;

    for img_rel in imagenes {
        let origen = base_dir.join(img_rel);
        let nombre_archivo = img_rel
            .file_name()
            .ok_or_else(|| anyhow::anyhow!("Ruta de imagen inválida: {:?}", img_rel))?;
        let destino = fotos_dir.join(nombre_archivo);

        if origen.exists() {
            fs::copy(&origen, &destino)
                .with_context(|| format!("No se pudo copiar {:?} a {:?}", origen, destino))?;
        } else {
            anyhow::bail!("Imagen no encontrada: {:?}", origen);
        }
    }

    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lee_el_obra_json_del_ejemplo_con_formato_anidado() {
        let obra = leer_obra_json(include_str!("../ejemplo/obra.json")).unwrap();
        assert_eq!(obra.nombre, "Construcción de Vivienda Unifamiliar — Los Robles");
        assert_eq!(obra.director_obra, "María López Rodríguez");
        assert_eq!(obra.estado, modelo::EstadoObra::Borrador);
        assert_eq!(obra.entradas_bitacora.len(), 4);
        assert!(obra.validar().is_ok());
    }
}
