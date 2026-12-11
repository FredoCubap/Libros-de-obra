use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

/// Datos generales de la obra (portada, encabezado, pie de página).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Obra {
    pub config: Config,
    pub obra: DatosObra,
    pub entradas_bitacora: Vec<EntradaBitacora>,
    pub contenido: Vec<Contenido>,
}

/// Configuración general del libro de obra.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub titulo_portada: String,
    pub subtitulo_portada: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub imagen_portada: Option<String>,
    pub incluir_indice: bool,
    pub incluir_flipbook: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub autor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fecha_emision: Option<String>,
}

/// Datos identificativos de la obra (nombre, ubicación, responsables).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatosObra {
    pub nombre: String,
    pub ubicacion: String,
    pub propietario: String,
    pub contratista: String,
    pub director_obra: String,
}

/// Una entrada de bitácora de construcción.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntradaBitacora {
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
}

/// Representación de una entrada de bitácora sin el campo hash,
/// usada para calcular el hash de forma determinista.
#[derive(Debug, Clone, Serialize)]
struct EntradaBitacoraParaHash<'a> {
    fecha: &'a str,
    clima: &'a str,
    personal_en_obra: &'a u32,
    trabajos_realizados: &'a str,
    materiales: &'a Vec<String>,
    incidencias: &'a str,
    observaciones: &'a str,
    fotos: &'a Vec<String>,
    firmado_por: &'a Option<String>,
}

/// Un bloque del array `contenido[]`, que define el orden exacto de páginas.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "tipo", content = "datos")]
pub enum Contenido {
    #[serde(rename = "portada")]
    Portada,
    #[serde(rename = "indice")]
    Indice,
    #[serde(rename = "entrada_bitacora")]
    EntradaBitacora { r#ref: usize },
    #[serde(rename = "foto")]
    Foto {
        archivo: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        titulo: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        texto_informativo: Option<String>,
    },
    #[serde(rename = "texto_suelto")]
    TextoSuelto {
        #[serde(skip_serializing_if = "Option::is_none")]
        titulo: Option<String>,
        cuerpo: String,
    },
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("JSON inválido: {0}")]
    JsonInvalido(#[from] serde_json::Error),

    #[error("Faltan campos obligatorios: {0}")]
    CamposFaltantes(String),

    #[error("No hay bloques de contenido definidos")]
    ContenidoVacio,

    #[error("Tipo de contenido desconocido: {0}")]
    TipoContenidoInvalido(String),

    #[error("Referencia de entrada_bitacora fuera de rango: {0} (máximo {1})")]
    RefFueraDeRango(usize, usize),

    #[error("Error de E/S: {0}")]
    Io(#[from] std::io::Error),
}

impl Obra {
    pub fn validar(&self) -> Result<(), Error> {
        if self.contenido.is_empty() {
            return Err(Error::ContenidoVacio);
        }

        for (_i, bloque) in self.contenido.iter().enumerate() {
            if let Contenido::EntradaBitacora { r#ref: idx } = bloque {
                if *idx >= self.entradas_bitacora.len() {
                    return Err(Error::RefFueraDeRango(
                        *idx,
                        self.entradas_bitacora.len(),
                    ));
                }
            }
        }

        for (i, e) in self.entradas_bitacora.iter().enumerate() {
            let mut faltantes = Vec::new();
            if e.fecha.trim().is_empty() {
                faltantes.push(format!("entradas_bitacora[{i}].fecha"));
            }
            if e.trabajos_realizados.trim().is_empty() {
                faltantes.push(format!("entradas_bitacora[{i}].trabajos_realizados"));
            }
            if !faltantes.is_empty() {
                return Err(Error::CamposFaltantes(faltantes.join(", ")));
            }
        }

        Ok(())
    }

    /// Calcula el hash SHA-256 encadenado para una entrada de bitácora.
    /// El hash se genera sobre: hash_anterior + serialización_JSON_de_la_entrada.
    pub fn calcular_hash_encadenado(hash_anterior: &str, entrada: &EntradaBitacora) -> String {
        let entrada_sin_hash = EntradaBitacoraParaHash {
            fecha: &entrada.fecha,
            clima: &entrada.clima,
            personal_en_obra: &entrada.personal_en_obra,
            trabajos_realizados: &entrada.trabajos_realizados,
            materiales: &entrada.materiales,
            incidencias: &entrada.incidencias,
            observaciones: &entrada.observaciones,
            fotos: &entrada.fotos,
            firmado_por: &entrada.firmado_por,
        };
        let serializado = serde_json::to_string(&entrada_sin_hash).unwrap_or_default();

        let mut hasher = Sha256::new();
        hasher.update(hash_anterior.as_bytes());
        hasher.update(serializado.as_bytes());
        let resultado = hasher.finalize();
        hex::encode(resultado)
    }

    /// Calcula los hashes encadenados para todas las entradas de bitácora
    /// y los asigna al campo `hash` de cada una.
    pub fn calcular_hashes_encadenados(&mut self) {
        let mut hash_anterior = String::new(); // "genesis" vacío para la primera entrada
        for entrada in self.entradas_bitacora.iter_mut() {
            let hash = Self::calcular_hash_encadenado(&hash_anterior, entrada);
            entrada.hash = Some(hash.clone());
            hash_anterior = hash;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validar_contenido_vacio_falla() {
        let obra = Obra {
            config: Config {
                titulo_portada: "T".into(),
                subtitulo_portada: "S".into(),
                imagen_portada: None,
                incluir_indice: false,
                incluir_flipbook: false,
                autor: None,
                fecha_emision: None,
            },
            obra: DatosObra {
                nombre: "N".into(),
                ubicacion: "U".into(),
                propietario: "P".into(),
                contratista: "C".into(),
                director_obra: "D".into(),
            },
            entradas_bitacora: vec![],
            contenido: vec![],
        };
        assert!(matches!(
            obra.validar(),
            Err(Error::ContenidoVacio)
        ));
    }

    #[test]
    fn validar_ref_fuera_de_rango_falla() {
        let obra = Obra {
            config: Config {
                titulo_portada: "T".into(),
                subtitulo_portada: "S".into(),
                imagen_portada: None,
                incluir_indice: false,
                incluir_flipbook: false,
                autor: None,
                fecha_emision: None,
            },
            obra: DatosObra {
                nombre: "N".into(),
                ubicacion: "U".into(),
                propietario: "P".into(),
                contratista: "C".into(),
                director_obra: "D".into(),
            },
            entradas_bitacora: vec![],
            contenido: vec![Contenido::EntradaBitacora { r#ref: 0 }],
        };
        assert!(matches!(
            obra.validar(),
            Err(Error::RefFueraDeRango(0, 0))
        ));
    }

    #[test]
    fn validar_obra_correcta_pasa() {
        let obra = Obra {
            config: Config {
                titulo_portada: "T".into(),
                subtitulo_portada: "S".into(),
                imagen_portada: None,
                incluir_indice: false,
                incluir_flipbook: false,
                autor: None,
                fecha_emision: None,
            },
            obra: DatosObra {
                nombre: "N".into(),
                ubicacion: "U".into(),
                propietario: "P".into(),
                contratista: "C".into(),
                director_obra: "D".into(),
            },
            entradas_bitacora: vec![EntradaBitacora {
                fecha: "2026-01-05".into(),
                clima: "Soleado".into(),
                personal_en_obra: 5,
                trabajos_realizados: "Trabajo".into(),
                materiales: vec![],
                incidencias: "Ninguna".into(),
                observaciones: "Obs".into(),
                fotos: vec![],
                firmado_por: None,
                hash: None,
            }],
            contenido: vec![
                Contenido::Portada,
                Contenido::EntradaBitacora { r#ref: 0 },
            ],
        };
        assert!(obra.validar().is_ok());
    }

    #[test]
    fn calcular_hash_encadenado_es_determinista() {
        let entrada = EntradaBitacora {
            fecha: "2026-01-05".into(),
            clima: "Soleado".into(),
            personal_en_obra: 5,
            trabajos_realizados: "Trabajo".into(),
            materiales: vec!["Cemento".into()],
            incidencias: "Ninguna".into(),
            observaciones: "Obs".into(),
            fotos: vec![],
            firmado_por: None,
            hash: None,
        };
        let h1 = Obra::calcular_hash_encadenado("", &entrada);
        let h2 = Obra::calcular_hash_encadenado("", &entrada);
        assert_eq!(h1, h2);
        assert_eq!(h1.len(), 64); // SHA-256 produce 32 bytes = 64 caracteres hex
    }

    #[test]
    fn calcular_hashes_encadenados_asigna_hash_a_todas_las_entradas() {
        let mut obra = Obra {
            config: Config {
                titulo_portada: "T".into(),
                subtitulo_portada: "S".into(),
                imagen_portada: None,
                incluir_indice: false,
                incluir_flipbook: false,
                autor: None,
                fecha_emision: None,
            },
            obra: DatosObra {
                nombre: "N".into(),
                ubicacion: "U".into(),
                propietario: "P".into(),
                contratista: "C".into(),
                director_obra: "D".into(),
            },
            entradas_bitacora: vec![
                EntradaBitacora {
                    fecha: "2026-01-05".into(),
                    clima: "Soleado".into(),
                    personal_en_obra: 5,
                    trabajos_realizados: "Trabajo 1".into(),
                    materiales: vec![],
                    incidencias: "Ninguna".into(),
                    observaciones: "Obs".into(),
                    fotos: vec![],
                    firmado_por: None,
                    hash: None,
                },
                EntradaBitacora {
                    fecha: "2026-01-07".into(),
                    clima: "Nublado".into(),
                    personal_en_obra: 8,
                    trabajos_realizados: "Trabajo 2".into(),
                    materiales: vec![],
                    incidencias: "Ninguna".into(),
                    observaciones: "Obs".into(),
                    fotos: vec![],
                    firmado_por: None,
                    hash: None,
                },
            ],
            contenido: vec![
                Contenido::Portada,
                Contenido::EntradaBitacora { r#ref: 0 },
                Contenido::EntradaBitacora { r#ref: 1 },
            ],
        };

        obra.calcular_hashes_encadenados();

        assert!(obra.entradas_bitacora[0].hash.is_some());
        assert!(obra.entradas_bitacora[1].hash.is_some());
        assert_ne!(
            obra.entradas_bitacora[0].hash,
            obra.entradas_bitacora[1].hash
        );
    }
}