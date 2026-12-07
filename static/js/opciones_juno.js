// opciones_juno.js: cómo se ven los botones rápidos que sugiere Juno (icono y color de cada uno).
// Aquí se decide el estilo según el texto del botón. Para definir los colores de otro contexto, agrega una regla en REGLAS y su
// variante (.op-nombre) en chat.css. Un botón que no coincide con ninguna regla sale con el estilo base (azul y sin icono).

const SVG = (trazo) =>
  `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${trazo}</svg>`;

export const ICONOS = {
  servicio: SVG('<path d="M14.7 6.3a4 4 0 0 0-5.4 5.1L3 17.7V21h3.3l6.3-6.3a4 4 0 0 0 5.1-5.4l-2.5 2.5-2.4-.6-.6-2.4z"/>'),
  cita: SVG('<rect x="3" y="5" width="18" height="16" rx="3"/><path d="M8 3v4M16 3v4M3 10h18"/>'),
  producto: SVG('<path d="M5 8h14l-1 12H6z"/><path d="M9 8V6a3 3 0 0 1 6 0v2"/>'),
  // Para identificarse: «Ya soy cliente» (persona con palomita) y «Registrarme» (persona con +).
  cliente: SVG('<circle cx="9" cy="8" r="3.6"/><path d="M2.5 20c0-3.6 2.8-6 6.5-6s6.5 2.4 6.5 6"/><path d="M16 10.5l2 2 4-4.5"/>'),
  registro: SVG('<circle cx="9" cy="8" r="3.6"/><path d="M2.5 20c0-3.6 2.8-6 6.5-6s6.5 2.4 6.5 6"/><path d="M19 7v6M16 10h6"/>'),
  atras: SVG('<path d="M15 5l-7 7 7 7"/>'),
};

export const FLECHA =
  '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 5l7 7-7 7"/></svg>';

// Cada regla: si el texto del botón coincide, usa esa variante de color (clase op-<variante>) y ese icono.
const REGLAS = [
  // La salida discreta («Ahora no», «Volver»): una píldora pequeña y aparte, en rojo suave.
  { variante: 'atras', icono: 'atras', texto: /^\s*(ahora no|volver)\s*$/i },
  { variante: 'cliente', icono: 'cliente', texto: /^\s*ya soy cliente\s*$/i },
  { variante: 'registro', icono: 'registro', texto: /^\s*registrarme\s*$/i },
  { variante: 'servicio', icono: 'servicio', texto: /servicio|reparaci[oó]n|formate/i },
  { variante: 'cita', icono: 'cita', texto: /\bcita|agendar|reservar/i },
  { variante: 'producto', icono: 'producto', texto: /producto|cat[aá]logo|apart/i },
];

// Devuelve { variante, icono } del botón, o null si usa el estilo base.
export function estiloDeOpcion(texto) {
  const regla = REGLAS.find((r) => r.texto.test(texto));
  return regla ? { variante: regla.variante, icono: ICONOS[regla.icono] } : null;
}
