# Libro-obra

> ⚠️ **Aviso importante:** Esta versión se distribuye bajo licencia MIT de forma temporal y el repositorio es público de forma temporal. Una vez finalizada la versión **1.0.0**, el proyecto pasará a ser **monetizado y privado**. Esta licencia y visibilidad son provisionales.

Generador de "Libro de obra" (bitácora de construcción) a partir de datos estructurados, con entrega en dos formas:

1. **PDF imprimible/oficial** (A4, sobrio, legible)
2. **Visor web tipo libro** con animación de pasar página (sin servidor, sin internet, un solo archivo HTML autocontenido)

## Características

- ✅ Generación de PDF oficial a partir de JSON estructurado
- ✅ Visor web tipo libro con animación de pasar página (page-flip)
- ✅ Portada personalizable (título, subtítulo, imagen, datos de la obra)
- ✅ Índice opcional con folios
- ✅ Páginas de foto con texto informativo
- ✅ Texto suelto entre entradas
- ✅ Hash SHA-256 encadenado por entrada (integridad)
- ✅ Pie de página con folio y hash
- ✅ Visor autocontenido (imágenes embebidas en base64, sin CDN)
- ✅ Backend opcional con Axum + SQLite para guardar entradas y generar libros bajo demanda
- ✅ Formulario web servido por el backend: obras, entradas, editor de páginas y flujo de aprobación
- ✅ API REST para gestionar obras, entradas y libros
- ✅ Tokens de acceso para descargar libros generados
- ✅ CLI en Rust con subcomandos `generar`, `servir` y `obra` (gestión de obras sin servidor)

## Estructura del proyecto

```
libro-obra/
├─ Cargo.toml
├─ Cargo.lock
├─ README.md
├─ LICENSE
├─ ARCHITECTURE.md
├─ ARCHITECTURE.md
├─ openspec/                 # Especificaciones OpenSpec (planificación)
│  └─ changes/
│     ├─ especificar-libro-obra/
│     ├─ fase-2-integridad-hash-backend/
│     ├─ interfaz-web-local-formulario-entradas/
│     └─ version-1-0-0-multiobrac-estados-editor-visual/
├─ src/
│  ├─ main.rs          # Orquestación y punto de entrada
│  ├─ cli.rs           # Definición de comandos CLAP
│  ├─ modelo.rs        # Estructuras serde + validación
│  ├─ typst.rs         # Generación de plantilla .typ y compilación
│  ├─ render.rs        # Renderizado dinámico por bloque de contenido
│  ├─ empaquetar.rs    # Empaquetado HTML autocontenido
│  └─ backend/
│     ├─ mod.rs        # Módulos del backend
│     ├─ db.rs         # Base de datos SQLite
│     ├─ server.rs     # Servidor Axum y rutas API
│     └─ generador.rs  # Generación de libros desde BD
├─ plantillas/
│  ├─ libro.typ        # Plantilla Typst base
│  ├─ visor.html       # Plantilla HTML del visor
│  └─ page-flip.min.js # page-flip v2.0.7 (MIT, vendored)
├─ ejemplo/
│  ├─ obra.json        # Datos de muestra completos
│  └─ fotos/           # Imágenes de ejemplo
├─ dist/               # Salida generada (no se commitea)
└─ .gitignore
```

## Instalación

### Requisitos previos

- [Rust](https://rustup.rs/) (edition 2021)
- [Typst](https://typst.app/) (binario `typst` para compilar PDF y exportar imágenes)

### Construir el proyecto

```bash
cd libro-obra
cargo build --release
```

## Uso

### Generar un libro desde un archivo JSON

```bash
cargo run -- generar ejemplo/obra.json --salida ./dist
```

Esto producirá en `./dist/`:
- `libro-obra.pdf` — PDF oficial imprimible
- `paginas/p-1.png .. p-N.png` — Imágenes por página (150 PPI)
- `libro.html` — Visor autocontenido (si está habilitado)

### Opciones del generador

| Opción | Descripción | Valor por defecto |
|--------|-------------|-------------------|
| `-o, --salida` | Carpeta de salida | `./dist` |
| `--no-indice` | Forzar sin índice (sobrescribe config) | — |
| `--no-flipbook` | Forzar sin visor HTML | — |
| `--ppi` | PPI para exportar imágenes | `150` |

### Servidor backend (opcional)

Iniciar el servidor HTTP para guardar entradas y generar libros bajo demanda:

```bash
cargo run -- servir --puerto 3000
```

Endpoints disponibles:
- `POST /api/v1/obras` — Crear obra
- `GET /api/v1/obras` — Listar obras
- `GET /api/v1/obras/{id}` — Detalle de obra
- `PUT /api/v1/obras/{id}` — Actualizar obra (si tenía PDF, vuelve a borrador)
- `DELETE /api/v1/obras/{id}` — Eliminar obra con sus entradas y registros
- `GET /api/v1/obras/{id}/contenido` — Orden de páginas del libro
- `PUT /api/v1/obras/{id}/contenido` — Guardar el orden de páginas
- `POST /api/v1/obras/{id}/entradas` — Agregar entrada de bitácora
- `GET /api/v1/obras/{id}/entradas` — Listar entradas
- `GET /api/v1/obras/{id}/entradas/{entrada_id}` — Detalle de una entrada
- `POST /api/v1/obras/{id}/pdf` — Generar PDF
- `POST /api/v1/obras/{id}/aprobar` — Aprobar PDF
- `POST /api/v1/obras/{id}/flipbook` — Generar flip-book (solo si aprobado)
- `GET /api/v1/obras/{id}/libro/{tipo}?token=...` — Descargar PDF o HTML (sin token, el más reciente)

Flujo de cada obra: `borrador` → `pdf_generado` → `aprobado` → `flipbook_creado`. Agregar una entrada, editar la obra o cambiar el orden de páginas la devuelve a `borrador`.

### Gestión de obras desde la terminal

Los subcomandos `obra` operan directo sobre la base (por defecto `libros.db`, otra con `--db`), con las mismas reglas que el servidor:

```bash
cargo run -- obra listar
cargo run -- obra crear --nombre "Obra 1"     # imprime el ID
cargo run -- obra pdf 1                       # genera el PDF en ./dist
cargo run -- obra aprobar 1
cargo run -- obra flipbook 1                  # solo si está aprobada
```

### Formulario web

Con el servidor corriendo, abrir `http://127.0.0.1:3000/` en el navegador. El formulario viene incrustado en el binario y habla con la API del mismo servidor (por eso no hace falta CORS). Permite:

- Elegir o crear una obra y editar sus datos y su portada.
- Agregar entradas de bitácora (las guardadas no se editan ni se borran: la bitácora encadena un hash por entrada).
- Ordenar las páginas del libro arrastrando (o con ↑ ↓), editar títulos y agregar textos sueltos.
- Generar el PDF, aprobarlo y crear el flip-book; cada paso se habilita según el estado de la obra y descarga el archivo.
- Importar un `obra.json` del formato anterior: crea la obra con sus entradas y su orden de páginas (las páginas de foto se omiten, el servidor no tiene esas imágenes).

### Verificación de punta a punta

```bash
bash tests/e2e.sh
```

Corre `cargo test` (incluido el test con typst), levanta el servidor en una carpeta temporal con su propia base (no toca `libros.db`), prueba todos los endpoints con `curl`, comprueba que dos obras no mezclan información y, si encuentra Chrome o Edge y `node`, recorre el formulario completo en modo headless (`tests/e2e-formulario.mjs`). Termina con código 0 si todo pasa.

## Modelo de datos

El archivo `obra.json` define el orden exacto de páginas mediante un array `contenido[]`:

```json
{
  "config": {
    "titulo_portada": "Libro de Obra",
    "subtitulo_portada": "Bitácora de construcción",
    "incluir_indice": true,
    "incluir_flipbook": true
  },
  "obra": {
    "nombre": "Construcción de Vivienda",
    "ubicacion": "Calle 123",
    "propietario": "Juan Pérez",
    "contratista": "Constructora S.A.",
    "director_obra": "María López"
  },
  "entradas_bitacora": [
    {
      "fecha": "2026-01-05",
      "clima": "Soleado",
      "personal_en_obra": 6,
      "trabajos_realizados": "Nivelado de terreno",
      "materiales": ["Cemento", "Arena"],
      "incidencias": "Ninguna",
      "observaciones": "Inicio de obra",
      "firmado_por": "María López"
    }
  ],
  "contenido": [
    { "tipo": "portada" },
    { "tipo": "indice" },
    { "tipo": "entrada_bitacora", "ref": 0 },
    { "tipo": "foto", "archivo": "fotos/01.jpg", "titulo": "Cimiento", "texto_informativo": "Zapatas corridas" }
  ]
}
```

## Tecnologías

- **Lenguaje:** Rust (edition 2021)
- **CLI:** clap (derive)
- **Serialización:** serde + serde_json
- **Errores:** thiserror + anyhow
- **Maqueto y PDF:** Typst (binario)
- **Visor:** page-flip v2.0.7 (MIT, vendored)
- **Backend:** Axum + Tokio + SQLite (rusqlite)
- **Hash:** sha2 + hex

## Prioridades

- Costo cero o casi cero
- Resultado final se puede abrir sin servidor y sin internet
- Rust como lenguaje principal
- Errores claros si faltan campos obligatorios en el JSON

## Licencia

Este proyecto está bajo la licencia MIT. Véase el archivo `LICENSE` para más detalles.

## Estructura de OpenSpec

El proyecto utiliza [OpenSpec](https://github.com/Fission-AI/OpenSpec) para la planificación de cambios. Las especificaciones se encuentran en `openspec/changes/`.

## Contribuir

Las contribuciones son bienvenidas. Por favor, abre un issue para discutir cambios importantes antes de enviar un pull request.

## Autor

Fredo — 2026