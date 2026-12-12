use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(name = "libro-obra", about = "Genera un Libro de obra (PDF + visor HTML)")]
pub struct Cli {
    #[command(subcommand)]
    pub comando: Comando,
}

#[derive(Debug, Parser)]
pub enum Comando {
    Generar {
        #[arg(value_name = "OBRA_JSON")]
        archivo: std::path::PathBuf,

        #[arg(short = 'o', long = "salida", default_value = "./dist")]
        salida: std::path::PathBuf,

        #[arg(long = "no-indice", help = "Forzar sin índice (sobrescribe config.incluir_indice)")]
        no_indice: bool,

        #[arg(
            long = "no-flipbook",
            help = "Forzar sin visor HTML (sobrescribe config.incluir_flipbook)"
        )]
        no_flipbook: bool,

        #[arg(
            short = 'p',
            long = "ppi",
            default_value = "150",
            help = "PPI para exportar imágenes de página"
        )]
        ppi: u32,
    },
    Servir {
        #[arg(short = 'p', long = "puerto", default_value = "3000")]
        puerto: u16,
    },
    /// Gestionar las obras guardadas en la base, sin servidor
    Obra {
        #[arg(long = "db", default_value = "libros.db", global = true, help = "Base SQLite a usar")]
        db: std::path::PathBuf,

        #[command(subcommand)]
        accion: AccionObra,
    },
}

#[derive(Debug, Subcommand)]
pub enum AccionObra {
    /// Lista las obras con su estado
    Listar,
    /// Crea una obra (nace en borrador) e imprime su ID
    Crear {
        #[arg(long)]
        nombre: String,
        #[arg(long, default_value = "")]
        ubicacion: String,
        #[arg(long, default_value = "")]
        propietario: String,
        #[arg(long, default_value = "")]
        contratista: String,
        #[arg(long = "director", default_value = "")]
        director_obra: String,
        #[arg(long, help = "Título de portada (por defecto: \"Libro de obra — <nombre>\")")]
        titulo: Option<String>,
    },
    /// Genera el PDF de la obra (pasa a pdf_generado)
    Pdf {
        id: i64,
        #[arg(long = "no-indice", help = "Sin índice (por defecto, el de la config de la obra)")]
        no_indice: bool,
        #[arg(short = 'p', long = "ppi", default_value = "150")]
        ppi: u32,
    },
    /// Aprueba el PDF de una obra en pdf_generado
    Aprobar { id: i64 },
    /// Genera el flip-book de una obra aprobada
    Flipbook { id: i64 },
}