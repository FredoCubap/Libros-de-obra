#!/usr/bin/env bash
# Verificación de punta a punta de la versión 1.0.0 (grupo 7 de tasks.md):
#   7.1 cargo test (incluido el test que usa typst)
#   7.2 todos los endpoints con curl, con el código de estado esperado
#   7.3 el formulario en Chrome/Edge headless (si hay navegador y node)
#   7.4 dos obras no mezclan información (API y PDF generado)
# El servidor corre en una carpeta temporal con su propia base: nunca toca libros.db.
# Uso, desde la raíz del repo:  bash tests/e2e.sh
set -u
cd "$(dirname "$0")/.."
REPO=$(pwd)
PUERTO=${PUERTO:-3917}
PUERTO_CHROME=${PUERTO_CHROME:-9333}
URL=http://127.0.0.1:$PUERTO
API=$URL/api/v1
TMP=$(mktemp -d)
FALLAS=0
PIDS=()

limpiar() {
  for p in "${PIDS[@]}"; do kill "$p" 2>/dev/null; done
  wait 2>/dev/null
  rm -rf "$TMP"
}
trap limpiar EXIT

ok()  { echo "  ✔ $1"; }
mal() { echo "  ✘ $1"; FALLAS=$((FALLAS + 1)); }
comprobar() { if eval "$2"; then ok "$1"; else mal "$1"; fi; }

# pedir <código esperado> <método> <ruta> [json]: deja la respuesta en $CUERPO
pedir() {
  local esperado=$1 metodo=$2 ruta=$3 datos=${4:-}
  local args=(-s -o "$TMP/cuerpo" -w '%{http_code}' -X "$metodo" "$API$ruta")
  [ -n "$datos" ] && args+=(-H 'content-type: application/json' -d "$datos")
  local codigo
  codigo=$(curl "${args[@]}")
  CUERPO=$(tr -d '\0' <"$TMP/cuerpo")
  if [ "$codigo" = "$esperado" ]; then ok "$metodo $ruta → $codigo"
  else mal "$metodo $ruta → $codigo (esperaba $esperado): ${CUERPO:0:200}"; fi
}
id_de() { grep -o '"id":[0-9]*' <<<"$CUERPO" | head -1 | cut -d: -f2; }
campo() { grep -o "\"$1\":\"[^\"]*\"" <<<"$CUERPO" | head -1 | cut -d'"' -f4; }
obra() {
  echo "{\"nombre\":\"$1\",\"ubicacion\":\"U\",\"propietario\":\"P\",\"contratista\":\"C\",\"director_obra\":\"D\",
         \"config\":{\"titulo_portada\":\"Libro $1\",\"subtitulo_portada\":\"S\",\"incluir_indice\":true,\"incluir_flipbook\":true}}"
}
entrada() {
  echo "{\"fecha\":\"$1\",\"clima\":\"Sol\",\"personal_en_obra\":3,\"trabajos_realizados\":\"$2\",
         \"materiales\":[],\"incidencias\":\"\",\"observaciones\":\"\"}"
}
# Línea del .typ generado (dist/<token>/libro_generado.typ) donde aparece un texto
linea() { grep -n "$2" "$TMP/dist/$1/libro_generado.typ" | head -1 | cut -d: -f1; }

echo "== 7.1 cargo test"
if cargo test -q 2>&1 | grep -q "test result: ok" && cargo test -q -- --ignored 2>&1 | grep -q "test result: ok"; then
  ok "cargo test y cargo test -- --ignored sin fallos"
else
  mal "cargo test con fallos (correrlo a mano para ver el detalle)"
fi

echo "== Levantando el servidor en $TMP"
cargo build -q 2>"$TMP/build.log" || { cat "$TMP/build.log"; exit 1; }
BIN=$REPO/target/debug/libro-obra
[ -f "$BIN.exe" ] && BIN=$BIN.exe
cp -r plantillas "$TMP/"
(cd "$TMP" && exec "$BIN" servir --puerto "$PUERTO" >"$TMP/servidor.log" 2>&1) &
PIDS+=($!)
for _ in $(seq 50); do curl -s -o /dev/null "$API/obras" && break; sleep 0.2; done

echo "== 7.2 Endpoints"
codigo=$(curl -s -o "$TMP/cuerpo" -w '%{http_code}' "$URL/")
comprobar "GET / → $codigo, sirve el formulario" '[ "$codigo" = 200 ] && grep -q "<title>Libro de Obra" "$TMP/cuerpo"'
pedir 200 POST /obras "$(obra 'Torre A')"; A=$(id_de)
pedir 422 POST /obras '{}'
pedir 200 GET /obras
pedir 200 GET "/obras/$A"
pedir 404 GET /obras/999
pedir 200 POST "/obras/$A/entradas" "$(entrada 2026-01-05 'Cimientos A')"; E1=$(id_de)
pedir 200 POST "/obras/$A/entradas" "$(entrada 2026-01-07 'Muros A')"; E2=$(id_de)
pedir 404 POST /obras/999/entradas "$(entrada 2026-01-05 'x')"
pedir 200 GET "/obras/$A/entradas"
pedir 200 GET "/obras/$A/entradas/$E1"
pedir 200 GET "/obras/$A/contenido"
pedir 200 PUT "/obras/$A/contenido" "[{\"tipo\":\"portada\"},{\"tipo\":\"entrada_bitacora\",\"datos\":{\"ref\":$E2}},
  {\"tipo\":\"texto_suelto\",\"datos\":{\"titulo\":\"Resumen semanal\",\"cuerpo\":\"x\"}},{\"tipo\":\"entrada_bitacora\",\"datos\":{\"ref\":$E1}}]"
pedir 422 PUT "/obras/$A/contenido" '[]'
pedir 200 PUT "/obras/$A" "$(obra 'Torre A')"
pedir 404 PUT /obras/999 "$(obra 'X')"
pedir 409 POST "/obras/$A/aprobar"
pedir 409 POST "/obras/$A/flipbook"
pedir 200 POST "/obras/$A/pdf" '{}'; URL_PDF_A=$(campo url_pdf); TOKEN_A=$(campo token)
comprobar "el PDF respeta el orden guardado (Muros A → Resumen → Cimientos A)" \
  '[ "$(linea "$TOKEN_A" "Muros A")" -lt "$(linea "$TOKEN_A" "Resumen semanal")" ] &&
   [ "$(linea "$TOKEN_A" "Resumen semanal")" -lt "$(linea "$TOKEN_A" "Cimientos A")" ]'
pedir 200 POST "/obras/$A/aprobar"
pedir 200 POST "/obras/$A/flipbook"; URL_HTML_A=$(campo url_html)
curl -s -o "$TMP/a.pdf" "$URL$URL_PDF_A"
comprobar "GET $URL_PDF_A descarga un PDF" '[ "$(head -c 5 "$TMP/a.pdf")" = "%PDF-" ]'
curl -s -o "$TMP/a.html" "$URL$URL_HTML_A"
comprobar "GET $URL_HTML_A descarga el visor autocontenido" 'grep -q "data:image/png;base64," "$TMP/a.html"'
pedir 404 GET "/obras/$A/libro/pdf?token=falso"
pedir 200 GET "/obras/$A/libro/pdf"

echo "== 7.4 Dos obras no mezclan información"
pedir 200 POST /obras "$(obra 'Casa B')"; B=$(id_de)
pedir 200 POST "/obras/$B/entradas" "$(entrada 2026-02-01 'Techo B')"; EB=$(id_de)
pedir 200 GET "/obras/$B/entradas"
comprobar "las entradas de B no incluyen las de A" 'grep -q "Techo B" <<<"$CUERPO" && ! grep -qE "Muros A|Cimientos A" <<<"$CUERPO"'
pedir 200 GET "/obras/$A/entradas"
comprobar "las entradas de A no incluyen las de B" 'grep -q "Muros A" <<<"$CUERPO" && ! grep -q "Techo B" <<<"$CUERPO"'
pedir 404 GET "/obras/$A/entradas/$EB"
pedir 422 PUT "/obras/$A/contenido" "[{\"tipo\":\"entrada_bitacora\",\"datos\":{\"ref\":$EB}}]"
pedir 200 GET "/obras/$B/contenido"
comprobar "el orden de páginas de B solo tiene su entrada" '! grep -qE "\"ref\":($E1|$E2)\}" <<<"$CUERPO"'
pedir 200 POST "/obras/$B/pdf" '{}'; TOKEN_B=$(campo token)
comprobar "el PDF de B no contiene entradas de A" \
  'grep -q "Techo B" "$TMP/dist/$TOKEN_B/libro_generado.typ" && ! grep -qE "Muros A|Cimientos A|Torre A" "$TMP/dist/$TOKEN_B/libro_generado.typ"'
pedir 404 GET "/obras/$B/libro/pdf?token=$TOKEN_A"
pedir 200 GET "/obras/$A"
comprobar "A sigue en flipbook_creado aunque B generó su PDF" '[ "$(campo estado)" = flipbook_creado ]'
pedir 204 DELETE "/obras/$B"
pedir 404 DELETE "/obras/$B"
pedir 200 GET "/obras/$A/entradas"
comprobar "borrar B no tocó las entradas de A" '[ "$(grep -o "\"obra_id\":$A" <<<"$CUERPO" | wc -l)" -eq 2 ]'

echo "== 7.3 Formulario en el navegador"
CHROME=${CHROME:-}
if [ -z "$CHROME" ]; then
  for c in "/c/Program Files/Google/Chrome/Application/chrome.exe" \
           "/c/Program Files (x86)/Microsoft/Edge/Application/msedge.exe" \
           google-chrome chromium chromium-browser; do
    if [ -f "$c" ] || command -v "$c" >/dev/null 2>&1; then CHROME=$c; break; fi
  done
fi
if [ -z "$CHROME" ] || ! command -v node >/dev/null 2>&1; then
  echo "  – sin Chrome/Edge o sin node: se omite (CHROME=<ruta> para indicar el navegador)"
else
  "$CHROME" --headless=new --remote-debugging-port="$PUERTO_CHROME" --user-data-dir="$TMP/chrome" \
    --no-first-run --no-default-browser-check about:blank >/dev/null 2>&1 &
  PIDS+=($!)
  for _ in $(seq 50); do curl -s -o /dev/null "http://127.0.0.1:$PUERTO_CHROME/json/version" && break; sleep 0.2; done
  node tests/e2e-formulario.mjs "$PUERTO_CHROME" "$URL/" "$TMP/descargas" ejemplo/obra.json 2>&1 | sed 's/^/  /'
  if [ "${PIPESTATUS[0]}" -eq 0 ]; then
    ok "flujo completo del formulario sin errores"
  else
    mal "la prueba del formulario falló"
  fi
fi

echo
if [ "$FALLAS" -eq 0 ]; then echo "✅ Verificación de punta a punta: todo OK"; else echo "❌ $FALLAS comprobaciones fallaron"; fi
[ "$FALLAS" -eq 0 ]
