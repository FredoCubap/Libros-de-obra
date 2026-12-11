use clap::Parser;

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
}