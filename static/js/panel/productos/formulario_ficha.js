// formulario_ficha.js: la ventana para editar la ficha de un producto: sus características (memoria, pantalla,
// batería…) y las imágenes de su galería. La ficha se guarda completa: lo que se quita de la lista, se borra.

import { crear } from '../../dom.js';
import { fichaProducto, guardarFichaProducto } from '../api.js';
import { abrirDialogo, cerrarDialogo, crearBotones } from '../dialogo.js';

// Los íconos que sabe dibujar la ficha del cliente (si se deja vacío, la característica no sale como caja destacada).
const ICONOS = ['cpu', 'ram', 'disco', 'pantalla', 'bateria', 'pila', 'mouse', 'wifi', 'sensor', 'marca', 'usb', 'teclado'];

function entradaTexto(valor, ayuda, maximo) {
  const entrada = crear('input');
  entrada.type = 'text';
  entrada.value = valor ?? '';
  entrada.placeholder = ayuda;
  entrada.maxLength = maximo;
  entrada.setAttribute('aria-label', ayuda);
  return entrada;
}

function botonPequeno(texto, etiqueta, alClic) {
  const boton = crear('button', 'boton-secundario boton-corto', texto);
  boton.type = 'button';
  boton.setAttribute('aria-label', etiqueta);
  boton.addEventListener('click', alClic);
  return boton;
}

// Una fila editable de la lista. "campos" son los inputs; los botones suben, bajan o quitan la fila.
function crearFila(campos, lista) {
  const fila = crear('div', 'ficha-fila');
  const controles = crear('div', 'ficha-controles');
  controles.append(
    botonPequeno('↑', 'Subir', () => fila.previousElementSibling && lista.insertBefore(fila, fila.previousElementSibling)),
    botonPequeno('↓', 'Bajar', () => fila.nextElementSibling && lista.insertBefore(fila.nextElementSibling, fila)),
    botonPequeno('✕', 'Quitar', () => fila.remove()),
  );
  fila.append(...campos, controles);
  return fila;
}

function filaCaracteristica(lista, c = {}) {
  const grupo = entradaTexto(c.grupo, 'Grupo (Memoria)', 40);
  const titulo = entradaTexto(c.titulo, 'Título (Capacidad)', 40);
  const valor = entradaTexto(c.valor, 'Valor (16 GB)', 120);
  const icono = crear('select');
  icono.setAttribute('aria-label', 'Ícono');
  const sin = crear('option', '', 'Sin ícono');
  sin.value = '';
  icono.append(sin);
  for (const nombre of ICONOS) {
    const opcion = crear('option', '', nombre);
    opcion.value = nombre;
    icono.append(opcion);
  }
  icono.value = c.icono && ICONOS.includes(c.icono) ? c.icono : '';
  const fila = crearFila([grupo, titulo, valor, icono], lista);
  fila.dataset.tipo = 'caracteristica';
  fila.leer = () => ({ grupo: grupo.value, titulo: titulo.value, valor: valor.value, icono: icono.value || null });
  return fila;
}

function filaImagen(lista, i = {}) {
  const etiqueta = entradaTexto(i.etiqueta, 'Etiqueta (Vista lateral)', 40);
  const url = entradaTexto(i.url, 'https://… o dibujo:lateral', 300);
  const fila = crearFila([etiqueta, url], lista);
  fila.leer = () => ({ etiqueta: etiqueta.value, url: url.value });
  return fila;
}

// Una sección con título, ayuda, su lista de filas y un botón para agregar.
function seccion(titulo, ayuda, textoAgregar, crearFilaNueva, existentes) {
  const bloque = crear('section', 'orden-seccion');
  bloque.append(crear('h3', '', titulo), crear('p', 'orden-ayuda', ayuda));
  const lista = crear('div', 'ficha-lista');
  for (const dato of existentes) lista.append(crearFilaNueva(lista, dato));
  const agregar = crear('button', 'boton-secundario', textoAgregar);
  agregar.type = 'button';
  agregar.addEventListener('click', () => {
    const fila = crearFilaNueva(lista, {});
    lista.append(fila);
    fila.querySelector('input')?.focus();
  });
  bloque.append(lista, agregar);
  return { bloque, lista };
}

// "producto" es un producto de la lista del panel. "alGuardar" se ejecuta cuando el servidor aceptó los cambios.
export async function abrirFormularioFicha(producto, mostrarError, alGuardar) {
  let resultado;
  try {
    resultado = await fichaProducto(producto.codigo);
  } catch {
    mostrarError('No hay conexión con el servidor. Inténtalo de nuevo.');
    return;
  }
  if (!resultado.ok) {
    mostrarError(resultado.datos?.mensaje || 'No se pudo abrir la ficha.');
    alGuardar();
    return;
  }
  const { caracteristicas, imagenes } = resultado.datos;

  const cuerpo = crear('div', 'dialogo-cuerpo dialogo-ancho');
  cuerpo.append(crear('h2', '', 'Ficha de «' + producto.nombre + '»'));
  const formulario = crear('form', 'formulario');

  const bloqueCaracteristicas = seccion(
    'Características',
    'Cada una lleva grupo, título y valor. Las que tienen ícono salen como cajas destacadas en la ficha del cliente.',
    'Agregar característica',
    filaCaracteristica,
    caracteristicas,
  );
  const bloqueImagenes = seccion(
    'Imágenes',
    'La dirección debe empezar con https:// (una foto en internet) o ser «dibujo:frontal», «dibujo:lateral», «dibujo:trasera» o «dibujo:empaque».',
    'Agregar imagen',
    filaImagen,
    imagenes,
  );

  const mensaje = crear('p', 'mensaje-error');
  mensaje.setAttribute('role', 'alert');
  mensaje.hidden = true;
  const { botones, accion } = crearBotones('Guardar ficha');
  formulario.append(bloqueCaracteristicas.bloque, bloqueImagenes.bloque, mensaje, botones);

  formulario.addEventListener('submit', async (evento) => {
    evento.preventDefault();
    mensaje.hidden = true;
    accion.disabled = true;
    const datos = {
      caracteristicas: [...bloqueCaracteristicas.lista.children].map((fila) => fila.leer()),
      imagenes: [...bloqueImagenes.lista.children].map((fila) => fila.leer()),
    };
    try {
      const respuesta = await guardarFichaProducto(producto.codigo, datos);
      if (respuesta.ok) {
        cerrarDialogo();
        alGuardar();
        return;
      }
      mensaje.textContent = respuesta.datos?.mensaje || 'No se pudo guardar la ficha.';
    } catch {
      mensaje.textContent = 'No hay conexión con el servidor. Inténtalo de nuevo.';
    }
    mensaje.hidden = false;
    accion.disabled = false;
  });

  cuerpo.append(formulario);
  abrirDialogo(cuerpo);
}
