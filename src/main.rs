mod backend;
mod cli;
mod empaquetar;
mod modelo;
mod render;
mod typst;

use anyhow::{Context, Result};
use clap::Parser;
use std::fs;
use std::path::Path;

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
        cli::Comando::Obra { db, accion } => {
            gestionar_obra(&db, accion)?;
        }
    }
    Ok(())
}

/// Lee un `obra.json` (acepta el formato anidado del MVP, ver `Obra::desde_json`).
fn leer_obra_json(json: &str) -> Result<modelo::Obra> {
    let valor: serde_json::Value = serde_json::from_str(json)
        .context("El archivo JSON no es válido")?;
    modelo::Obra::desde_json(valor).context("El archivo JSON no es válido")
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
    // Borrar páginas de una corrida anterior: si el libro ahora es más corto,
    // las sobrantes se colaban en el visor.
    for vieja in empaquetar::listar_paginas(&paginas_dir)? {
        fs::remove_file(vieja)?;
    }

    // 3b. Copiar imágenes referenciadas al directorio de salida para que typst las encuentre
    copiar_imagenes_referenciadas(entrada, salida, &obra, incluir_flipbook)?;

    // 4. Generar plantilla .typ
    let plantilla_typ = Path::new("plantillas/libro.typ");
    let salida_typ = salida.join("libro.typ");
    typst::renderizar_typst(&obra, plantilla_typ, &salida_typ, incluir_indice)?;

    // 5. Compilar con typst (PDF + PNG por página)
    typst::compilar_typst(&salida_typ, salida, ppi)?;

    // 5. Recopilar imágenes generadas (orden numérico)
    let paginas = empaquetar::listar_paginas(&paginas_dir)?;

    if paginas.is_empty() {
        anyhow::bail!("No se generaron imágenes de página. Revisa la salida de typst.");
    }

    // 6. Generar libro.html autocontenido (si flip-book habilitado)
    if incluir_flipbook {
        let html = empaquetar::visor_autocontenido(&paginas, &obra, &salida.join("fotos"))?;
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

/// Subcomandos `obra ...`: operan sobre la base directamente, con las mismas
/// reglas del flujo que el servidor (backend::generador).
fn gestionar_obra(ruta_db: &Path, accion: cli::AccionObra) -> Result<()> {
    use backend::generador as flujo;
    let db = backend::db::init_db(ruta_db)?;
    match accion {
        cli::AccionObra::Listar => {
            let obras = backend::db::listar_obras(&db.lock().unwrap())?;
            if obras.is_empty() {
                println!("No hay obras en {:?}.", ruta_db);
                return Ok(());
            }
            println!("{:<5} {:<16} {:<11} NOMBRE", "ID", "ESTADO", "CREADA");
            for o in obras {
                let creada = o.fecha_creacion.get(..10).unwrap_or(&o.fecha_creacion);
                println!("{:<5} {:<16} {:<11} {}", o.id.unwrap_or_default(), o.estado.to_string(), creada, o.nombre);
            }
        }
        cli::AccionObra::Crear { nombre, ubicacion, propietario, contratista, director_obra, titulo } => {
            let obra = modelo::Obra {
                id: None,
                config: modelo::ConfigObra {
                    titulo_portada: titulo.unwrap_or_else(|| format!("Libro de obra — {nombre}")),
                    subtitulo_portada: "Bitácora de construcción".into(),
                    imagen_portada: None,
                    incluir_indice: true,
                    incluir_flipbook: true,
                    autor: None,
                    fecha_emision: None,
                },
                nombre,
                ubicacion,
                propietario,
                contratista,
                director_obra,
                estado: modelo::EstadoObra::Borrador,
                fecha_creacion: String::new(),
                entradas_bitacora: vec![],
                contenido: vec![],
            };
            // Solo el ID en stdout, para usarlo en scripts.
            println!("{}", backend::db::crear_obra(&db.lock().unwrap(), &obra)?);
        }
        cli::AccionObra::Pdf { id, no_indice, ppi } => {
            let r = flujo::generar_pdf(&db, id, no_indice.then_some(false), ppi)?;
            println!("✅ PDF generado: {} (obra {id}: pdf_generado)", r.ruta_pdf);
        }
        cli::AccionObra::Aprobar { id } => {
            flujo::aprobar(&db, id)?;
            println!("✅ Obra {id} aprobada");
        }
        cli::AccionObra::Flipbook { id } => {
            let r = flujo::crear_flipbook(&db, id)?;
            println!("✅ Flip-book generado: {} (obra {id}: flipbook_creado)", r.ruta_html.unwrap_or_default());
        }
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
/// Todas las rutas, incluidas las fotos de entradas, se resuelven relativas al JSON.
fn copiar_imagenes_referenciadas(
    entrada: &Path,
    salida: &Path,
    obra: &modelo::Obra,
    incluir_flipbook: bool,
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
    if incluir_flipbook {
        for entrada in &obra.entradas_bitacora {
            imagenes.extend(entrada.fotos.iter().map(|archivo| Path::new(archivo)));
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
