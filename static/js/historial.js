// historial.js: la ventana «Mis conversaciones» del cliente reconocido. Lista sus conversaciones pasadas (la más
// reciente primero) y permite abrir una, ponerle nombre o eliminarla. Habla con el servidor a través de api.js.
// Eliminar la conversación que está abierta es delicado: el navegador se identifica con el token de esa conversación,
// así que primero se abre otra (vacía, ya vinculada al cliente) y recién entonces se elimina la anterior.

import { eliminarConversacion, historialConversaciones, nuevaConversacion, renombrarConversacion } from './api.js';
import { crear } from './dom.js';

let ventana = null;

function cerrar() {
  if (ventana) {
    ventana.close();
    ventana.remove();
    ventana = null;
  }
}

function boton(texto, clase, alClic) {
  const b = crear('button', clase, texto);
  b.type = 'button';
  b.addEventListener('click', alClic);
  return b;
}

// Opciones: { leerToken(), alAbrir(token), alCambiarActual(tokenNuevo) }.
//   leerToken()          el token de la conversación que está abierta ahora.
//   alAbrir(token)       el cliente eligió abrir esa conversación.
//   alCambiarActual(t)   se eliminó la conversación abierta y ahora la actual es otra (token t).
export async function abrirHistorial({ leerToken, alAbrir, alCambiarActual }) {
  cerrar();
  ventana = document.createElement('dialog');
  ventana.className = 'hist-ventana';
  ventana.setAttribute('aria-label', 'Mis conversaciones');
  ventana.addEventListener('close', () => {
    ventana?.remove();
    ventana = null;
  });
  document.body.append(ventana);
  ventana.showModal();

  const cuerpo = crear('div', 'hist-cuerpo');
  const cabecera = crear('div', 'hist-cabecera');
  cabecera.append(crear('h2', '', 'Mis conversaciones'), boton('✕', 'hist-cerrar', cerrar));
  cabecera.lastChild.setAttribute('aria-label', 'Cerrar');
  const aviso = crear('p', 'hist-aviso');
  aviso.hidden = true;
  const lista = crear('ul', 'hist-lista');
  cuerpo.append(cabecera, aviso, lista);
  ventana.replaceChildren(cuerpo);

  const avisar = (texto) => {
    aviso.textContent = texto;
    aviso.hidden = !texto;
  };

  async function cargar() {
    lista.replaceChildren(crear('li', 'hist-vacio', 'Cargando…'));
    let conversaciones;
    try {
      conversaciones = await historialConversaciones(leerToken());
    } catch {
      lista.replaceChildren(crear('li', 'hist-vacio', 'No pude cargar tu historial. Inténtalo de nuevo en un momento.'));
      return;
    }
    lista.replaceChildren();
    if (conversaciones.length === 0) {
      lista.append(crear('li', 'hist-vacio', 'Todavía no tienes conversaciones guardadas. Escríbele a Juno y aparecerán aquí.'));
      return;
    }
    for (const c of conversaciones) lista.append(fila(c));
  }

  function fila(c) {
    const actual = c.token === leerToken();
    const item = crear('li', 'hist-fila' + (actual ? ' hist-actual' : ''));
    const texto = crear('div', 'hist-texto');
    texto.append(crear('strong', '', c.titulo));
    const detalle = c.fecha + ' · ' + (c.mensajes === 1 ? '1 mensaje tuyo' : c.mensajes + ' mensajes tuyos');
    texto.append(crear('small', '', actual ? detalle + ' · abierta ahora' : detalle));

    const acciones = crear('div', 'hist-acciones');
    if (!actual) {
      acciones.append(
        boton('Abrir', 'hist-abrir', () => {
          cerrar();
          alAbrir(c.token);
        }),
      );
    }
    acciones.append(
      boton('Renombrar', 'hist-secundario', async () => {
        const nuevo = window.prompt('Nuevo nombre de la conversación (máximo 60 caracteres):', c.titulo);
        if (nuevo === null) return;
        const limpio = nuevo.trim();
        if (!limpio) return;
        try {
          await renombrarConversacion(leerToken(), c.token, limpio);
          avisar('');
          await cargar();
        } catch {
          avisar('No se pudo cambiar el nombre. Inténtalo de nuevo.');
        }
      }),
      boton('Eliminar', 'hist-peligro', async () => {
        if (!window.confirm('¿Eliminar esta conversación? Ya no podrás volver a abrirla.')) return;
        try {
          if (actual) {
            const nuevoToken = await nuevaConversacion(leerToken());
            await eliminarConversacion(nuevoToken, c.token);
            alCambiarActual(nuevoToken);
          } else {
            await eliminarConversacion(leerToken(), c.token);
          }
          avisar('');
          await cargar();
        } catch {
          avisar('No se pudo eliminar. Inténtalo de nuevo.');
        }
      }),
    );
    item.append(texto, acciones);
    return item;
  }

  await cargar();
}
