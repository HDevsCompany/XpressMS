// repositorio.rs (atencion): aquí están TODAS las consultas SQL de los indicadores, las conversaciones, los clientes y el tablero.
// Solo LEEN (y marcan una conversación como atendida). Las horas se muestran en hora de Lima.

use sqlx::PgPool;

use super::modelo::{
    ClientePanel, ConversacionPanel, DiaConteo, MensajeVista, NotaConteo, ResumenCrudo, Tablero,
};
use crate::modulos::servicio_tecnico::estados::{CANCELADA, ENTREGADO, LISTO};

// Las conversaciones del periodo $1..$2 (fechas «AAAA-MM-DD», hora de Lima, ambas incluidas) en las que la persona escribió algo.
// Una conversación en la que solo se vio el saludo no cuenta: no hubo atención.
macro_rules! del_periodo {
    () => {
        "from Agente.Conversaciones c \
         where c.ConversacionesFechaInicio >= ($1::date)::timestamp at time zone 'America/Lima' \
           and c.ConversacionesFechaInicio < (($2::date + 1)::timestamp at time zone 'America/Lima') \
           and exists (select 1 from Agente.Mensajes m \
                       where m.MensajesConversacion = c.ConversacionesCodigo and m.MensajesEmisor = 'P') "
    };
}

// ---------- Indicadores ----------

pub async fn resumen(pool: &PgPool, desde: &str, hasta: &str) -> Result<ResumenCrudo, sqlx::Error> {
    sqlx::query_as::<_, ResumenCrudo>(concat!(
        "select count(*) as conversaciones, \
                count(*) filter (where c.ConversacionesIntervencionHumana = 'S') as con_intervencion, \
                count(c.ConversacionesValoracion) as valoradas, \
                avg(c.ConversacionesValoracion)::float8 as nota_media, \
                count(*) filter (where c.ConversacionesValoracion >= 4) as satisfechas, \
                count(*) filter (where c.ConversacionesResultado = 'registro') as registros, \
                count(*) filter (where c.ConversacionesResultado = 'consulta') as consultas, \
                count(*) filter (where c.ConversacionesResultado = 'cita') as citas, \
                count(*) filter (where c.ConversacionesResultado = 'apartado') as apartados, \
                count(*) filter (where c.ConversacionesResultado = 'derivada') as derivadas, \
                count(*) filter (where c.ConversacionesResultado is null \
                                   and c.ConversacionesFechaActividad < now() - interval '30 minutes') as abandonadas ",
        del_periodo!()
    ))
    .bind(desde)
    .bind(hasta)
    .fetch_one(pool)
    .await
}

// Lo que tarda Juno en responder, en segundos, en promedio: desde que la persona envía un mensaje hasta que se guarda la respuesta.
pub async fn tiempo_respuesta(pool: &PgPool, desde: &str, hasta: &str) -> Result<Option<f64>, sqlx::Error> {
    sqlx::query_scalar::<_, Option<f64>>(
        "select avg(extract(epoch from (a.fecha - p.MensajesFecha)))::float8 \
         from Agente.Mensajes p \
         join Agente.Conversaciones c on c.ConversacionesCodigo = p.MensajesConversacion \
         cross join lateral (select min(m2.MensajesFecha) as fecha from Agente.Mensajes m2 \
                             where m2.MensajesConversacion = p.MensajesConversacion \
                               and m2.MensajesEmisor = 'A' and m2.MensajesFecha >= p.MensajesFecha) a \
         where p.MensajesEmisor = 'P' and a.fecha is not null \
           and c.ConversacionesFechaInicio >= ($1::date)::timestamp at time zone 'America/Lima' \
           and c.ConversacionesFechaInicio < (($2::date + 1)::timestamp at time zone 'America/Lima')",
    )
    .bind(desde)
    .bind(hasta)
    .fetch_one(pool)
    .await
}

pub async fn notas(pool: &PgPool, desde: &str, hasta: &str) -> Result<Vec<NotaConteo>, sqlx::Error> {
    sqlx::query_as::<_, NotaConteo>(concat!(
        "select c.ConversacionesValoracion::int as nota, count(*) as total ",
        del_periodo!(),
        " and c.ConversacionesValoracion is not null group by 1 order by 1"
    ))
    .bind(desde)
    .bind(hasta)
    .fetch_all(pool)
    .await
}

pub async fn por_dia(pool: &PgPool, desde: &str, hasta: &str) -> Result<Vec<DiaConteo>, sqlx::Error> {
    sqlx::query_as::<_, DiaConteo>(concat!(
        "select to_char(c.ConversacionesFechaInicio at time zone 'America/Lima', 'YYYY-MM-DD') as dia, \
                count(*) as total, \
                count(*) filter (where c.ConversacionesResultado in ('cita', 'apartado')) as convertidas ",
        del_periodo!(),
        " group by 1 order by 1"
    ))
    .bind(desde)
    .bind(hasta)
    .fetch_all(pool)
    .await
}

// ---------- Conversaciones ----------

// Las conversaciones más recientes (hasta 200). Con "solo_pendientes" salen solo las que pidieron una persona y siguen sin atender.
// "buscar" filtra por nombre o documento del cliente o por el código de la conversación (vacío = todas).
pub async fn listar_conversaciones(
    pool: &PgPool,
    solo_pendientes: bool,
    buscar: &str,
) -> Result<Vec<ConversacionPanel>, sqlx::Error> {
    sqlx::query_as::<_, ConversacionPanel>(
        "select c.ConversacionesCodigo::text as codigo, \
                coalesce(nullif(c.ConversacionesTitulo, ''), \
                         (select left(m.MensajesTexto, 50) from Agente.Mensajes m \
                          where m.MensajesConversacion = c.ConversacionesCodigo and m.MensajesEmisor = 'P' \
                          order by m.MensajesFecha, m.MensajesCodigo limit 1), 'Sin mensajes') as titulo, \
                coalesce(cli.ClientesNombreCompleto, '') as cliente, \
                coalesce(cli.ClientesTelefono, '') as telefono, \
                coalesce(c.ConversacionesResultado, '') as resultado, \
                c.ConversacionesValoracion as valoracion, \
                coalesce(c.ConversacionesValoracionComentario, '') as comentario, \
                (c.ConversacionesIntervencionHumana = 'S') as pidio_persona, \
                coalesce(to_char(c.ConversacionesIntervencionFecha at time zone 'America/Lima', 'YYYY-MM-DD HH24:MI'), '') as pidio_fecha, \
                coalesce(to_char(c.ConversacionesIntervencionAtendida at time zone 'America/Lima', 'YYYY-MM-DD HH24:MI'), '') as atendida_fecha, \
                coalesce(emp.EmpleadosNombres || ' ' || emp.EmpleadosPaterno, '') as atendio, \
                to_char(c.ConversacionesFechaInicio at time zone 'America/Lima', 'YYYY-MM-DD HH24:MI') as inicio, \
                to_char(c.ConversacionesFechaActividad at time zone 'America/Lima', 'YYYY-MM-DD HH24:MI') as actividad, \
                (select count(*) from Agente.Mensajes m where m.MensajesConversacion = c.ConversacionesCodigo) as mensajes \
         from Agente.Conversaciones c \
         left join Acceso.Clientes cli on cli.ClientesCodigo = c.ConversacionesCliente \
         left join Acceso.Usuarios u on u.UsuariosCodigo = c.ConversacionesIntervencionUsuario \
         left join Acceso.Empleados emp on emp.EmpleadosCodigo = u.UsuariosEmpleado \
         where exists (select 1 from Agente.Mensajes m where m.MensajesConversacion = c.ConversacionesCodigo and m.MensajesEmisor = 'P') \
           and ($1::boolean = false \
                or (c.ConversacionesIntervencionHumana = 'S' and c.ConversacionesIntervencionAtendida is null)) \
           and ($2::text = '' \
                or cli.ClientesNombreCompleto ilike '%' || $2::text || '%' \
                or cli.ClientesNumeroDocumento ilike $2::text || '%' \
                or c.ConversacionesCodigo ilike $2::text || '%') \
         order by (c.ConversacionesIntervencionHumana = 'S' and c.ConversacionesIntervencionAtendida is null) desc, \
                  c.ConversacionesFechaActividad desc \
         limit 200",
    )
    .bind(solo_pendientes)
    .bind(buscar)
    .fetch_all(pool)
    .await
}

// Los mensajes de una conversación, del más antiguo al más nuevo.
pub async fn mensajes_de(pool: &PgPool, codigo: &str) -> Result<Vec<MensajeVista>, sqlx::Error> {
    sqlx::query_as::<_, MensajeVista>(
        "select MensajesEmisor::text as emisor, MensajesTexto as texto, \
                to_char(MensajesFecha at time zone 'America/Lima', 'YYYY-MM-DD HH24:MI') as hora \
         from Agente.Mensajes where MensajesConversacion = $1 \
         order by MensajesFecha, MensajesCodigo",
    )
    .bind(codigo)
    .fetch_all(pool)
    .await
}

// Marca que una persona del equipo ya atendió a quien pidió hablar con alguien. Devuelve false si no había nada pendiente.
pub async fn atender_conversacion(pool: &PgPool, codigo: &str, usuario: &str) -> Result<bool, sqlx::Error> {
    let resultado = sqlx::query(
        "update Agente.Conversaciones \
         set ConversacionesIntervencionAtendida = now(), ConversacionesIntervencionUsuario = $2 \
         where ConversacionesCodigo = $1 \
           and ConversacionesIntervencionHumana = 'S' and ConversacionesIntervencionAtendida is null",
    )
    .bind(codigo)
    .bind(usuario)
    .execute(pool)
    .await?;
    Ok(resultado.rows_affected() > 0)
}

// ---------- Clientes ----------

// Los clientes activos (hasta 200), los más nuevos primero. "buscar" filtra por nombre, documento o celular (vacío = todos).
pub async fn listar_clientes(pool: &PgPool, buscar: &str) -> Result<Vec<ClientePanel>, sqlx::Error> {
    sqlx::query_as::<_, ClientePanel>(
        "select c.ClientesCodigo::text as codigo, t.TiposDocumentoNombre as tipo_documento, \
                c.ClientesNumeroDocumento as documento, c.ClientesNombreCompleto as nombre, \
                c.ClientesTelefono as telefono, (c.ClientesTelefonoVerificado is not null) as telefono_verificado, \
                coalesce(c.ClientesCorreo, '') as correo, \
                to_char(c.ClientesFechaRegistro at time zone 'America/Lima', 'YYYY-MM-DD') as registro, \
                (select count(*) from ServicioTecnico.Ordenes o where o.OrdenesCliente = c.ClientesCodigo) as ordenes, \
                (select count(*) from Catalogo.Reservas r where r.ReservasCliente = c.ClientesCodigo) as apartados, \
                (select count(*) from Agente.Conversaciones g where g.ConversacionesCliente = c.ClientesCodigo) as conversaciones \
         from Acceso.Clientes c \
         join Comun.TiposDocumento t on t.TiposDocumentoCodigo = c.ClientesTipoDocumento \
         where c.ClientesEstado = 'A' \
           and ($1::text = '' \
                or c.ClientesNombreCompleto ilike '%' || $1::text || '%' \
                or c.ClientesNumeroDocumento ilike $1::text || '%' \
                or c.ClientesTelefono ilike '%' || $1::text || '%') \
         order by c.ClientesFechaRegistro desc \
         limit 200",
    )
    .bind(buscar)
    .fetch_all(pool)
    .await
}

// ---------- Tablero ----------

async fn contar(pool: &PgPool, consulta: &'static str, tecnico: Option<&str>) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar::<_, i64>(consulta).bind(tecnico).fetch_one(pool).await
}

// Las citas y órdenes del tablero. Con "tecnico" solo cuentan las asignadas a esa persona; con None, todas.
pub async fn tablero_servicio(pool: &PgPool, tecnico: Option<&str>, tablero: &mut Tablero) -> Result<(), sqlx::Error> {
    // Los estados viajan como parámetros ($2, $3): sqlx 0.9 solo acepta consultas escritas completas en el código.
    tablero.citas_hoy = Some(
        sqlx::query_scalar::<_, i64>(
            "select count(*) from ServicioTecnico.Ordenes o \
             where (o.OrdenesFechaCita at time zone 'America/Lima')::date = (now() at time zone 'America/Lima')::date \
               and o.OrdenesEstadoOrden <> $2 and ($1::text is null or o.OrdenesTecnico::text = $1::text)",
        )
        .bind(tecnico)
        .bind(CANCELADA)
        .fetch_one(pool)
        .await?,
    );
    tablero.ordenes_en_curso = Some(
        sqlx::query_scalar::<_, i64>(
            "select count(*) from ServicioTecnico.Ordenes o \
             where o.OrdenesEstadoOrden not in ($2, $3) and ($1::text is null or o.OrdenesTecnico::text = $1::text)",
        )
        .bind(tecnico)
        .bind(ENTREGADO)
        .bind(CANCELADA)
        .fetch_one(pool)
        .await?,
    );
    tablero.ordenes_por_recoger = Some(
        sqlx::query_scalar::<_, i64>(
            "select count(*) from ServicioTecnico.Ordenes o \
             where o.OrdenesEstadoOrden = $2 and ($1::text is null or o.OrdenesTecnico::text = $1::text)",
        )
        .bind(tecnico)
        .bind(LISTO)
        .fetch_one(pool)
        .await?,
    );
    Ok(())
}

// Lo de ventas y atención: apartados, stock y personas esperando.
pub async fn tablero_ventas(pool: &PgPool, tablero: &mut Tablero) -> Result<(), sqlx::Error> {
    tablero.apartados_pendientes = Some(
        contar(
            pool,
            "select count(*) from Catalogo.Reservas r where r.ReservasEstadoReserva = 'PEN' and r.ReservasFechaVence > now() and $1::text is null",
            None,
        )
        .await?,
    );
    tablero.apartados_por_vencer = Some(
        contar(
            pool,
            "select count(*) from Catalogo.Reservas r where r.ReservasEstadoReserva = 'PEN' \
               and r.ReservasFechaVence > now() and r.ReservasFechaVence < now() + interval '24 hours' and $1::text is null",
            None,
        )
        .await?,
    );
    tablero.productos_stock_bajo = Some(
        contar(
            pool,
            "select count(*) from Catalogo.Productos p where p.ProductosEstado = 'A' and p.ProductosStock <= 2 and $1::text is null",
            None,
        )
        .await?,
    );
    tablero.personas_esperando = Some(
        contar(
            pool,
            "select count(*) from Agente.Conversaciones c where c.ConversacionesIntervencionHumana = 'S' \
               and c.ConversacionesIntervencionAtendida is null and $1::text is null",
            None,
        )
        .await?,
    );
    Ok(())
}
