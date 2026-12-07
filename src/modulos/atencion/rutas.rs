// rutas.rs (atencion): las "puertas" con las que el panel ve la atención de Juno.
// Solo reciben la petición, comprueban el rol, llaman al repositorio y devuelven JSON. TODAS exigen sesión.
//
//   GET  /panel/api/indicadores?desde=AAAA-MM-DD&hasta=AAAA-MM-DD   los indicadores del proyecto (solo Administrador)
//   GET  /panel/api/conversaciones?filtro=pendientes&q=texto         conversaciones (Administrador y Vendedor)
//   GET  /panel/api/conversaciones/{codigo}                          los mensajes de una conversación
//   POST /panel/api/conversaciones/{codigo}/atender                  «ya atendí a esta persona»
//   GET  /panel/api/clientes?q=texto                                 los clientes registrados (Administrador y Vendedor)
//   GET  /panel/api/resumen                                          el tablero de inicio (cada rol ve lo suyo)

use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use sqlx::PgPool;

use super::modelo::{Indicadores, Tablero};
use super::repositorio;
use crate::modulos::acceso::personal::modelo::UsuarioActual;
use crate::modulos::acceso::personal::roles::{tiene_algun_rol, ROL_ADMIN, ROL_TECNICO, ROL_VENDEDOR};
use crate::modulos::acceso::personal::sesion::{exigir_rol, PersonalAutenticado};
use crate::modulos::comun::fechas;
use crate::modulos::servicio_tecnico::rutas::{con_mensaje, error_interno};

// Cuántos días puede abarcar como máximo una consulta de indicadores.
const MAX_DIAS_PERIODO: i64 = 366;
// Cuántos días mira por defecto la pantalla de indicadores.
const DIAS_POR_DEFECTO: i64 = 30;

pub fn rutas() -> Router<PgPool> {
    Router::new()
        .route("/panel/api/indicadores", get(indicadores))
        .route("/panel/api/conversaciones", get(conversaciones))
        .route("/panel/api/conversaciones/{codigo}", get(mensajes_de_conversacion))
        .route("/panel/api/conversaciones/{codigo}/atender", post(atender))
        .route("/panel/api/clientes", get(clientes))
        .route("/panel/api/resumen", get(resumen))
}

fn solo_admin(usuario: &UsuarioActual) -> Result<(), Response> {
    exigir_rol(usuario, &[ROL_ADMIN]).map_err(|codigo| codigo.into_response())
}

fn solo_atencion(usuario: &UsuarioActual) -> Result<(), Response> {
    exigir_rol(usuario, &[ROL_ADMIN, ROL_VENDEDOR]).map_err(|codigo| codigo.into_response())
}

fn sin_cache<T: serde::Serialize>(datos: T) -> Response {
    ([(header::CACHE_CONTROL, "no-store")], Json(datos)).into_response()
}

// Un porcentaje con un decimal (None si no hay con qué calcularlo).
pub fn porcentaje(parte: i64, total: i64) -> Option<f64> {
    if total <= 0 {
        None
    } else {
        Some((parte as f64 * 1000.0 / total as f64).round() / 10.0)
    }
}

fn redondear(valor: f64, decimales: i32) -> f64 {
    let factor = 10f64.powi(decimales);
    (valor * factor).round() / factor
}

// Revisa el periodo pedido y devuelve (desde, hasta) como texto «AAAA-MM-DD». Sin datos: los últimos 30 días hasta hoy (hora de Lima).
pub fn periodo(desde: Option<&str>, hasta: Option<&str>) -> Result<(String, String), &'static str> {
    let hoy = fechas::ahora_lima().fecha;
    let hasta_fecha = match hasta.filter(|t| !t.is_empty()) {
        Some(texto) => fechas::desde_iso(texto).ok_or("La fecha «hasta» no es válida.")?,
        None => hoy,
    };
    let desde_fecha = match desde.filter(|t| !t.is_empty()) {
        Some(texto) => fechas::desde_iso(texto).ok_or("La fecha «desde» no es válida.")?,
        None => fechas::sumar_dias(hasta_fecha, -(DIAS_POR_DEFECTO - 1)),
    };
    let dias = fechas::a_dias(hasta_fecha) - fechas::a_dias(desde_fecha);
    if dias < 0 {
        return Err("La fecha «desde» no puede ser posterior a «hasta».");
    }
    if dias >= MAX_DIAS_PERIODO {
        return Err("El periodo no puede pasar de un año.");
    }
    Ok((fechas::iso(desde_fecha), fechas::iso(hasta_fecha)))
}

// ---------- Indicadores ----------

#[derive(Deserialize)]
struct ConsultaPeriodo {
    desde: Option<String>,
    hasta: Option<String>,
}

async fn indicadores(
    State(pool): State<PgPool>,
    PersonalAutenticado(usuario): PersonalAutenticado,
    Query(consulta): Query<ConsultaPeriodo>,
) -> Response {
    if let Err(rechazo) = solo_admin(&usuario) {
        return rechazo;
    }
    let (desde, hasta) = match periodo(consulta.desde.as_deref(), consulta.hasta.as_deref()) {
        Ok(par) => par,
        Err(mensaje) => return con_mensaje(StatusCode::BAD_REQUEST, mensaje.to_string()),
    };

    let crudo = match repositorio::resumen(&pool, &desde, &hasta).await {
        Ok(crudo) => crudo,
        Err(error) => return error_interno(error),
    };
    let tiempo = match repositorio::tiempo_respuesta(&pool, &desde, &hasta).await {
        Ok(tiempo) => tiempo,
        Err(error) => return error_interno(error),
    };
    let notas = match repositorio::notas(&pool, &desde, &hasta).await {
        Ok(notas) => notas,
        Err(error) => return error_interno(error),
    };
    let dias = match repositorio::por_dia(&pool, &desde, &hasta).await {
        Ok(dias) => dias,
        Err(error) => return error_interno(error),
    };

    let sin_intervencion = crudo.conversaciones - crudo.con_intervencion;
    sin_cache(Indicadores {
        desde,
        hasta,
        conversaciones: crudo.conversaciones,
        tiempo_respuesta_seg: tiempo.map(|t| redondear(t, 2)),
        sin_intervencion,
        con_intervencion: crudo.con_intervencion,
        sin_intervencion_pct: porcentaje(sin_intervencion, crudo.conversaciones),
        valoradas: crudo.valoradas,
        nota_media: crudo.nota_media.map(|n| redondear(n, 2)),
        satisfechas: crudo.satisfechas,
        satisfaccion_pct: porcentaje(crudo.satisfechas, crudo.valoradas),
        registros: crudo.registros,
        consultas: crudo.consultas,
        citas: crudo.citas,
        apartados: crudo.apartados,
        derivadas: crudo.derivadas,
        abandonadas: crudo.abandonadas,
        conversion_pct: porcentaje(crudo.citas + crudo.apartados, crudo.conversaciones),
        notas,
        dias,
    })
}

// ---------- Conversaciones ----------

#[derive(Deserialize)]
struct ConsultaConversaciones {
    filtro: Option<String>,
    q: Option<String>,
}

// Recorta lo que se escribe en el buscador: sin espacios de más y con un largo razonable.
fn limpiar_busqueda(texto: Option<&str>) -> String {
    texto.unwrap_or("").trim().chars().take(60).collect()
}

async fn conversaciones(
    State(pool): State<PgPool>,
    PersonalAutenticado(usuario): PersonalAutenticado,
    Query(consulta): Query<ConsultaConversaciones>,
) -> Response {
    if let Err(rechazo) = solo_atencion(&usuario) {
        return rechazo;
    }
    let solo_pendientes = consulta.filtro.as_deref() == Some("pendientes");
    let buscar = limpiar_busqueda(consulta.q.as_deref());
    match repositorio::listar_conversaciones(&pool, solo_pendientes, &buscar).await {
        Ok(lista) => sin_cache(lista),
        Err(error) => error_interno(error),
    }
}

async fn mensajes_de_conversacion(
    State(pool): State<PgPool>,
    PersonalAutenticado(usuario): PersonalAutenticado,
    Path(codigo): Path<String>,
) -> Response {
    if let Err(rechazo) = solo_atencion(&usuario) {
        return rechazo;
    }
    match repositorio::mensajes_de(&pool, &codigo).await {
        Ok(lista) => sin_cache(lista),
        Err(error) => error_interno(error),
    }
}

async fn atender(
    State(pool): State<PgPool>,
    PersonalAutenticado(usuario): PersonalAutenticado,
    Path(codigo): Path<String>,
) -> Response {
    if let Err(rechazo) = solo_atencion(&usuario) {
        return rechazo;
    }
    match repositorio::atender_conversacion(&pool, &codigo, &usuario.codigo).await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => con_mensaje(
            StatusCode::NOT_FOUND,
            "Esa conversación ya fue atendida o no existe. Recarga la página.".to_string(),
        ),
        Err(error) => error_interno(error),
    }
}

// ---------- Clientes ----------

#[derive(Deserialize)]
struct ConsultaClientes {
    q: Option<String>,
}

async fn clientes(
    State(pool): State<PgPool>,
    PersonalAutenticado(usuario): PersonalAutenticado,
    Query(consulta): Query<ConsultaClientes>,
) -> Response {
    if let Err(rechazo) = solo_atencion(&usuario) {
        return rechazo;
    }
    let buscar = limpiar_busqueda(consulta.q.as_deref());
    match repositorio::listar_clientes(&pool, &buscar).await {
        Ok(lista) => sin_cache(lista),
        Err(error) => error_interno(error),
    }
}

// ---------- Tablero ----------

async fn resumen(
    State(pool): State<PgPool>,
    PersonalAutenticado(usuario): PersonalAutenticado,
) -> Response {
    if let Err(codigo) = exigir_rol(&usuario, &[ROL_ADMIN, ROL_TECNICO, ROL_VENDEDOR]) {
        return codigo.into_response();
    }
    let mut tablero = Tablero::default();
    let es_admin = tiene_algun_rol(&usuario.roles, &[ROL_ADMIN]);

    // Servicio técnico: el Administrador ve todo; el Técnico, solo lo asignado a él.
    if es_admin || tiene_algun_rol(&usuario.roles, &[ROL_TECNICO]) {
        let tecnico = if es_admin { None } else { Some(usuario.codigo.as_str()) };
        if let Err(error) = repositorio::tablero_servicio(&pool, tecnico, &mut tablero).await {
            return error_interno(error);
        }
    }
    // Ventas y atención: Administrador y Vendedor.
    if tiene_algun_rol(&usuario.roles, &[ROL_ADMIN, ROL_VENDEDOR]) {
        if let Err(error) = repositorio::tablero_ventas(&pool, &mut tablero).await {
            return error_interno(error);
        }
    }
    sin_cache(tablero)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_porcentaje_lleva_un_decimal() {
        assert_eq!(porcentaje(1, 3), Some(33.3));
        assert_eq!(porcentaje(2, 3), Some(66.7));
        assert_eq!(porcentaje(5, 5), Some(100.0));
        assert_eq!(porcentaje(0, 0), None);
    }

    #[test]
    fn el_periodo_se_revisa() {
        assert!(periodo(Some("2026-11-01"), Some("2026-11-30")).is_ok());
        assert_eq!(periodo(Some("2026-11-30"), Some("2026-11-01")).is_err(), true);
        assert!(periodo(Some("no es fecha"), None).is_err());
        assert!(periodo(Some("2020-01-01"), Some("2026-11-01")).is_err()); // pasa de un año
        let (desde, hasta) = periodo(None, Some("2026-11-30")).unwrap();
        assert_eq!((desde.as_str(), hasta.as_str()), ("2026-11-01", "2026-11-30")); // 30 días terminando el 30
    }

    #[test]
    fn la_busqueda_se_recorta() {
        assert_eq!(limpiar_busqueda(Some("  pedro  ")), "pedro");
        assert_eq!(limpiar_busqueda(None), "");
        assert_eq!(limpiar_busqueda(Some(&"a".repeat(100))).len(), 60);
    }
}
