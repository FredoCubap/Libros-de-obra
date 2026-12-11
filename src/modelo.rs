use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Obra {
    pub obra: DatosObra,
    pub entradas: Vec<Entrada>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatosObra {
    pub nombre: String,
    pub ubicacion: String,
    pub propietario: String,
    pub contratista: String,
    pub director_obra: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entrada {
    pub fecha: String,
    pub clima: String,
    pub personal_en_obra: u32,
    pub trabajos_realizados: String,
    pub materiales: Vec<String>,
    pub incidencias: String,
    pub observaciones: String,
    pub fotos: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub firmado_por: Option<String>,
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("JSON inválido: {0}")]
    JsonInvalido(#[from] serde_json::Error),

    #[error("Faltan campos obligatorios: {0}")]
    CamposFaltantes(String),

    #[error("No hay entradas en la obra")]
    SinEntradas,

    #[error("Error de E/S: {0}")]
    Io(#[from] std::io::Error),
}

impl Obra {
    pub fn validar(&self) -> Result<(), Error> {
        if self.entradas.is_empty() {
            return Err(Error::SinEntradas);
        }
        for (i, e) in self.entradas.iter().enumerate() {
            let mut faltantes = Vec::new();
            if e.fecha.trim().is_empty() {
                faltantes.push(format!("entradas[{i}].fecha"));
            }
            if e.trabajos_realizados.trim().is_empty() {
                faltantes.push(format!("entradas[{i}].trabajos_realizados"));
            }
            if !faltantes.is_empty() {
                return Err(Error::CamposFaltantes(faltantes.join(", ")));
            }
        }
        Ok(())
    }
}