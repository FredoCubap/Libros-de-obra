# Reglas del proyecto `libro-obra`

Este archivo rige cómo cualquier modelo/agente debe trabajar en este repositorio. Es de lectura obligatoria antes de tocar código.

## 1. Reglas de git (obligatorias)

### 1.1 Commit local solo tras consenso
Antes de cada `git commit`, el agente debe:
1. Explicar qué archivos van a incluirse y por qué.
2. Indicar a qué grupo de tasks pertenece (ver `openspec/changes/especificar-libro-obra/tasks.md`).
3. Obtener el OK explícito del usuario.

No commitear sin autorización previa.

### 1.2 División de commits
Un commit por grupo de tasks, no mezclar funcionalidades distintas:

| Commit | Grupo | Qué incluye |
|--------|-------|-------------|
| `feat(modelo)` | 1 | `src/modelo.rs`: `Config`, `Contenido` (enum), `EntradaBitacora`, `BloqueFoto`, `BloqueTextoSuelto`, validación |
| `feat(cli)` | 2 | `src/cli.rs`: flags `--no-indice`, `--no-flipbook`, `--ppi` |
| `feat(render-typst)` | 3 | `src/render.rs` + `src/typst.rs`: renderizado dinámico por bloque |
| `feat(plantilla-typst)` | 4 | `plantillas/libro.typ`: encabezado, pie de página, marcador `{{contenido_dinamico}}` |
| `feat(empaquetado)` | 5 | `src/empaquetar.rs` + `src/main.rs`: `libro.html` condicional |
| `feat(ejemplo)` | 6 | `ejemplo/obra.json` nuevo modelo + `ejemplo/fotos/` |
| `test(e2e)` | 7 | Verificación end-to-end |

### 1.3 Mensajes de commit
- En **español**.
- Estilo convencional: `feat(alcance): descripción corta`, `fix(...)`, `docs(...)`, `refactor(...)`.
- Ejemplo: `feat(modelo): agregar Config, Contenido y validación de entradas_bitacora`.

### 1.4 Qué NO se commitea
Ya está en `.gitignore`:
- `target/` (build de Rust)
- `Cargo.lock`
- `dist/` (salida generada)
- `*.typ`, `*.pdf` (artefactos generados por typst)

### 1.5 Verificación antes de commitear
Cada commit va acompañado de:
- `cargo build` limpio.
- `cargo test` (tests de `modelo.rs` pasando).
- `cargo run -- generar ejemplo/obra.json --salida ./dist` ejecutándose sin errores (o la prueba correspondiente del grupo).

## 2. Flujo OpenSpecs

Este proyecto usa OpenSpecs (v2.0.0, `@fission-ai/openspec`). El cambio actual es `especificar-libro-obra` con artifacts en `openspec/changes/especificar-libro-obra/`:

- `proposal.md` — por qué y qué cambios
- `specs/*/spec.md` — requisitos y escenarios (5 capabilities)
- `design.md` — decisiones técnicas
- `tasks.md` — checklist de implementación por grupos

Antes de implementar, validar que el cambio esté en `isPlanningComplete: true` (`openspec status --change especificar-libro-obra`).

## 3. Tecnologías

| Capa | Herramienta |
|------|-------------|
| Lenguaje | Rust (edition 2021) |
| CLI | clap (derive) |
| Serialización | serde + serde_json |
| Errores | thiserror + anyhow |
| Tests | `cargo test` (unit tests en `src/modelo.rs`) |
| Maquetado/PDF | Typst (binario `typst`, invocado por CLI) |
| Visor HTML | page-flip v2.0.7 (MIT, vendored en `plantillas/page-flip.min.js`) |
| Empaquetado HTML | imágenes en base64, CSS/JS inline (un solo archivo, sin CDN) |

## 4. Comandos útiles

```bash
# Construir
cargo build

# Tests
cargo test

# Generar libro (MVP)
cargo run -- generar ejemplo/obra.json --salida ./dist

# Con flags
cargo run -- generar ejemplo/obra.json --salida ./dist --no-indice --no-flipbook --ppi 150

# Ver ayuda
cargo run -- --help
```

## 5. Estructura del repo

```
libro-obra/
├─ Cargo.toml
├─ Cargo.lock
├─ AGENTS.md          ← este archivo
├─ ARCHITECTURE.md    ← diseño detallado
├─ openspec/          ← artifacts OpenSpec (no editar a mano)
│  └─ changes/especificar-libro-obra/
├─ src/
│  ├─ main.rs         # orquestación
│  ├─ cli.rs          # clap + flags
│  ├─ modelo.rs       # structs serde + validación + tests
│  ├─ render.rs       # renderizado Typst por bloque de contenido
│  ├─ typst.rs        # invoca typst compile
│  └─ empaquetar.rs   # libro.html autocontenido
├─ plantillas/
│  ├─ libro.typ       # plantilla Typst base
│  ├─ visor.html      # plantilla HTML del visor
│  └─ page-flip.min.js # page-flip v2.0.7 (MIT, vendored)
├─ ejemplo/
│  ├─ obra.json       # datos de muestra (nuevo modelo)
│  └─ fotos/          # imágenes de ejemplo
└─ dist/              # salida generada (no se commitea)
```

## 6. Prioridades del proyecto

- Costo cero o casi cero.
- Resultado final se puede abrir sin servidor y sin internet.
- Rust como lenguaje principal.
- Errores claros si faltan campos obligatorios en el JSON.
- Un solo archivo `libro.html` autocontenido (doble clic en el navegador).
