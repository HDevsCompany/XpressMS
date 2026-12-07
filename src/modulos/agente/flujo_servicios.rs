// flujo_servicios.rs: la parte del agente que muestra los servicios técnicos.
//
//   libre -> elegir_servicio -> (el servicio sirve para varios equipos) elegir_equipo -> libre
//                            -> (sirve para uno solo, o ninguno)                       -> libre
//
// En el paso final el agente muestra la tarjeta del servicio (precio base, tiempo estimado, equipo)
// y ofrece agendar una cita. Regla: este archivo NO escribe SQL; usa el repositorio de servicio_tecnico.

use sqlx::PgPool;

use super::flujo_citas;
use super::flujo_solicitud;
use super::modelo::{Componente, Conversacion, Datos, FichaServicio};
use super::motor::{detectar_intencion, elegir_opcion, es_negativo, normalizar, Intencion};
use super::pasos::{ELEGIR_EQUIPO, ELEGIR_SERVICIO, LIBRE};
use super::respuesta::{r, Paso, Respuesta, MENU};
use crate::modulos::comun::formato;
use crate::modulos::servicio_tecnico::modelo::{Servicio, TipoEquipo};
use crate::modulos::servicio_tecnico::{repositorio, repositorio_gestion};

const VOLVER: &str = "Volver";

// Botones que acompañan a la tarjeta de un servicio.
const OPCIONES_DETALLE: [&str; 2] = ["Agendar una cita", "Ver otros servicios"];

// ---------- Paso 1: mostrar la lista de servicios ----------

// Entrada del flujo: la persona pidió ver los servicios.
pub async fn mostrar_lista(pool: &PgPool, datos: &Datos) -> Result<Paso, sqlx::Error> {
    mostrar_lista_con_texto(pool, datos, "Estos son nuestros servicios. ¿Cuál necesitas?").await
}

// Lo mismo con otro mensaje de entrada (por ejemplo, cuando la lista se pide para agendar una cita).
// En el chat principal los servicios salen como un carrusel de fichas (imagen, tiempo, precio y botón); en las ventanas de Juno de
// /servicios y /catalogo, que ya muestran los servicios en la página, siguen siendo botones con el nombre.
pub async fn mostrar_lista_con_texto(pool: &PgPool, datos: &Datos, mensaje: &str) -> Result<Paso, sqlx::Error> {
    let servicios = repositorio::listar_servicios(pool).await?;
    if servicios.is_empty() {
        return Ok((
            r("Por ahora no tengo servicios para mostrarte. Escríbenos y te ayudamos directamente.", &[]),
            LIBRE,
        ));
    }
    if !datos.en_servicios && !datos.en_catalogo {
        let fichas = fichas_de_servicios(pool, datos).await?;
        if !fichas.is_empty() {
            let solicitando = datos.solicitud.is_some();
            let boton = if solicitando { "Solicitar" } else { "Ver detalles" };
            return Ok((
                r(mensaje, &[VOLVER]).con_componente(Componente::Servicios {
                    boton: boton.to_string(),
                    servicios: fichas,
                }),
                ELEGIR_SERVICIO,
            ));
        }
    }
    Ok((
        r(mensaje, &botones_de_servicios(&servicios)),
        ELEGIR_SERVICIO,
    ))
}

// Las fichas del carrusel. Quien viene a solicitar un servicio no ve el «Diagnóstico de equipo» (tiene su propio camino, como en la
// página de servicios), aunque puede escribir su nombre.
async fn fichas_de_servicios(pool: &PgPool, datos: &Datos) -> Result<Vec<FichaServicio>, sqlx::Error> {
    let con_equipos = repositorio_gestion::listar_servicios(pool).await?;
    let solo_servicios = datos.solicitud.as_deref() == Some(flujo_solicitud::MODO_SERVICIO);
    Ok(con_equipos
        .into_iter()
        .filter(|s| !(solo_servicios && s.servicio.codigo == flujo_solicitud::CODIGO_DIAGNOSTICO))
        .map(|s| FichaServicio {
            nombre: s.servicio.nombre,
            precio: s.servicio.precio_base.filter(|p| !p.trim().is_empty()),
            tiempo: s.servicio.tiempo_estimado.filter(|t| !t.trim().is_empty()),
            imagen: s.imagen,
            equipos: s.equipos.into_iter().map(|e| e.nombre).collect(),
        })
        .collect())
}

// ---------- Paso 2: la persona elige un servicio ----------

pub async fn paso_elegir_servicio(
    pool: &PgPool,
    conversacion: &Conversacion,
    datos: &mut Datos,
    texto: &str,
) -> Result<Paso, sqlx::Error> {
    let servicios = repositorio::listar_servicios(pool).await?;
    let nombres: Vec<&str> = servicios.iter().map(|s| s.nombre.as_str()).collect();

    match elegir_opcion(&nombres, texto) {
        Some(posicion) => presentar_servicio(pool, conversacion, datos, &servicios[posicion]).await,
        // No coincide con ningún servicio: ¿quiere salir? Si no, le mostramos la lista otra vez.
        None if quiere_salir(texto) => Ok(salir(datos)),
        None => mostrar_lista_con_texto(pool, datos, "No encontré ese servicio. Elige uno de la lista:").await,
    }
}

// Con el servicio elegido: si sirve para varios equipos, pregunta cuál; si no, muestra el detalle directamente.
// Si la persona viene a solicitarlo y todavía no se identificó, primero se le pide quién es (el servicio queda guardado).
pub async fn presentar_servicio(
    pool: &PgPool,
    conversacion: &Conversacion,
    datos: &mut Datos,
    servicio: &Servicio,
) -> Result<Paso, sqlx::Error> {
    datos.servicio_elegido = Some(servicio.codigo.clone());
    datos.equipo_elegido = None;
    if datos.solicitud.is_some() && conversacion.cliente.is_none() {
        return Ok(flujo_solicitud::pedir_identidad(Some(&servicio.nombre)));
    }
    let equipos = repositorio::listar_equipos_de_servicio(pool, &servicio.codigo).await?;

    if equipos.len() > 1 {
        let mensaje = format!(
            "Elegiste «{}». ¿Para qué equipo lo necesitas?",
            servicio.nombre
        );
        return Ok((r(&mensaje, &botones_de_equipos(&equipos)), ELEGIR_EQUIPO));
    }

    // Un solo equipo (o ninguno asignado): no hace falta preguntar.
    let equipo = equipos.first();
    datos.equipo_elegido = equipo.map(|e| e.codigo.clone());
    // Quien viene de /servicios ya decidió pedir este servicio: sigue la cita en lugar de mostrar la tarjeta.
    if datos.solicitud.is_some() {
        return Ok(flujo_citas::pedir_problema(datos, &servicio.nombre));
    }
    Ok((detalle(servicio, equipo), LIBRE))
}

// ---------- Paso 3: la persona elige el equipo ----------

pub async fn paso_elegir_equipo(
    pool: &PgPool,
    datos: &mut Datos,
    texto: &str,
) -> Result<Paso, sqlx::Error> {
    // "Volver" regresa a la lista de servicios.
    if es_volver(texto) {
        return mostrar_lista(pool, datos).await;
    }

    // Si por algún motivo se perdió el servicio (o ya no está activo), empezamos de nuevo por la lista.
    let Some(codigo) = datos.servicio_elegido.clone() else {
        return mostrar_lista(pool, datos).await;
    };
    let Some(servicio) = repositorio::obtener_servicio(pool, &codigo).await? else {
        return mostrar_lista(pool, datos).await;
    };

    let equipos = repositorio::listar_equipos_de_servicio(pool, &servicio.codigo).await?;
    let nombres: Vec<&str> = equipos.iter().map(|e| e.nombre.as_str()).collect();

    match elegir_opcion(&nombres, texto) {
        Some(posicion) => {
            datos.equipo_elegido = Some(equipos[posicion].codigo.clone());
            if datos.solicitud.is_some() {
                return Ok(flujo_citas::pedir_problema(datos, &servicio.nombre));
            }
            Ok((detalle(&servicio, Some(&equipos[posicion])), LIBRE))
        }
        None if quiere_salir(texto) => Ok(salir(datos)),
        None => Ok((
            r(
                "Elige uno de los equipos de la lista:",
                &botones_de_equipos(&equipos),
            ),
            ELEGIR_EQUIPO,
        )),
    }
}

// ---------- Piezas de apoyo ----------

// La tarjeta con el detalle del servicio. El precio es solo una base: el costo final se confirma al revisar el equipo.
pub(super) fn detalle(servicio: &Servicio, equipo: Option<&TipoEquipo>) -> Respuesta {
    let precio = formato::precio_base(servicio.precio_base.as_deref());
    // Sin precio, siempre se explica cómo se cotiza. Con precio, el aviso «puede cambiar» solo sale si el Administrador lo activó.
    let nota = if servicio.precio_base.is_none() {
        "Te damos el precio después de revisar tu equipo."
    } else if servicio.aviso_precio {
        "El costo final se confirma después de revisar tu equipo, según su estado."
    } else {
        ""
    };

    let mensaje = format!(
        "Aquí tienes los detalles de «{}». ¿Quieres agendar una cita?",
        servicio.nombre
    );
    r(&mensaje, &OPCIONES_DETALLE).con_componente(Componente::Servicio {
        nombre: servicio.nombre.clone(),
        descripcion: servicio.descripcion.clone(),
        precio,
        nota: nota.to_string(),
        tiempo: servicio.tiempo_estimado.clone(),
        equipo: equipo.map(|e| e.nombre.clone()),
    })
}

// Los nombres de los servicios más el botón "Volver".
fn botones_de_servicios(servicios: &[Servicio]) -> Vec<&str> {
    let mut botones: Vec<&str> = servicios.iter().map(|s| s.nombre.as_str()).collect();
    botones.push(VOLVER);
    botones
}

// Los nombres de los equipos más el botón "Volver".
fn botones_de_equipos(equipos: &[TipoEquipo]) -> Vec<&str> {
    let mut botones: Vec<&str> = equipos.iter().map(|e| e.nombre.as_str()).collect();
    botones.push(VOLVER);
    botones
}

fn es_volver(texto: &str) -> bool {
    normalizar(texto).trim() == VOLVER.to_lowercase()
}

// ¿Lo escrito significa "dejemos esto"? Sí si dice "volver", dice que no, o pide otra cosa conocida
// (cita, saludo, despedida...). Se revisa DESPUÉS de intentar elegir un servicio o equipo.
fn quiere_salir(texto: &str) -> bool {
    es_volver(texto)
        || es_negativo(texto)
        || !matches!(
            detectar_intencion(texto),
            Intencion::Desconocida | Intencion::Servicios
        )
}

fn salir(datos: &mut Datos) -> Paso {
    datos.solicitud = None; // si venía de /servicios, esa solicitud también se deja
    (r("Sin problema. ¿En qué puedo ayudarte?", &MENU), LIBRE)
}
