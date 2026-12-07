// ordenes.rs (servicio_tecnico): las reglas con las que el personal atiende las órdenes desde el panel.
// Aquí se decide: quién ve qué orden, cuándo se puede asignar un técnico y qué cambios de estado se aceptan.
// El SQL vive en repositorio_ordenes_panel.rs y las transiciones permitidas en estados.rs.
// Qué ROLES pueden entrar a estas rutas lo comprueba rutas_ordenes.rs antes de llegar aquí.
//
//   Administrador: ve todas las órdenes, asigna técnicos y cambia estados de cualquiera.
//   Técnico:       ve y atiende solo las órdenes asignadas a él (las demás "no existen" para él).

use sqlx::PgPool;

use super::estados::{self, CANCELADA, LISTO, RECIBIDO};
use super::gestion::Gestion;
use super::modelo::{DetalleOrdenPanel, EntradaDiagnostico, EntradaEstado, EntradaTecnico, OrdenPanel};
use super::validaciones::{limpiar_texto, normalizar_precio};
use crate::modulos::comun::sms;
use crate::modulos::comun::validaciones::a_e164;
use super::repositorio_ordenes as repositorio_citas;
use super::repositorio_ordenes_panel as repositorio;
use crate::modulos::acceso::personal::modelo::UsuarioActual;
use crate::modulos::acceso::personal::roles::{tiene_algun_rol, ROL_ADMIN, ROL_TECNICO};

const MAX_NOTA: usize = 300;
const MIN_DIAGNOSTICO: usize = 5;
const MAX_DIAGNOSTICO: usize = 500;

// Qué órdenes puede ver y atender la persona.
pub enum Alcance {
    Todas,             // Administrador
    Propias(String),   // Técnico: el código de su usuario
}

// El alcance de una persona según sus roles (None si no tiene ninguno que atienda órdenes).
// Si es Administrador y Técnico a la vez, manda el de Administrador.
pub fn alcance_de(usuario: &UsuarioActual) -> Option<Alcance> {
    if tiene_algun_rol(&usuario.roles, &[ROL_ADMIN]) {
        Some(Alcance::Todas)
    } else if tiene_algun_rol(&usuario.roles, &[ROL_TECNICO]) {
        Some(Alcance::Propias(usuario.codigo.clone()))
    } else {
        None
    }
}

impl Alcance {
    // Para filtrar la lista: el técnico dueño de las órdenes (None = todas).
    fn tecnico(&self) -> Option<&str> {
        match self {
            Alcance::Todas => None,
            Alcance::Propias(codigo) => Some(codigo.as_str()),
        }
    }

    // ¿Puede ver esta orden?
    fn permite(&self, orden: &OrdenPanel) -> bool {
        match self {
            Alcance::Todas => true,
            Alcance::Propias(codigo) => orden.tecnico_codigo.as_deref() == Some(codigo.as_str()),
        }
    }
}

// ---------- Reglas puras (se prueban solas) ----------

// ¿Se puede pasar la orden a ese estado? Devuelve el mensaje para la persona si no.
fn revisar_cambio(
    estado_actual: &str,
    nombre_actual: &str,
    tiene_tecnico: bool,
    nuevo: &str,
) -> Result<(), String> {
    if !estados::puede_pasar(estado_actual, nuevo) {
        return Err(format!(
            "La orden está en «{}» y no puede pasar a ese estado.",
            nombre_actual
        ));
    }
    // Cancelar siempre se puede; avanzar exige que alguien se haga cargo.
    if nuevo != CANCELADA && !tiene_tecnico {
        return Err("Antes de avanzar la orden, asígnale un técnico.".to_string());
    }
    Ok(())
}

// Limpia la nota opcional: sin espacios repetidos, vacía = sin nota, máximo 300 caracteres.
fn revisar_nota(nota: Option<String>) -> Result<Option<String>, String> {
    let Some(texto) = nota else {
        return Ok(None);
    };
    let limpia = texto.split_whitespace().collect::<Vec<_>>().join(" ");
    if limpia.is_empty() {
        return Ok(None);
    }
    if limpia.chars().count() > MAX_NOTA {
        return Err("La nota es muy larga: usa máximo 300 caracteres.".to_string());
    }
    Ok(Some(limpia))
}

// El diagnóstico (opcional, 5 a 500 caracteres) y el costo (opcional, "120" o "120.50") ya revisados.
// Vacío significa "borrar ese dato".
fn revisar_diagnostico(entrada: EntradaDiagnostico) -> Result<(Option<String>, Option<String>), String> {
    let diagnostico = match entrada.diagnostico.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(texto) => Some(limpiar_texto(texto, MIN_DIAGNOSTICO, MAX_DIAGNOSTICO).ok_or_else(|| {
            "El diagnóstico debe tener entre 5 y 500 caracteres.".to_string()
        })?),
    };
    let costo = normalizar_precio(entrada.costo.as_deref().unwrap_or(""))?;
    Ok((diagnostico, costo))
}

// El SMS que se le manda al cliente cuando su orden llega a ese estado (None = ese cambio no se avisa).
// Se avisa lo que le importa: que su equipo llegó al taller, que ya puede recogerlo y que se canceló.
fn mensaje_de_aviso(nuevo: &str, codigo: &str, servicio: &str, costo: Option<&str>) -> Option<String> {
    match nuevo {
        RECIBIDO => Some(format!(
            "H&Devs: recibimos tu equipo ({}). Tu orden es {}. Te avisaremos cuando avance.",
            servicio, codigo
        )),
        LISTO => {
            let costo = costo.map(|c| format!(" Costo: S/ {}.", c)).unwrap_or_default();
            Some(format!(
                "H&Devs: tu equipo ({}) ya esta listo para recoger. Orden {}.{} Te esperamos en la tienda.",
                servicio, codigo, costo
            ))
        }
        CANCELADA => Some(format!(
            "H&Devs: tu orden {} ({}) fue cancelada. Si tienes dudas, escribenos o llamanos.",
            codigo, servicio
        )),
        _ => None,
    }
}

// Envía el aviso y deja constancia (enviado o fallido). Corre aparte para no demorar la respuesta del panel,
// y nunca puede hacer fallar el cambio de estado: lo peor que pasa es que el aviso quede como «no enviado».
fn avisar_al_cliente(pool: &PgPool, orden: &OrdenPanel, nuevo: &str) {
    let costo = orden.costo.as_deref();
    let Some(mensaje) = mensaje_de_aviso(nuevo, &orden.codigo, &orden.servicio, costo) else {
        return;
    };
    let pool = pool.clone();
    let codigo = orden.codigo.clone();
    let nuevo = nuevo.to_string();
    let telefono = a_e164(&orden.telefono);
    tokio::spawn(async move {
        let (enviado, detalle) = match telefono {
            None => (false, Some("El cliente no tiene un celular válido".to_string())),
            Some(telefono) => match sms::enviar(&telefono, &mensaje).await {
                Ok(()) => (true, None),
                Err(error) => (false, Some(error.to_string().chars().take(200).collect::<String>())),
            },
        };
        if let Err(error) =
            repositorio::registrar_aviso(&pool, &codigo, &nuevo, enviado, detalle.as_deref()).await
        {
            eprintln!("No se pudo registrar el aviso de la orden {}: {}", codigo, error);
        }
    });
}

// ---------- Consultas ----------

pub async fn listar(pool: &PgPool, alcance: &Alcance) -> Result<Vec<OrdenPanel>, sqlx::Error> {
    repositorio::listar_ordenes(pool, alcance.tecnico()).await
}

// La orden con su historial y los estados a los que puede pasar. None si no existe o no es de esta persona.
pub async fn detalle(
    pool: &PgPool,
    alcance: &Alcance,
    codigo: &str,
) -> Result<Option<DetalleOrdenPanel>, sqlx::Error> {
    let Some(orden) = repositorio::obtener_orden(pool, codigo).await? else {
        return Ok(None);
    };
    if !alcance.permite(&orden) {
        return Ok(None);
    }
    let historial = repositorio::historial_de_orden(pool, &orden.codigo).await?;
    let siguientes = repositorio_citas::listar_estados(pool)
        .await?
        .into_iter()
        .filter(|estado| estados::puede_pasar(&orden.estado_codigo, &estado.codigo))
        .collect();
    let avisos = repositorio::avisos_de_orden(pool, &orden.codigo).await?;
    Ok(Some(DetalleOrdenPanel { orden, historial, siguientes, avisos }))
}

// ---------- Cambios ----------

// Asigna el técnico (o lo quita). Solo el Administrador llega aquí (lo comprueba la ruta).
pub async fn asignar_tecnico(
    pool: &PgPool,
    codigo: &str,
    entrada: EntradaTecnico,
) -> Result<Gestion, sqlx::Error> {
    let Some(orden) = repositorio::obtener_orden(pool, codigo).await? else {
        return Ok(Gestion::NoEncontrado);
    };
    let terminada = estados::siguientes_permitidos(&orden.estado_codigo).is_empty();
    if terminada {
        return Ok(Gestion::Invalido(
            "Una orden entregada o cancelada ya no se puede reasignar.".to_string(),
        ));
    }

    let tecnico = entrada
        .tecnico
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());
    if let Some(codigo_tecnico) = &tecnico {
        let disponibles = repositorio::listar_tecnicos(pool).await?;
        if !disponibles.iter().any(|t| &t.codigo == codigo_tecnico) {
            return Ok(Gestion::Invalido(
                "Ese técnico ya no está disponible. Recarga la página.".to_string(),
            ));
        }
    }

    if repositorio::asignar_tecnico(pool, &orden.codigo, tecnico.as_deref()).await? {
        Ok(Gestion::Hecho)
    } else {
        Ok(Gestion::Invalido(
            "La orden ya terminó y no se puede reasignar. Recarga la página.".to_string(),
        ))
    }
}

// Guarda el diagnóstico y el costo. Pueden hacerlo el Administrador y el Técnico dueño de la orden.
pub async fn guardar_diagnostico(
    pool: &PgPool,
    alcance: &Alcance,
    codigo: &str,
    entrada: EntradaDiagnostico,
) -> Result<Gestion, sqlx::Error> {
    let Some(orden) = repositorio::obtener_orden(pool, codigo).await? else {
        return Ok(Gestion::NoEncontrado);
    };
    if !alcance.permite(&orden) {
        return Ok(Gestion::NoEncontrado);
    }
    let (diagnostico, costo) = match revisar_diagnostico(entrada) {
        Ok(revisados) => revisados,
        Err(mensaje) => return Ok(Gestion::Invalido(mensaje)),
    };
    if repositorio::guardar_diagnostico(pool, &orden.codigo, diagnostico.as_deref(), costo.as_deref()).await? {
        Ok(Gestion::Hecho)
    } else {
        Ok(Gestion::Invalido(
            "La orden ya terminó y no se puede modificar. Recarga la página.".to_string(),
        ))
    }
}

// Cambia el estado de una orden y deja constancia de quién lo hizo.
pub async fn cambiar_estado(
    pool: &PgPool,
    usuario: &UsuarioActual,
    alcance: &Alcance,
    codigo: &str,
    entrada: EntradaEstado,
) -> Result<Gestion, sqlx::Error> {
    let Some(orden) = repositorio::obtener_orden(pool, codigo).await? else {
        return Ok(Gestion::NoEncontrado);
    };
    // Una orden de otro técnico "no existe" para quien no es su dueño.
    if !alcance.permite(&orden) {
        return Ok(Gestion::NoEncontrado);
    }

    let nuevo = entrada.estado.trim().to_string();
    if let Err(mensaje) = revisar_cambio(
        &orden.estado_codigo,
        &orden.estado_nombre,
        orden.tecnico_codigo.is_some(),
        &nuevo,
    ) {
        return Ok(Gestion::Invalido(mensaje));
    }
    let nota = match revisar_nota(entrada.nota) {
        Ok(nota) => nota,
        Err(mensaje) => return Ok(Gestion::Invalido(mensaje)),
    };

    let hecho = repositorio::cambiar_estado(
        pool,
        &orden.codigo,
        &orden.estado_codigo,
        &nuevo,
        &usuario.codigo,
        nota.as_deref(),
    )
    .await?;
    if hecho {
        avisar_al_cliente(pool, &orden, &nuevo);
        Ok(Gestion::Hecho)
    } else {
        Ok(Gestion::Repetido(
            "La orden cambió mientras la mirabas. Recarga la página.".to_string(),
        ))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn usuario(roles: &[&str]) -> UsuarioActual {
        UsuarioActual {
            codigo: "USU000001".to_string(),
            usuario: "pedro".to_string(),
            nombre: "Pedro".to_string(),
            roles: roles.iter().map(|r| r.to_string()).collect(),
            debe_cambiar_clave: false,
        }
    }

    fn orden(tecnico: Option<&str>) -> OrdenPanel {
        OrdenPanel {
            codigo: "ORD000001".to_string(),
            cliente: "JUAN".to_string(),
            telefono: "987654321".to_string(),
            servicio: "Formateo".to_string(),
            equipo: None,
            problema: "No enciende".to_string(),
            fecha_cita: "2026-11-09 15:00".to_string(),
            estado_codigo: "CIT".to_string(),
            estado_nombre: "Cita agendada".to_string(),
            tecnico_codigo: tecnico.map(|t| t.to_string()),
            tecnico_nombre: None,
            diagnostico: None,
            costo: None,
        }
    }

    #[test]
    fn el_alcance_depende_del_rol() {
        assert!(matches!(alcance_de(&usuario(&["ADM"])), Some(Alcance::Todas)));
        assert!(matches!(alcance_de(&usuario(&["ADM", "TEC"])), Some(Alcance::Todas)));
        assert!(matches!(alcance_de(&usuario(&["TEC"])), Some(Alcance::Propias(c)) if c == "USU000001"));
        assert!(alcance_de(&usuario(&["VEN"])).is_none());
        assert!(alcance_de(&usuario(&[])).is_none());
    }

    #[test]
    fn el_tecnico_solo_ve_sus_ordenes() {
        let propias = Alcance::Propias("USU000001".to_string());
        assert!(propias.permite(&orden(Some("USU000001"))));
        assert!(!propias.permite(&orden(Some("USU000002"))));
        assert!(!propias.permite(&orden(None)));
        assert!(Alcance::Todas.permite(&orden(None)));
        assert_eq!(propias.tecnico(), Some("USU000001"));
        assert_eq!(Alcance::Todas.tecnico(), None);
    }

    #[test]
    fn avanzar_exige_tecnico_y_transicion_valida() {
        assert!(revisar_cambio("CIT", "Cita agendada", true, "REC").is_ok());
        assert!(revisar_cambio("CIT", "Cita agendada", false, "REC").is_err()); // sin técnico
        assert!(revisar_cambio("CIT", "Cita agendada", false, "CAN").is_ok()); // cancelar siempre se puede
        assert!(revisar_cambio("CIT", "Cita agendada", true, "LIS").is_err()); // salta pasos
        assert!(revisar_cambio("ENT", "Entregado", true, "CAN").is_err()); // ya terminó
        assert!(revisar_cambio("REV", "En revisión", true, "XXX").is_err()); // estado inventado
    }

    #[test]
    fn notas() {
        assert_eq!(revisar_nota(None), Ok(None));
        assert_eq!(revisar_nota(Some("   ".to_string())), Ok(None));
        assert_eq!(
            revisar_nota(Some("  Cambié   la pasta\ntérmica ".to_string())),
            Ok(Some("Cambié la pasta térmica".to_string()))
        );
        assert!(revisar_nota(Some("a".repeat(301))).is_err());
        assert!(revisar_nota(Some("a".repeat(300))).is_ok());
    }

    #[test]
    fn diagnostico_y_costo() {
        let entrada = |d: Option<&str>, c: Option<&str>| EntradaDiagnostico {
            diagnostico: d.map(|t| t.to_string()),
            costo: c.map(|t| t.to_string()),
        };
        assert_eq!(
            revisar_diagnostico(entrada(Some("  Falla   la fuente "), Some("S/ 80,5"))),
            Ok((Some("Falla la fuente".to_string()), Some("80.50".to_string())))
        );
        assert_eq!(revisar_diagnostico(entrada(None, None)), Ok((None, None)));
        assert_eq!(revisar_diagnostico(entrada(Some("  "), Some(""))), Ok((None, None)));
        assert!(revisar_diagnostico(entrada(Some("ab"), None)).is_err());
        assert!(revisar_diagnostico(entrada(Some(&"a".repeat(501)), None)).is_err());
        assert!(revisar_diagnostico(entrada(None, Some("mucho"))).is_err());
    }

    #[test]
    fn avisos_por_sms() {
        let recibido = mensaje_de_aviso("REC", "ORD000001", "Formateo", None).unwrap();
        assert!(recibido.contains("ORD000001") && recibido.contains("Formateo"));
        let listo = mensaje_de_aviso("LIS", "ORD000001", "Formateo", Some("120.00")).unwrap();
        assert!(listo.contains("S/ 120.00") && listo.contains("listo"));
        assert!(!mensaje_de_aviso("LIS", "ORD000001", "Formateo", None).unwrap().contains("Costo"));
        assert!(mensaje_de_aviso("CAN", "ORD000001", "Formateo", None).is_some());
        assert!(mensaje_de_aviso("REV", "ORD000001", "Formateo", None).is_none());
        assert!(mensaje_de_aviso("ENT", "ORD000001", "Formateo", None).is_none());
    }
}
