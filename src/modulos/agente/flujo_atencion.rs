// flujo_atencion.rs: la atención de Juno que no es un trámite: los datos de la tienda, «hablar con una persona»
// y la valoración de la atención (la nota de 1 a 5 que alimenta el indicador de satisfacción del proyecto).
//
//   libre -> «¿a qué hora atienden?»           -> libre (responde con el horario y los datos de contacto)
//   libre -> «quiero hablar con una persona»   -> libre (la conversación queda marcada para el personal del panel)
//   libre -> «gracias» / «calificar atención»  -> valorar -> valorar_comentario -> libre
//
// Regla: este archivo NO escribe SQL; usa repositorio.rs. Los textos que dependen del negocio (dirección, teléfono,
// WhatsApp) salen de variables de entorno (TIENDA_DIRECCION, TIENDA_TELEFONO, TIENDA_WHATSAPP): si faltan, Juno no inventa nada.

use sqlx::PgPool;

use super::modelo::{Conversacion, Datos};
use super::motor::normalizar;
use super::pasos::{LIBRE, VALORAR, VALORAR_COMENTARIO};
use super::repositorio;
use super::respuesta::{r, Paso, IDENTIFICARSE, MENU};
use crate::modulos::servicio_tecnico::agenda;

// Los botones de la nota. El número es lo que cuenta: «4 ★» y «4» valen lo mismo.
pub const OPCIONES_NOTA: [&str; 6] = ["1 ★", "2 ★", "3 ★", "4 ★", "5 ★", "Omitir"];
const OPCIONES_COMENTARIO: [&str; 1] = ["Omitir"];
const MAX_COMENTARIO: usize = 300;
// Mensajes mínimos de la persona para pedirle la valoración al despedirse (así no se la pedimos a quien solo dijo «hola»).
const MINIMO_PARA_VALORAR: i64 = 2;

// Un dato del negocio que se configura en el servidor (vacío = no está configurado).
fn variable(nombre: &str) -> Option<String> {
    std::env::var(nombre)
        .ok()
        .map(|valor| valor.trim().to_string())
        .filter(|valor| !valor.is_empty())
}

// Lo que Juno cuenta de la tienda: quiénes somos, el horario real de la agenda y los datos de contacto configurados.
pub fn texto_tienda() -> String {
    let mut texto = format!("Somos H&Devs (Hardware and Development), en Trujillo. {}", agenda::horario_texto());
    match variable("TIENDA_DIRECCION") {
        Some(direccion) => texto.push_str(&format!(" Nos encuentras en {}.", direccion)),
        None => texto.push_str(" Si necesitas la dirección exacta, escribe «hablar con una persona» y el equipo te la confirma."),
    }
    if let Some(telefono) = variable("TIENDA_TELEFONO") {
        texto.push_str(&format!(" Teléfono: {}.", telefono));
    }
    if let Some(whatsapp) = variable("TIENDA_WHATSAPP") {
        texto.push_str(&format!(" WhatsApp: {}.", whatsapp));
    }
    texto
}

// «¿A qué hora atienden?», «¿dónde queda?»: responde y deja la conversación en la que estaba.
pub async fn datos_tienda(pool: &PgPool, conversacion: &Conversacion) -> Result<Paso, sqlx::Error> {
    repositorio::marcar_resultado(pool, &conversacion.codigo, "consulta").await?;
    let mut opciones: Vec<&str> = MENU.to_vec();
    opciones.push("Hablar con una persona");
    Ok((r(&texto_tienda(), &opciones), LIBRE))
}

// «Quiero hablar con una persona»: la conversación queda marcada (intervención humana) y el panel la muestra al personal.
pub async fn hablar_con_persona(pool: &PgPool, conversacion: &Conversacion) -> Result<Paso, sqlx::Error> {
    repositorio::pedir_persona(pool, &conversacion.codigo).await?;
    if conversacion.cliente.is_some() {
        Ok((
            r(
                "Listo, avisé al equipo de H&Devs. Una persona revisará esta conversación y te responderá lo antes posible. \
                 Mientras tanto, si es urgente, puedes comunicarte por los datos de contacto de la tienda.",
                &MENU,
            ),
            LIBRE,
        ))
    } else {
        // Sin saber quién es, el equipo no tendría a quién escribirle: se le ofrece identificarse.
        Ok((
            r(
                "Listo, avisé al equipo de H&Devs. Para que puedan escribirte, necesito saber quién eres: ¿ya eres cliente o prefieres registrarte?",
                &IDENTIFICARSE,
            ),
            LIBRE,
        ))
    }
}

// Pide la nota de 1 a 5. «explicito» es true cuando la persona la pidió («quiero calificar») y false cuando es Juno quien la ofrece
// al despedirse: en ese caso solo se pide si aún no calificó y ya conversó un poco.
pub async fn pedir_valoracion(pool: &PgPool, conversacion: &Conversacion, datos: &mut Datos, explicito: bool) -> Result<Paso, sqlx::Error> {
    let minimo = if explicito { 1 } else { MINIMO_PARA_VALORAR };
    // Si Juno ya la ofreció y la persona la dejó pasar, no se vuelve a pedir en esta conversación (salvo que ella la pida).
    let ya_ofrecida = !explicito && datos.valoracion_ofrecida;
    if ya_ofrecida || !repositorio::valoracion_pendiente(pool, &conversacion.codigo, minimo).await? {
        let texto = if explicito {
            "Ya registré tu valoración de esta conversación, ¡gracias! Si quieres calificar otra, abre una conversación nueva."
        } else {
            "¡Gracias a ti! Aquí estaré si necesitas algo más. 😊"
        };
        let opciones: &[&str] = if explicito { &MENU } else { &[] };
        return Ok((r(texto, opciones), LIBRE));
    }
    datos.valoracion_ofrecida = true;
    let texto = if explicito {
        "¡Gracias por querer opinar! ¿Cómo calificarías mi atención, de 1 (muy mala) a 5 (excelente)?"
    } else {
        "¡Gracias a ti! Antes de irte, ¿cómo calificarías mi atención, de 1 (muy mala) a 5 (excelente)?"
    };
    Ok((r(texto, &OPCIONES_NOTA), VALORAR))
}

// La primera cifra del 1 al 5 que aparece en el texto («4», «4 ★», «un 4», «le pongo 5»).
fn nota_de(texto: &str) -> Option<i16> {
    texto
        .chars()
        .find(|c| ('1'..='5').contains(c))
        .and_then(|c| c.to_digit(10))
        .map(|n| n as i16)
}

fn quiere_omitir(texto: &str) -> bool {
    let t = normalizar(texto);
    let t = t.trim();
    ["omitir", "saltar", "no", "ninguno", "nada", "no gracias", "no, gracias"].contains(&t)
}

// Paso «valorar»: la persona elige la nota.
pub async fn paso_valorar(pool: &PgPool, conversacion: &Conversacion, texto: &str) -> Result<Paso, sqlx::Error> {
    if let Some(nota) = nota_de(texto) {
        repositorio::guardar_valoracion(pool, &conversacion.codigo, nota).await?;
        let saludo = if nota >= 4 {
            "¡Qué bueno! Gracias por tu nota."
        } else {
            "Gracias por tu sinceridad: lo tendremos en cuenta para mejorar."
        };
        return Ok((
            r(
                &format!("{} Si quieres, cuéntame en una frase qué te gustó o qué podemos mejorar (o pulsa «Omitir»).", saludo),
                &OPCIONES_COMENTARIO,
            ),
            VALORAR_COMENTARIO,
        ));
    }
    if quiere_omitir(texto) {
        return Ok((r("Sin problema, gracias por tu tiempo. ¿En qué más puedo ayudarte?", &MENU), LIBRE));
    }
    Ok((r("Elige una nota del 1 al 5, o pulsa «Omitir».", &OPCIONES_NOTA), VALORAR))
}

// Paso «valorar_comentario»: un comentario opcional.
pub async fn paso_comentario(pool: &PgPool, conversacion: &Conversacion, texto: &str) -> Result<Paso, sqlx::Error> {
    if !quiere_omitir(texto) {
        let comentario: String = texto.trim().chars().take(MAX_COMENTARIO).collect();
        if !comentario.is_empty() {
            repositorio::guardar_comentario_valoracion(pool, &conversacion.codigo, &comentario).await?;
        }
    }
    Ok((r("¡Gracias! Tu opinión nos ayuda a mejorar. ¿En qué más puedo ayudarte?", &MENU), LIBRE))
}

// Los botones que corresponden a estos pasos si la persona recarga la página en medio de la valoración.
pub fn opciones_de_reanudacion(paso: &str) -> Vec<String> {
    if paso == VALORAR {
        OPCIONES_NOTA.iter().map(|o| o.to_string()).collect()
    } else if paso == VALORAR_COMENTARIO {
        OPCIONES_COMENTARIO.iter().map(|o| o.to_string()).collect()
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_la_nota_escrita_de_varias_formas() {
        assert_eq!(nota_de("4"), Some(4));
        assert_eq!(nota_de("5 ★"), Some(5));
        assert_eq!(nota_de("le pongo un 3, gracias"), Some(3));
        assert_eq!(nota_de("0"), None);
        assert_eq!(nota_de("6"), None);
        assert_eq!(nota_de("muy buena"), None);
    }

    #[test]
    fn reconoce_cuando_quiere_omitir() {
        assert!(quiere_omitir("Omitir"));
        assert!(quiere_omitir("no, gracias"));
        assert!(!quiere_omitir("me gustó la rapidez"));
    }

    #[test]
    fn el_texto_de_la_tienda_trae_el_horario() {
        assert!(texto_tienda().contains("Atención de lunes a viernes"));
    }
}
