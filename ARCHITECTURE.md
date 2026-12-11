# Libro-obra — Arquitectura y diseño

## 1. Objetivo

Generar un "Libro de obra" (bitácora de construcción) a partir de datos estructurados y entregarlo en dos formas:

1. **PDF imprimible/oficial** (siempre).
2. **Visor web tipo libro** con animación de pasar página (opcional, sin servidor, sin internet, un solo archivo HTML autocontenido).

## 2. Modelo de datos (`obra.json`)

El JSON define el **orden exacto** de páginas mediante un array `contenido[]`. El usuario decide qué va antes y qué va después (portada, índice, entradas de bitácora, fotos, textos sueltos).

```json
{
  "config": {
    "titulo_portada": "Libro de Obra — Los Robles",
    "subtitulo_portada": "Bitácora de construcción",
    "imagen_portada": "fotos/portada.jpg",
    "incluir_indice": true,
    "incluir_flipbook": true,
    "autor": "Juan Pérez García",
    "fecha_emision": "2026-01-25"
  },
  "obra": {
    "nombre": "Construcción de Vivienda Unifamiliar — Los Robles",
    "ubicacion": "Calle de los Pinos 123, Barrio Los Robles",
    "propietario": "Juan Pérez García",
    "contratista": "Constructora Andes S.A.",
    "director_obra": "María López Rodríguez"
  },
  "entradas_bitacora": [
    {
      "fecha": "2026-01-05",
      "clima": "Soleado, 24°C",
      "personal_en_obra": 6,
      "trabajos_realizados": "Nivelado de terreno y cimiento de zapatas corridas.",
      "materiales": ["Cemento Portland", "Arena"],
      "incidencias": "Ninguna.",
      "observaciones": "Inicio de obra.",
      "firmado_por": "María López Rodríguez"
    }
  ],
  "contenido": [
    { "tipo": "portada" },
    { "tipo": "indice" },
    { "tipo": "entrada_bitacora", "ref": 0 },
    { "tipo": "foto", "archivo": "fotos/01-cimiento.jpg", "titulo": "Cimiento", "texto_informativo": "Zapatas corridas, hormigón f'c=200." },
    { "tipo": "foto", "archivo": "fotos/02-muros.jpg", "titulo": "Muros planta baja", "texto_informativo": "Bloque de 15 cm, mortero." },
    { "tipo": "entrada_bitacora", "ref": 1 },
    { "tipo": "texto_suelto", "titulo": "Resumen semanal", "cuerpo": "Avance según cronograma." },
    { "tipo": "foto", "archivo": "fotos/03-viguetas.jpg" }
  ]
}
```

### Campos principales

| Campo | Propósito |
|-------|-----------|
| `config.titulo_portada` / `subtitulo_portada` | Personalización visual de portada |
| `config.imagen_portada` | Ruta a imagen de fondo o logo de portada |
| `config.incluir_indice` | `true`/`false` — genera o salta el índice |
| `config.incluir_flipbook` | `true`/`false` — genera o no el visor HTML |
| `contenido[].tipo` | `portada`, `indice`, `entrada_bitacora`, `foto`, `texto_suelto` |
| `contenido[].ref` | Índice en `entradas_bitacora[]` (solo para `entrada_bitacora`) |
| `contenido[].archivo` | Ruta de imagen (solo para `foto`) |
| `contenido[].titulo` | Título opcional para foto o texto suelto |
| `contenido[].texto_informativo` / `cuerpo` | Texto opcional debajo de foto o cuerpo de texto suelto |

El orden de `contenido[]` define el orden de páginas en el PDF y en el flip-book.

## 3. Flujo de generación

```
obra.json  ──►  CLI Rust  ──►  Validación + orden de contenido
                                                │
                                                ▼
                                    ┌───────────────────┐
                                    │  Plantilla Typst  │──► libro-obra.pdf
                                    │  (portada, índice,│
                                    │  entradas, fotos) │
                                    └───────────────────┘
                                                │
                                                ▼
                                    Exportar páginas a PNG (150 PPI)
                                                │
                                                ▼
                                    ┌───────────────────┐
                                    │  Empaquetado HTML │
                                    │  - Si config.     │
                                    │    incluir_flipbook
                                    │    = true:        │
                                    │    libro.html con │
                                    │    page-flip      │
                                    │  - Si false:      │
                                    │    solo PDF       │
                                    └───────────────────┘
```

## 4. Estructura de carpetas

```
libro-obra/
├─ Cargo.toml
├─ Cargo.lock
├─ ARCHITECTURE.md
├─ README.md
├─ src/
│  ├─ main.rs          # Orquestación del flujo
│  ├─ cli.rs           # clap con flags (--no-indice, --no-flipbook, --ppi, etc.)
│  ├─ modelo.rs        # Estructuras serde + validación
│  ├─ typst.rs         # Genera .typ y llama a typst
│  ├─ render.rs        # Construye el bloque Typst por tipo de contenido
│  └─ empaquetar.rs    # libro.html con page-flip opcional (inline)
├─ plantillas/
│  ├─ libro.typ        # Plantilla base Typst
│  ├─ visor.html       # Plantilla HTML (flip-book o simple)
│  └─ page-flip.min.js # Vendored MIT (solo se usa si incluir_flipbook=true)
├─ ejemplo/
│  ├─ obra.json        # Datos de muestra completos
│  └─ fotos/           # Imágenes de ejemplo (portada.jpg, 01-*.jpg, ...)
└─ dist/               # Salida generada (no se commitea)
```

## 5. Componentes

### Portada visual
- Bloque dedicado en Typst: título grande, subtítulo, imagen opcional (`image()`), datos de la obra (propietario, contratista, director, ubicación), fecha de emisión.
- Si `config.imagen_portada` está definida, se inserta como imagen en la portada.
- Estilo sobrio, A4, legible e imprimible.

### Índice opcional
- Solo si `config.incluir_indice == true`.
- Página separada con listado automático de secciones (fecha de entrada_bitacora, título de foto, título de texto_suelto).
- Los folios se resuelven tras la compilación de Typst.

### Páginas de foto + texto informativo
- Cada bloque `{ "tipo": "foto", ... }` genera una página A4.
- Imagen centrada, escalada para caber en la página respetando márgenes.
- Debajo, opcionalmente: `titulo` en negrita y `texto_informativo` como párrafo.

### PDF
- Siempre se genera `libro-obra.pdf` a partir del `.typ`.
- Es el entregable oficial/imprimible.

### Flip-book (opcional)
- Solo si `config.incluir_flipbook == true`.
- Se exportan las mismas páginas PNG y se empaquetan en `libro.html` con page-flip embebido inline.
- Si es `false`, no se genera `libro.html` ni se invoca page-flip.
- `libro.html` es un solo archivo autocontenido (CSS inline, imágenes en base64, JS de page-flip inline). Se abre con doble clic en el navegador, sin servidor, sin internet, sin CDN.

## 6. CLI

```bash
libro-obra generar <obra.json> [opciones]

Opciones:
  -o, --salida <DIR>    Carpeta de salida (default: ./dist)
  --no-indice           Forzar sin índice (sobrescribe config)
  --no-flipbook         Forzar sin visor HTML (sobrescribe config)
  --ppi <N>             PPI para exportar imágenes (default: 150)
```

- Los flags `--no-indice` y `--no-flipbook` permiten anular el JSON sin editarlo.
- El JSON sigue siendo la fuente de verdad para el orden y contenido.

## 7. Sobre "arrastrar o elegir fotos"

Como es un CLI sin backend, el orden de fotos se define editando el array `contenido[]` en `obra.json` antes de ejecutar el CLI.

Una posible fase posterior es una herramienta web local (HTML/JS sin servidor) que permita subir fotos, reordenarlas por drag & drop y exportar un `obra.json` con el orden elegido. Ese JSON se pasa luego al CLI de Rust.

## 8. Tecnologías

- **Lenguaje:** Rust (edition 2021)
- **CLI:** clap (derive)
- **Serialización/validación:** serde + serde_json + thiserror
- **Maqueo y PDF:** Typst (invocado por CLI, binario `typst`)
- **Imágenes:** exportación PNG con `typst compile --format png --ppi 150`
- **Visor:** page-flip v2.0.7 (MIT, vendored localmente), `loadFromImages`
- **Empaquetado HTML:** imágenes embebidas en base64, CSS/JS inline

## 9. Prioridades

- Costo cero o casi cero.
- Resultado final se puede abrir sin servidor y sin internet.
- Rust como lenguaje principal.
- Errores claros si faltan campos obligatorios en el JSON.

## 10. Fase posterior (no implementar ahora)

- Integridad: hash SHA-256 encadenado por entrada (`sha2`), mostrado en pie de página.
- Backend opcional con Axum + SQLite para guardar entradas y generar libros bajo demanda.
- Interfaz web local con formulario para cargar entradas.
- Protección de acceso (contraseña o cifrado en cliente) para libros publicados.
- Herramienta de arrastrar y soltar para ordenar fotos y exportar `obra.json`.