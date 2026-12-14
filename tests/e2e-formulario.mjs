// Prueba de punta a punta del formulario (tarea 7.3) en Chrome headless, vía el
// DevTools Protocol, sin dependencias. La lanza tests/e2e.sh; a mano:
//   node tests/e2e-formulario.mjs <puerto-chrome> <url-formulario> <carpeta-descargas-vacía> <obra.json>
import { readFileSync, readdirSync, mkdirSync } from 'node:fs';
import { resolve, dirname } from 'node:path';
import assert from 'node:assert/strict';

const [puertoChrome, urlForm, dirDescargas, rutaObraJson] = process.argv.slice(2);
mkdirSync(dirDescargas, { recursive: true });

function conectar(wsUrl) {
  const ws = new WebSocket(wsUrl);
  let n = 0;
  const pendientes = new Map();
  ws.onmessage = (m) => {
    const d = JSON.parse(m.data);
    if (d.id && pendientes.has(d.id)) {
      const { res, rej } = pendientes.get(d.id);
      pendientes.delete(d.id);
      d.error ? rej(new Error(JSON.stringify(d.error))) : res(d.result);
    }
  };
  const listo = new Promise((r) => (ws.onopen = r));
  const send = (method, params = {}) => {
    const id = ++n;
    ws.send(JSON.stringify({ id, method, params }));
    return new Promise((res, rej) => pendientes.set(id, { res, rej }));
  };
  return { listo, send, ws };
}

const base = `http://127.0.0.1:${puertoChrome}`;
const version = await (await fetch(`${base}/json/version`)).json();
const navegador = conectar(version.webSocketDebuggerUrl);
await navegador.listo;
await navegador.send('Browser.setDownloadBehavior', { behavior: 'allow', downloadPath: resolve(dirDescargas), eventsEnabled: true });
const eventosDescarga = [];
navegador.ws.addEventListener('message', (m) => {
  const d = JSON.parse(m.data);
  if (d.method?.startsWith('Browser.download')) eventosDescarga.push(`${d.method} ${d.params.state ?? d.params.suggestedFilename ?? ''}`);
});

const destino = await (await fetch(`${base}/json/new?${encodeURIComponent(urlForm)}`, { method: 'PUT' })).json();
const pagina = conectar(destino.webSocketDebuggerUrl);
await pagina.listo;
await pagina.send('Runtime.enable');
const erroresConsola = [];
pagina.ws.addEventListener('message', (m) => {
  const d = JSON.parse(m.data);
  if (d.method === 'Runtime.exceptionThrown') erroresConsola.push(d.params.exceptionDetails.text);
});

async function js(cuerpo) {
  const r = await pagina.send('Runtime.evaluate', {
    expression: `(async () => { const $ = (id) => document.getElementById(id); ${cuerpo} })()`, awaitPromise: true, returnByValue: true,
  });
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
  return r.result.value;
}
const esperar = (ms) => new Promise((r) => setTimeout(r, ms));
const paso = (t) => console.log('✔', t);

// Esperar a que la página cargue y conecte
for (let i = 0; i < 50 && !(await js('return document.readyState === "complete" && !!document.getElementById("obra_sel")?.options.length')); i++) await esperar(100);
assert.ok(await js('return !!document.getElementById("obra_sel")?.options.length'), 'el formulario no cargó');
// Las confirmaciones usan un <dialog> propio (confirmar); en la prueba se aceptan todas.
await js('window.confirmar = async () => true;');
assert.equal(await js(`return $('tab-bitacora').disabled && $('tab-libro').disabled`), true, 'sin obra, solo la pestaña Obra');
paso('formulario cargado desde el servidor y conectado (lista de obras); sin obra, pestañas 2-5 deshabilitadas');

// 6.1 Crear obra
await js(`
  $('obra_nombre').value = 'Torre E2E';
  $('cfg_titulo_portada').value = 'Libro Torre E2E';
  $('cfg_subtitulo_portada').value = 'Bitácora';
  await guardarObra();`);
let s = await js(`return { id: obraId, estado: obraActual.estado, opciones: [...$('obra_sel').options].map(o => o.text),
  fieldset: $('con_obra').disabled, aprobar: $('btn_aprobar').disabled, flip: $('btn_flipbook').disabled,
  pestanas: [...document.querySelectorAll('[role=tab]')].every(t => !t.disabled) }`);
assert.ok(s.id > 0); assert.equal(s.estado, 'borrador'); assert.equal(s.fieldset, false); assert.equal(s.pestanas, true);
assert.ok(s.opciones.some((t) => t.includes('Torre E2E')));
assert.equal(s.aprobar, true); assert.equal(s.flip, true);
paso(`6.1 obra creada (id ${s.id}, borrador) y en el selector; aprobar/flip-book deshabilitados`);

// 6.2 Agregar entradas
for (const [fecha, trabajo] of [['2026-01-05', 'Cimientos'], ['2026-01-07', 'Muros']]) {
  await js(`$('ent_fecha').value = '${fecha}'; $('ent_trabajos').value = '${trabajo}'; $('ent_clima').value = 'Sol';
            $('ent_materiales').value = 'Cemento, Arena'; await agregarEntrada();`);
}
s = await js(`return { n: entradas.length, html: $('entradas-lista').textContent, paginas: contenido.map(b => b.tipo) }`);
assert.equal(s.n, 2); assert.ok(s.html.includes('Muros'));
assert.deepEqual(s.paginas, ['portada', 'indice', 'entrada_bitacora', 'entrada_bitacora']);
paso('6.2 dos entradas agregadas en el servidor y listadas; aparecen como páginas');

// 6.3 Editor: arrastrar y soltar (evento real de drop), texto suelto, guardar
await js(`
  const items = $('paginas').children;
  items[3].dispatchEvent(new DragEvent('dragstart'));
  items[2].dispatchEvent(new DragEvent('drop', { cancelable: true }));
  $('txt_titulo').value = 'Resumen'; $('txt_cuerpo').value = 'Avance normal.'; agregarTexto();
  $('paginas').children[4].querySelector('input').value = 'Resumen semanal';
  $('paginas').children[4].querySelector('input').dispatchEvent(new Event('input'));`);
s = await js(`return { aviso: !$('paginas_sin_guardar').classList.contains('hidden') }`);
assert.equal(s.aviso, true);
await js('await guardarPaginas();');
const guardado = await (await fetch(new URL(`/api/v1/obras/${(await js('return obraId'))}/contenido`, urlForm))).json();
const desc = guardado.map((b) => b.tipo === 'entrada_bitacora' ? `e${b.datos.ref}` : b.tipo === 'texto_suelto' ? `texto:${b.datos.titulo}` : b.tipo);
const [id1, id2] = await js('return entradas.map(e => e.id)');
assert.deepEqual(desc, ['portada', 'indice', `e${id2}`, `e${id1}`, 'texto:Resumen semanal']);
paso(`6.3 orden arrastrado y guardado en el servidor: ${desc.join(' → ')}`);

// 6.4 Generar PDF (descarga)
await js('await generarPdf();');
s = await js(`return { estado: obraActual.estado, aprobar: $('btn_aprobar').disabled, flip: $('btn_flipbook').disabled }`);
assert.equal(s.estado, 'pdf_generado'); assert.equal(s.aprobar, false); assert.equal(s.flip, true);
paso('6.4 PDF generado: estado pdf_generado; aprobar habilitado, flip-book todavía no');

// 6.5 Aprobar y crear flip-book
await js('await aprobarPdf();');
s = await js(`return { estado: obraActual.estado, aprobar: $('btn_aprobar').disabled, flip: $('btn_flipbook').disabled }`);
assert.equal(s.estado, 'aprobado'); assert.equal(s.aprobar, true); assert.equal(s.flip, false);
paso('6.5 aprobado: flip-book habilitado recién ahora');
await js('await crearFlipbook();');
s = await js(`return { estado: obraActual.estado, flip: $('btn_flipbook').disabled, desc: $('descargas').textContent }`);
assert.equal(s.estado, 'flipbook_creado'); assert.equal(s.flip, true); assert.ok(s.desc.includes('Flip-book creado'));
paso('6.5 flip-book creado: estado flipbook_creado');

// Descargas reales
for (let i = 0; i < 50; i++) {
  const f = readdirSync(dirDescargas);
  if (f.some((x) => x.endsWith('.pdf')) && f.some((x) => x.endsWith('.html')) && !f.some((x) => x.endsWith('.crdownload'))) break;
  await esperar(200);
}
const bajados = readdirSync(dirDescargas);
const pdf = bajados.find((x) => x.endsWith('.pdf'));
const html = bajados.find((x) => x.endsWith('.html'));
assert.ok(pdf && html, `descargas: ${bajados} | eventos: ${eventosDescarga.join(', ')}`);
assert.equal(readFileSync(`${dirDescargas}/${pdf}`).subarray(0, 5).toString(), '%PDF-');
assert.ok(readFileSync(`${dirDescargas}/${html}`, 'utf8').includes('data:image/png;base64,'));
paso(`6.4/6.5 descargados en el navegador: ${pdf} y ${html}`);

// Una entrada nueva devuelve a borrador
await js(`$('ent_fecha').value = '2026-01-09'; $('ent_trabajos').value = 'Losa'; await agregarEntrada();`);
s = await js(`return { estado: obraActual.estado, aprobar: $('btn_aprobar').disabled, pags: contenido.length }`);
assert.equal(s.estado, 'borrador'); assert.equal(s.aprobar, true); assert.equal(s.pags, 6);
paso('entrada nueva: la obra vuelve a borrador y la entrada se agrega al final de las páginas');

// Importar el obra.json del ejemplo (migración)
const ejemplo = readFileSync(rutaObraJson, 'utf8');
s = await js(`
  await importarObraJson({ files: [new File([${JSON.stringify(ejemplo)}], 'obra.json')], value: '' });
  return { nombre: obraActual.nombre, n: entradas.length, tipos: contenido.map(b => b.tipo), alerta: $('alert-area').textContent }`);
assert.equal(s.n, 4); assert.ok(!s.tipos.includes('foto'));
assert.deepEqual(s.tipos, ['portada', 'indice', 'entrada_bitacora', 'entrada_bitacora', 'texto_suelto', 'entrada_bitacora', 'entrada_bitacora']);
assert.ok(s.alerta.includes('Se omitieron 3 páginas de foto'));
paso(`importar ejemplo/obra.json: "${s.nombre}", 4 entradas, orden conservado sin las 3 fotos`);

// Fotos: subir una, usarla de portada; borrarla en uso avisa el error del servidor (409) y no la borra
const jpg = readFileSync(resolve(dirname(rutaObraJson), 'fotos/portada.jpg')).toString('base64');
s = await js(`
  const bytes = Uint8Array.from(atob('${jpg}'), (c) => c.charCodeAt(0));
  const dt = new DataTransfer(); dt.items.add(new File([bytes], 'portada.jpg', { type: 'image/jpeg' }));
  $('foto_archivo').files = dt.files; await subirFoto();
  const foto = fotosDisponibles[0];
  await seleccionarPortada(foto.archivo);
  await eliminarFoto(foto.id);
  return { n: fotosDisponibles.length, portada: obraActual.config.imagen_portada === foto.archivo,
           cnt: $('cnt_fotos').textContent, alerta: $('alert-area').textContent }`);
assert.equal(s.n, 1); assert.ok(s.portada); assert.equal(s.cnt, '1');
assert.ok(s.alerta.includes('No se pudo eliminar'), `aviso: ${s.alerta}`);
paso('fotos: subida, elegida de portada; borrarla en uso muestra el error y la foto sigue');

// Eliminar obra
await js('await eliminarObra();');
s = await js(`return { id: obraId, opciones: [...$('obra_sel').options].map(o => o.text), fieldset: $('con_obra').disabled }`);
assert.equal(s.id, null); assert.ok(!s.opciones.some((t) => t.includes('Los Robles'))); assert.equal(s.fieldset, true);
paso('eliminar obra: sale del selector y el formulario vuelve a "nueva obra"');

// Guardar sin nombre: aviso de error visible, y sin obra siguen deshabilitadas las pestañas
s = await js(`$('obra_nombre').value = ''; await guardarObra();
  return { alerta: $('alert-area').textContent, tabs: $('tab-bitacora').disabled }`);
assert.ok(s.alerta.includes('obligatorio')); assert.equal(s.tabs, true);
paso('guardar sin nombre: aviso de error y pestañas 2-5 deshabilitadas');

// XSS: un nombre con HTML se muestra como texto
await js(`$('obra_nombre').value = '<img src=x onerror="window.__xss=1">'; await guardarObra();`);
s = await js(`await new Promise(r => setTimeout(r, 300)); return { xss: window.__xss ?? 0 }`);
assert.equal(s.xss, 0);
paso('un nombre con HTML no se ejecuta (escapado)');

assert.deepEqual(erroresConsola, [], `errores de JS en la página: ${erroresConsola}`);
paso('sin errores de JavaScript en la consola');
await fetch(`${base}/json/close/${destino.id}`);
process.exit(0);
