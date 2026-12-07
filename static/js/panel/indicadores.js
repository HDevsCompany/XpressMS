// indicadores.js: la página /panel/indicadores (solo Administrador). Muestra los indicadores del proyecto de un periodo:
// tiempo de respuesta, atención sin intervención humana, satisfacción y conversión, más el detalle y un CSV para el informe.

import { crear } from '../dom.js';
import { obtenerIndicadores, quienSoy, salir } from './api.js';

const contenedor = document.getElementById('contenido-indicadores');
const avisoError = document.getElementById('aviso-error');
const campoDesde = document.getElementById('campo-desde');
const campoHasta = document.getElementById('campo-hasta');

let ultimos = null; // los últimos indicadores recibidos (para el CSV)
let temporizadorError = null;

function mostrarError(texto) {
  avisoError.textContent = texto;
  avisoError.hidden = false;
  clearTimeout(temporizadorError);
  temporizadorError = setTimeout(() => (avisoError.hidden = true), 8000);
}

const pct = (valor) => (valor === null || valor === undefined ? 'Sin datos' : valor.toFixed(1) + ' %');
const num = (valor) => (valor === null || valor === undefined ? 'Sin datos' : String(valor));

function tiempo(segundos) {
  if (segundos === null || segundos === undefined) return 'Sin datos';
  return segundos < 1 ? Math.round(segundos * 1000) + ' ms' : segundos.toFixed(2) + ' s';
}

function tarjeta(titulo, valor, detalle, sinDato) {
  const caja = crear('div', 'kpi' + (sinDato ? ' sin-dato' : ''));
  caja.append(crear('span', '', titulo), crear('strong', '', valor), crear('small', '', detalle));
  return caja;
}

// Una barra horizontal: etiqueta, relleno proporcional y el número.
function barra(etiqueta, valor, maximo, clase) {
  const fila = crear('div', 'barra-fila');
  const pista = crear('div', 'barra-pista');
  const relleno = crear('div', 'barra-relleno ' + (clase || ''));
  relleno.style.width = maximo > 0 ? Math.max(2, (valor / maximo) * 100) + '%' : '0%';
  if (valor === 0) relleno.style.width = '0';
  pista.append(relleno);
  fila.append(crear('span', '', etiqueta), pista, crear('b', '', String(valor)));
  return fila;
}

function bloque(titulo, nota) {
  const caja = crear('section', 'bloque-datos');
  caja.append(crear('h2', '', titulo));
  if (nota) caja.dataset.nota = nota;
  return caja;
}

function dibujar(i) {
  contenedor.replaceChildren();

  const kpis = crear('div', 'kpis');
  kpis.append(
    tarjeta('Tiempo de respuesta', tiempo(i.tiempo_respuesta_seg), 'Promedio de Juno por mensaje', i.tiempo_respuesta_seg === null),
    tarjeta(
      'Sin intervención humana',
      pct(i.sin_intervencion_pct),
      i.sin_intervencion + ' de ' + i.conversaciones + ' conversaciones',
      i.sin_intervencion_pct === null,
    ),
    tarjeta(
      'Satisfacción (notas 4 y 5)',
      pct(i.satisfaccion_pct),
      'Nota media ' + num(i.nota_media) + ' · ' + i.valoradas + ' valoraciones',
      i.satisfaccion_pct === null,
    ),
    tarjeta('Conversión', pct(i.conversion_pct), (i.citas + i.apartados) + ' con cita o apartado', i.conversion_pct === null),
    tarjeta('Conversaciones', String(i.conversaciones), 'Con al menos un mensaje de la persona', false),
    tarjeta('Abandonadas', String(i.abandonadas), 'Sin resultado y sin actividad por 30 min', false),
  );
  contenedor.append(kpis);

  // Cómo terminaron las conversaciones.
  const resultados = bloque('Cómo terminaron las conversaciones');
  const maximo = Math.max(i.consultas, i.registros, i.citas, i.apartados, i.derivadas, i.abandonadas, 1);
  resultados.append(
    barra('Consulta', i.consultas, maximo),
    barra('Registro', i.registros, maximo),
    barra('Cita agendada', i.citas, maximo, 'verde'),
    barra('Apartado', i.apartados, maximo, 'verde'),
    barra('Pasó a una persona', i.derivadas, maximo),
    barra('Abandonada', i.abandonadas, maximo),
  );
  contenedor.append(resultados);

  // Distribución de las notas.
  const notas = bloque('Valoraciones recibidas');
  const porNota = new Map(i.notas.map((n) => [n.nota, n.total]));
  const maxNota = Math.max(1, ...i.notas.map((n) => n.total));
  for (let n = 5; n >= 1; n--) notas.append(barra(n + (n === 1 ? ' estrella' : ' estrellas'), porNota.get(n) || 0, maxNota));
  if (i.valoradas === 0) notas.append(crear('p', 'nota', 'Todavía nadie calificó la atención en este periodo.'));
  contenedor.append(notas);

  // Conversaciones por día.
  const serie = bloque('Conversaciones por día');
  if (i.dias.length === 0) {
    serie.append(crear('p', 'nota', 'No hay conversaciones en este periodo.'));
  } else {
    const alto = Math.max(1, ...i.dias.map((d) => d.total));
    const grafico = crear('div', 'serie');
    for (const dia of i.dias) {
      const columna = crear('div', 'serie-dia');
      columna.title = dia.dia + ': ' + dia.total + ' conversaciones, ' + dia.convertidas + ' con cita o apartado';
      const barraTotal = crear('div', 'serie-total');
      barraTotal.style.height = (dia.total / alto) * 100 + '%';
      const barraConv = crear('div', 'serie-conv');
      barraConv.style.height = dia.total > 0 ? (dia.convertidas / dia.total) * 100 + '%' : '0';
      barraTotal.append(barraConv);
      columna.append(barraTotal);
      grafico.append(columna);
    }
    serie.append(grafico);
    const pie = crear('div', 'serie-pie');
    pie.append(crear('span', '', i.dias[0].dia), crear('span', '', 'Verde: terminaron en cita o apartado'), crear('span', '', i.dias[i.dias.length - 1].dia));
    serie.append(pie);
  }
  contenedor.append(serie);

  // Cómo se calcula cada indicador (para citarlo en el informe).
  const definiciones = bloque('Cómo se calcula cada indicador');
  for (const texto of [
    'Conversación: la que tiene al menos un mensaje escrito por la persona (ver solo el saludo no cuenta).',
    'Tiempo de respuesta: segundos entre el mensaje de la persona y la respuesta de Juno guardada en el servidor, en promedio. No incluye la demora de la red del usuario.',
    'Sin intervención humana: conversaciones donde nadie pidió «hablar con una persona», sobre el total de conversaciones.',
    'Satisfacción: valoraciones de 4 o 5 sobre el total de valoraciones recibidas (Juno la pide al despedirse, o cuando la persona dice «quiero calificar»).',
    'Conversión: conversaciones que terminaron en una cita agendada o un apartado/pedido, sobre el total de conversaciones.',
    'Abandonada: conversación sin resultado y sin actividad por más de 30 minutos.',
  ]) {
    definiciones.append(crear('p', 'nota', texto));
  }
  contenedor.append(definiciones);
}

function descargarCsv() {
  if (!ultimos) return;
  const i = ultimos;
  const filas = [
    ['Indicador', 'Valor'],
    ['Periodo', i.desde + ' a ' + i.hasta],
    ['Conversaciones', i.conversaciones],
    ['Tiempo de respuesta promedio (s)', i.tiempo_respuesta_seg ?? ''],
    ['Sin intervencion humana', i.sin_intervencion],
    ['Con intervencion humana', i.con_intervencion],
    ['Sin intervencion humana (%)', i.sin_intervencion_pct ?? ''],
    ['Valoraciones', i.valoradas],
    ['Nota media', i.nota_media ?? ''],
    ['Satisfechas (notas 4 y 5)', i.satisfechas],
    ['Satisfaccion (%)', i.satisfaccion_pct ?? ''],
    ['Consultas', i.consultas],
    ['Registros', i.registros],
    ['Citas agendadas', i.citas],
    ['Apartados', i.apartados],
    ['Derivadas a una persona', i.derivadas],
    ['Abandonadas', i.abandonadas],
    ['Conversion (%)', i.conversion_pct ?? ''],
  ];
  const texto = filas.map((fila) => fila.map((c) => '"' + String(c).replaceAll('"', '""') + '"').join(',')).join('\r\n');
  const enlace = document.createElement('a');
  enlace.href = URL.createObjectURL(new Blob(['﻿' + texto], { type: 'text/csv;charset=utf-8' }));
  enlace.download = 'indicadores_' + i.desde + '_a_' + i.hasta + '.csv';
  enlace.click();
  URL.revokeObjectURL(enlace.href);
}

async function cargar() {
  try {
    const resultado = await obtenerIndicadores(campoDesde.value, campoHasta.value);
    if (!resultado.ok) {
      mostrarError(resultado.datos?.mensaje || 'No se pudieron cargar los indicadores.');
      return;
    }
    ultimos = resultado.datos;
    campoDesde.value = ultimos.desde;
    campoHasta.value = ultimos.hasta;
    avisoError.hidden = true;
    dibujar(ultimos);
  } catch {
    mostrarError('No hay conexión con el servidor. Revisa tu internet y recarga la página.');
  }
}

document.getElementById('filtro-periodo').addEventListener('submit', (evento) => {
  evento.preventDefault();
  cargar();
});
document.getElementById('boton-30').addEventListener('click', () => {
  campoDesde.value = '';
  campoHasta.value = '';
  cargar();
});
document.getElementById('boton-csv').addEventListener('click', descargarCsv);
document.getElementById('boton-salir').addEventListener('click', async () => {
  try {
    await salir();
  } finally {
    window.location.href = '/ingresar';
  }
});

async function iniciar() {
  const yo = await quienSoy();
  if (!yo.ok) {
    window.location.href = '/ingresar';
    return;
  }
  document.getElementById('cabecera-usuario').textContent = yo.datos.nombre + ' · ' + yo.datos.usuario;
  await cargar();
}

iniciar();
