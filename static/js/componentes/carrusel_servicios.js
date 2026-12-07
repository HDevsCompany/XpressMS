// carrusel_servicios.js: la lista de servicios del chat, como un carrusel de fichas que se desliza hacia el lado.
// Cada ficha muestra la imagen del servicio (o su ilustración), el tiempo estimado, el precio base y un botón. Solo MUESTRA: al tocar el
// botón, la ficha le envía a Juno el nombre del servicio y es Juno quien sigue la conversación (pedir quién eres, qué le pasa al equipo...).
// Los datos los manda el servidor: { boton, servicios: [{ nombre, precio, tiempo, imagen, equipos }] }. Estilos en static/css/chat.css.

import { crear } from '../dom.js';
import { agregar } from '../burbujas.js';
import { dibujoDeProducto } from './catalogo_arte.js';
import { partirPrecio, varianteDe } from './catalogo_comun.js';
import { arteDeServicio, fondoDe, iconoSvg } from './servicios.js';

const NS_SVG = 'http://www.w3.org/2000/svg';
const MAX_PUNTOS = 8; // con más fichas que estas, no se dibujan los puntos (serían demasiados)

// Cuánto dura el llenado de color al pulsar el botón antes de enviar lo elegido (0 si la persona pidió menos movimiento).
function pausaAlElegir() {
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : 260;
}

function icono(trazo) {
  const svg = document.createElementNS(NS_SVG, 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('aria-hidden', 'true');
  const camino = document.createElementNS(NS_SVG, 'path');
  camino.setAttribute('d', trazo);
  svg.appendChild(camino);
  return svg;
}

// La imagen que el Administrador le puso al servicio o, si no tiene (o no carga), la ilustración de siempre.
function ponerImagenODibujo(foto, servicio) {
  const dibujo = () => dibujoDeProducto(arteDeServicio(servicio.nombre), varianteDe(servicio.nombre));
  if (!servicio.imagen) {
    foto.append(dibujo());
    return;
  }
  const imagen = crear('img', 'cs-img');
  imagen.src = servicio.imagen;
  imagen.alt = '';
  imagen.decoding = 'async';
  imagen.loading = 'lazy';
  imagen.addEventListener('error', () => imagen.replaceWith(dibujo()));
  foto.prepend(imagen);
}

// «desde S/ 150» (con céntimos solo si no son cero) o «A cotizar».
function precioDe(servicio) {
  const linea = crear('p', servicio.precio ? 'cs-precio' : 'cs-precio q');
  if (!servicio.precio) {
    linea.textContent = 'A cotizar';
    return linea;
  }
  const { entero, decimales } = partirPrecio(`S/ ${servicio.precio}`);
  linea.append(crear('small', '', 'desde S/'), entero);
  if (decimales) linea.append(crear('small', 'dec', decimales));
  return linea;
}

function ficha(servicio, indice, textoBoton, elegir) {
  const articulo = crear('article', 'cs-ficha');
  articulo.dataset.nombre = servicio.nombre;

  const foto = crear('div', 'cs-foto');
  foto.style.background = fondoDe(indice);
  ponerImagenODibujo(foto, servicio);
  if (servicio.tiempo) {
    const tiempo = crear('span', 'cs-tiempo');
    tiempo.append(iconoSvg('reloj'), servicio.tiempo);
    foto.append(tiempo);
  }

  const cuerpo = crear('div', 'cs-cuerpo');
  const boton = crear('button', 'cs-boton');
  boton.type = 'button';
  boton.append(crear('span', '', textoBoton), icono('M9 5l7 7-7 7'));
  boton.setAttribute('aria-label', `${textoBoton}: ${servicio.nombre}`);
  boton.addEventListener('click', () => elegir(articulo, servicio.nombre));
  const titulo = crear('h4', '', servicio.nombre);
  titulo.title = servicio.nombre; // si el nombre es largo y se corta, se ve completo al dejar el cursor encima
  cuerpo.append(titulo, precioDe(servicio), boton);

  articulo.append(foto, cuerpo);
  return articulo;
}

// Dibuja el carrusel dentro de la conversación. "alElegir" recibe el nombre del servicio elegido.
export function mostrarCarruselServicios(datos, alElegir) {
  const servicios = datos.servicios || [];
  if (servicios.length === 0) return;

  const caja = crear('div', 'carrusel-sv');
  const pista = crear('div', 'cs-pista');
  pista.setAttribute('role', 'list');
  pista.tabIndex = 0;
  pista.setAttribute('aria-label', 'Servicios disponibles: desliza hacia el lado para verlos todos');

  const elegir = (articulo, nombre) => {
    if (caja.classList.contains('hecho')) return; // un solo clic: lo demás ya no responde
    caja.classList.add('hecho');
    articulo.classList.add('elegida');
    setTimeout(() => alElegir(nombre), pausaAlElegir());
  };

  const fichas = servicios.map((servicio, indice) => {
    const articulo = ficha(servicio, indice, datos.boton || 'Solicitar', elegir);
    articulo.setAttribute('role', 'listitem');
    articulo.style.setProperty('--i', indice);
    return articulo;
  });
  pista.append(...fichas);
  caja.append(pista);

  // Flechas para quien usa mouse (en el celular se desliza con el dedo). Solo aparecen si hay algo más por ver hacia ese lado.
  const anterior = crear('button', 'cs-flecha ant');
  anterior.type = 'button';
  anterior.setAttribute('aria-label', 'Ver los servicios anteriores');
  anterior.append(icono('M15 5l-7 7 7 7'));
  const siguiente = crear('button', 'cs-flecha sig');
  siguiente.type = 'button';
  siguiente.setAttribute('aria-label', 'Ver más servicios');
  siguiente.append(icono('M9 5l7 7-7 7'));
  caja.append(anterior, siguiente);

  // Los puntos de abajo: uno por ficha, y el de la ficha que se está viendo se alarga.
  let puntos = [];
  if (fichas.length > 1 && fichas.length <= MAX_PUNTOS) {
    const guia = crear('div', 'cs-puntos');
    puntos = fichas.map(() => crear('i'));
    guia.append(...puntos);
    caja.append(guia);
  }

  const paso = () => {
    const primera = fichas[0];
    const segunda = fichas[1];
    return segunda ? segunda.offsetLeft - primera.offsetLeft : primera.offsetWidth;
  };
  const actualizar = () => {
    const maximo = pista.scrollWidth - pista.clientWidth;
    caja.classList.toggle('con-ant', pista.scrollLeft > 4);
    caja.classList.toggle('con-sig', pista.scrollLeft < maximo - 4);
    if (puntos.length > 0 && paso() > 0) {
      let activo = Math.round(pista.scrollLeft / paso());
      if (pista.scrollLeft >= maximo - 4) activo = puntos.length - 1; // llegó al final aunque la última ficha no encaje entera
      puntos.forEach((punto, i) => punto.classList.toggle('on', i === Math.min(activo, puntos.length - 1)));
    }
  };
  const mover = (sentido) => {
    const movimiento = Math.max(paso(), 1) * (sentido > 0 ? 1 : -1);
    pista.scrollBy({ left: movimiento, behavior: window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
  };
  anterior.addEventListener('click', () => mover(-1));
  siguiente.addEventListener('click', () => mover(1));
  pista.addEventListener('scroll', () => requestAnimationFrame(actualizar), { passive: true });
  pista.addEventListener('keydown', (evento) => {
    if (evento.key === 'ArrowRight') mover(1);
    else if (evento.key === 'ArrowLeft') mover(-1);
    else return;
    evento.preventDefault();
  });
  window.addEventListener('resize', actualizar);

  agregar(caja);
  actualizar();
  requestAnimationFrame(actualizar); // ya con las medidas finales
}
