// conversaciones.js: la página /panel/conversaciones (Administrador y Vendedor). Dos pestañas: las personas que pidieron
// hablar con alguien del equipo (pendientes de atender) y todas las conversaciones recientes. Cada una se puede leer completa.

import { crear } from '../dom.js';
import { atenderConversacion, listarConversaciones, mensajesDeConversacion, quienSoy, salir } from './api.js';
import { abrirDialogo, cerrarDialogo } from './dialogo.js';
import { nombrePersona, textoCita } from './ordenes/formato.js';

const contenedorPestanas = document.getElementById('pestanas');
const vista = document.getElementById('vista-conversaciones');
const avisoError = document.getElementById('aviso-error');
const campoBuscar = document.getElementById('campo-buscar');

const PESTANAS = [
  { id: 'pendientes', titulo: 'Piden una persona', filtro: 'pendientes', vacio: 'Nadie está esperando. Cuando alguien escriba «hablar con una persona» en el chat, aparecerá aquí.' },
  { id: 'todas', titulo: 'Todas', filtro: '', vacio: 'Todavía no hay conversaciones.' },
];

const RESULTADOS = {
  consulta: 'Consulta',
  registro: 'Registro',
  cita: 'Cita agendada',
  apartado: 'Apartado',
  derivada: 'Pasó a una persona',
};

let pestanaActiva = 'pendientes';
let temporizadorError = null;

function mostrarError(texto) {
  avisoError.textContent = texto;
  avisoError.hidden = false;
  clearTimeout(temporizadorError);
  temporizadorError = setTimeout(() => (avisoError.hidden = true), 8000);
}

function textoMensajes(n) {
  return n === 1 ? '1 mensaje' : n + ' mensajes';
}

// La ventana con la conversación completa.
async function abrirConversacion(conversacion, recargar) {
  const cuerpo = crear('div', 'dialogo-cuerpo');
  const quien = conversacion.cliente ? nombrePersona(conversacion.cliente) + ' · ' + conversacion.telefono : 'Visitante sin identificar';
  cuerpo.append(crear('h2', '', conversacion.titulo), crear('p', '', quien));
  const chat = crear('div', 'chat-panel');
  chat.append(crear('p', 'vacio', 'Cargando…'));
  cuerpo.append(chat);

  const botones = crear('div', 'dialogo-botones');
  const cerrar = crear('button', 'boton-secundario', 'Cerrar');
  cerrar.type = 'button';
  cerrar.addEventListener('click', cerrarDialogo);
  botones.append(cerrar);
  if (conversacion.pidio_persona && !conversacion.atendida_fecha) {
    const atender = crear('button', 'boton-principal', 'Marcar como atendida');
    atender.type = 'button';
    atender.addEventListener('click', async () => {
      atender.disabled = true;
      try {
        const resultado = await atenderConversacion(conversacion.codigo);
        if (!resultado.ok) mostrarError(resultado.datos?.mensaje || 'No se pudo marcar como atendida.');
      } catch {
        mostrarError('No hay conexión con el servidor. Inténtalo de nuevo.');
      }
      cerrarDialogo();
      recargar();
    });
    botones.append(atender);
  }
  cuerpo.append(botones);
  abrirDialogo(cuerpo);

  try {
    const resultado = await mensajesDeConversacion(conversacion.codigo);
    chat.replaceChildren();
    if (!resultado.ok || !Array.isArray(resultado.datos)) {
      chat.append(crear('p', 'vacio', 'No se pudieron cargar los mensajes.'));
      return;
    }
    for (const mensaje of resultado.datos) {
      const burbuja = crear('div', 'msg ' + (mensaje.emisor === 'P' ? 'persona' : 'agente'), mensaje.texto);
      burbuja.append(crear('small', '', (mensaje.emisor === 'P' ? 'Persona' : 'Juno') + ' · ' + textoCita(mensaje.hora)));
      chat.append(burbuja);
    }
  } catch {
    chat.replaceChildren(crear('p', 'vacio', 'No hay conexión con el servidor.'));
  }
}

function fila(conversacion, recargar) {
  const pendiente = conversacion.pidio_persona && !conversacion.atendida_fecha;
  const caja = crear('article', 'fila fila-orden');
  const texto = crear('div', 'fila-texto');
  texto.append(crear('h3', 'fila-titulo', conversacion.titulo));
  const quien = conversacion.cliente
    ? nombrePersona(conversacion.cliente) + ' · ' + conversacion.telefono
    : 'Visitante sin identificar';
  texto.append(crear('p', 'fila-descripcion', quien + ' · ' + textoMensajes(conversacion.mensajes)));

  const etiquetas = crear('div', 'etiquetas');
  if (pendiente) etiquetas.append(crear('span', 'etiqueta pendiente', 'Espera desde ' + textoCita(conversacion.pidio_fecha)));
  if (conversacion.pidio_persona && conversacion.atendida_fecha) {
    etiquetas.append(crear('span', 'etiqueta precio', 'Atendida · ' + (conversacion.atendio || 'equipo')));
  }
  if (RESULTADOS[conversacion.resultado]) etiquetas.append(crear('span', 'etiqueta equipo', RESULTADOS[conversacion.resultado]));
  if (conversacion.valoracion) {
    const baja = conversacion.valoracion <= 2;
    etiquetas.append(crear('span', 'etiqueta' + (baja ? ' peligro-suave' : ' precio'), conversacion.valoracion + ' ★'));
  }
  etiquetas.append(crear('span', 'etiqueta', textoCita(conversacion.actividad)));
  texto.append(etiquetas);
  if (conversacion.comentario) texto.append(crear('p', 'fila-descripcion', '«' + conversacion.comentario + '»'));
  caja.append(texto);

  const acciones = crear('div', 'fila-acciones');
  const ver = crear('button', pendiente ? 'boton-principal boton-corto' : 'boton-secundario', 'Ver conversación');
  ver.type = 'button';
  ver.addEventListener('click', () => abrirConversacion(conversacion, recargar));
  acciones.append(ver);
  caja.append(acciones);
  return caja;
}

async function recargar() {
  const pestana = PESTANAS.find((p) => p.id === pestanaActiva) || PESTANAS[0];
  try {
    const resultado = await listarConversaciones(pestana.filtro, campoBuscar.value.trim());
    if (!resultado.ok || !Array.isArray(resultado.datos)) {
      mostrarError('No se pudieron cargar las conversaciones. Recarga la página.');
      return;
    }
    avisoError.hidden = true;
    vista.replaceChildren();
    const barra = crear('div', 'lista-barra');
    const titulo = crear('h2', '', pestana.titulo);
    titulo.append(crear('small', '', resultado.datos.length === 1 ? '1 conversación' : resultado.datos.length + ' conversaciones'));
    barra.append(titulo);
    vista.append(barra);
    if (resultado.datos.length === 0) vista.append(crear('p', 'vacio', pestana.vacio));
    for (const conversacion of resultado.datos) vista.append(fila(conversacion, recargar));
  } catch {
    mostrarError('No hay conexión con el servidor. Revisa tu internet y recarga la página.');
  }
}

function dibujarPestanas() {
  contenedorPestanas.replaceChildren();
  for (const pestana of PESTANAS) {
    const boton = crear('button', 'pestana', pestana.titulo);
    boton.type = 'button';
    boton.setAttribute('role', 'tab');
    boton.setAttribute('aria-selected', String(pestana.id === pestanaActiva));
    boton.addEventListener('click', () => {
      pestanaActiva = pestana.id;
      dibujarPestanas();
      recargar();
    });
    contenedorPestanas.append(boton);
  }
}

document.getElementById('filtro-busqueda').addEventListener('submit', (evento) => {
  evento.preventDefault();
  recargar();
});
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
  dibujarPestanas();
  await recargar();
}

iniciar();
