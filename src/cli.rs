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
    },
}