// clientes.js: la página /panel/clientes (Administrador y Vendedor). Lista de los clientes registrados con su documento,
// celular y cuántas órdenes, apartados y conversaciones tiene cada uno. Solo lectura.

import { crear } from '../dom.js';
import { listarClientes, quienSoy, salir } from './api.js';
import { nombrePersona } from './ordenes/formato.js';

const vista = document.getElementById('vista-clientes');
const avisoError = document.getElementById('aviso-error');
const campoBuscar = document.getElementById('campo-buscar');
let temporizadorError = null;

function mostrarError(texto) {
  avisoError.textContent = texto;
  avisoError.hidden = false;
  clearTimeout(temporizadorError);
  temporizadorError = setTimeout(() => (avisoError.hidden = true), 8000);
}

function plural(n, uno, varios) {
  return n + ' ' + (n === 1 ? uno : varios);
}

function fila(cliente) {
  const caja = crear('article', 'fila');
  const texto = crear('div', 'fila-texto');
  texto.append(crear('h3', 'fila-titulo', nombrePersona(cliente.nombre)));
  texto.append(crear('p', 'fila-descripcion', cliente.tipo_documento + ' ' + cliente.documento + ' · Registrado el ' + cliente.registro));

  const etiquetas = crear('div', 'etiquetas');
  etiquetas.append(crear('span', 'etiqueta ' + (cliente.telefono_verificado ? 'precio' : ''), cliente.telefono + (cliente.telefono_verificado ? ' ✓' : ' (sin verificar)')));
  if (cliente.correo) etiquetas.append(crear('span', 'etiqueta', cliente.correo));
  etiquetas.append(crear('span', 'etiqueta equipo', plural(cliente.ordenes, 'orden', 'órdenes')));
  etiquetas.append(crear('span', 'etiqueta equipo', plural(cliente.apartados, 'apartado', 'apartados')));
  etiquetas.append(crear('span', 'etiqueta', plural(cliente.conversaciones, 'conversación', 'conversaciones')));
  texto.append(etiquetas);
  caja.append(texto);
  return caja;
}

async function recargar() {
  try {
    const resultado = await listarClientes(campoBuscar.value.trim());
    if (!resultado.ok || !Array.isArray(resultado.datos)) {
      mostrarError('No se pudieron cargar los clientes. Recarga la página.');
      return;
    }
    avisoError.hidden = true;
    vista.replaceChildren();
    const barra = crear('div', 'lista-barra');
    const titulo = crear('h2', '', 'Clientes');
    titulo.append(crear('small', '', plural(resultado.datos.length, 'cliente', 'clientes')));
    barra.append(titulo);
    vista.append(barra);
    if (resultado.datos.length === 0) {
      vista.append(crear('p', 'vacio', 'No hay clientes que coincidan. Los clientes aparecen cuando se registran con Juno.'));
    }
    for (const cliente of resultado.datos) vista.append(fila(cliente));
  } catch {
    mostrarError('No hay conexión con el servidor. Revisa tu internet y recarga la página.');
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
  await recargar();
}

iniciar();
