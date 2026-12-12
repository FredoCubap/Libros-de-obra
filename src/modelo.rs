use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

/// Estado de una obra en el flujo de aprobación y generación
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum EstadoObra {
    Borrador,
    PdfGenerado,
    Aprobado,
    FlipbookCreado,
    Archivado,
}

impl Default for EstadoObra {
    fn default() -> Self {
        EstadoObra::Borrador
    }
}

impl std::fmt::Display for EstadoObra {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EstadoObra::Borrador => write!(f, "borrador"),
            EstadoObra::PdfGenerado => write!(f, "pdf_generado"),
            EstadoObra::Aprobado => write!(f, "aprobado"),
            EstadoObra::FlipbookCreado => write!(f, "flipbook_creado"),
            EstadoObra::Archivado => write!(f, "archivado"),
        }
    }
}

/// Configuración de una obra (portada, índice, flipbook, etc.)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigObra {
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

/// Una entrada de bitácora de construcción
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntradaBitacora {
    pub id: Option<i64>,
    #[serde(default)]
    pub obra_id: i64,
    pub orden: Option<i32>,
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

/// Un bloque del array `contenido[]`, que define el orden exacto de páginas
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

/// Un archivo generado (PDF, HTML, flipbook) asociado a una obra
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchivoGenerado {
    pub id: Option<i64>,
    pub obra_id: i64,
    pub tipo: TipoArchivo,
    pub ruta_archivo: String,
    pub token_acceso: String,
    pub generado_en: String,
}

/// Tipo de archivo generado
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum TipoArchivo {
    #[serde(rename = "pdf")]
    Pdf,
    #[serde(rename = "html")]
    Html,
    #[serde(rename = "flipbook")]
    Flipbook,
}

impl std::fmt::Display for TipoArchivo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TipoArchivo::Pdf => write!(f, "pdf"),
            TipoArchivo::Html => write!(f, "html"),
            TipoArchivo::Flipbook => write!(f, "flipbook"),
        }
    }
}

/// Datos generales de una obra
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Obra {
    pub id: Option<i64>,
    pub nombre: String,
    pub ubicacion: String,
    pub propietario: String,
    pub contratista: String,
    pub director_obra: String,
    #[serde(default)]
    pub estado: EstadoObra,
    #[serde(default)]
    pub fecha_creacion: String,
    pub config: ConfigObra,
    #[serde(default)]
    pub entradas_bitacora: Vec<EntradaBitacora>,
    #[serde(default)]
    pub contenido: Vec<Contenido>,
}

/// Representación de una entrada de bitácora sin el campo hash,
/// usada para calcular el hash de forma determinista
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

    #[error("Error de base de datos: {0}")]
    Db(#[from] rusqlite::Error),
}

impl Obra {
    /// Lee una obra desde JSON. Acepta también el formato del MVP (y del formulario),
    /// con los datos de la obra anidados en "obra"; el modelo 1.0.0 los tiene arriba.
    pub fn desde_json(mut valor: serde_json::Value) -> Result<Obra, serde_json::Error> {
        if let Some(serde_json::Value::Object(datos)) =
            valor.as_object_mut().and_then(|o| o.remove("obra"))
        {
            if let Some(raiz) = valor.as_object_mut() {
                raiz.extend(datos);
            }
        }
        serde_json::from_value(valor)
    }

    pub fn validar(&self) -> Result<(), Error> {
        if self.contenido.is_empty() {
            return Err(Error::ContenidoVacio);
        }

        for bloque in self.contenido.iter() {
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

    /// Calcula el hash SHA-256 encadenado para una entrada de bitácora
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
    /// y los asigna al campo `hash` de cada una
    pub fn calcular_hashes_encadenados(&mut self) {
        let mut hash_anterior = String::new();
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

    fn obra(entradas: Vec<EntradaBitacora>, contenido: Vec<Contenido>) -> Obra {
        Obra {
            id: None,
            nombre: "N".into(),
            ubicacion: "U".into(),
            propietario: "P".into(),
            contratista: "C".into(),
            director_obra: "D".into(),
            estado: EstadoObra::Borrador,
            fecha_creacion: String::new(),
            config: ConfigObra {
                titulo_portada: "T".into(),
                subtitulo_portada: "S".into(),
                imagen_portada: None,
                incluir_indice: false,
                incluir_flipbook: false,
                autor: None,
                fecha_emision: None,
            },
            entradas_bitacora: entradas,
            contenido,
        }
    }

    fn entrada(fecha: &str, trabajos: &str) -> EntradaBitacora {
        EntradaBitacora {
            id: None,
            obra_id: 0,
            orden: None,
            fecha: fecha.into(),
            clima: "Soleado".into(),
            personal_en_obra: 5,
            trabajos_realizados: trabajos.into(),
            materiales: vec!["Cemento".into()],
            incidencias: "Ninguna".into(),
            observaciones: "Obs".into(),
            fotos: vec![],
            firmado_por: None,
            hash: None,
        }
    }

    #[test]
    fn validar_contenido_vacio_falla() {
        assert!(matches!(obra(vec![], vec![]).validar(), Err(Error::ContenidoVacio)));
    }

    #[test]
    fn validar_ref_fuera_de_rango_falla() {
        let o = obra(vec![], vec![Contenido::EntradaBitacora { r#ref: 0 }]);
        assert!(matches!(o.validar(), Err(Error::RefFueraDeRango(0, 0))));
    }

    #[test]
    fn validar_obra_correcta_pasa() {
        let o = obra(
            vec![entrada("2026-01-05", "Trabajo")],
            vec![Contenido::Portada, Contenido::EntradaBitacora { r#ref: 0 }],
        );
        assert!(o.validar().is_ok());
    }

    #[test]
    fn validar_senala_la_posicion_de_la_entrada_incompleta() {
        let o = obra(
            vec![entrada("2026-01-05", "T1"), entrada("2026-01-06", "T2"), entrada("", "T3")],
            vec![Contenido::Portada],
        );
        match o.validar() {
            Err(Error::CamposFaltantes(m)) => assert_eq!(m, "entradas_bitacora[2].fecha"),
            otro => panic!("se esperaba CamposFaltantes, vino {otro:?}"),
        }
    }

    #[test]
    fn calcular_hash_encadenado_es_determinista() {
        let e = entrada("2026-01-05", "Trabajo");
        let h1 = Obra::calcular_hash_encadenado("", &e);
        assert_eq!(h1, Obra::calcular_hash_encadenado("", &e));
        assert_eq!(h1.len(), 64); // SHA-256 = 32 bytes = 64 caracteres hex
    }

    #[test]
    fn calcular_hashes_encadenados_asigna_hash_a_todas_las_entradas() {
        let mut o = obra(
            vec![entrada("2026-01-05", "Trabajo 1"), entrada("2026-01-07", "Trabajo 2")],
            vec![Contenido::Portada],
        );
        o.calcular_hashes_encadenados();
        assert!(o.entradas_bitacora[0].hash.is_some());
        assert!(o.entradas_bitacora[1].hash.is_some());
        assert_ne!(o.entradas_bitacora[0].hash, o.entradas_bitacora[1].hash);
    }

    #[test]
    fn estado_se_serializa_en_snake_case() {
        assert_eq!(serde_json::to_string(&EstadoObra::PdfGenerado).unwrap(), "\"pdf_generado\"");
        assert_eq!(EstadoObra::PdfGenerado.to_string(), "pdf_generado");
    }
}
