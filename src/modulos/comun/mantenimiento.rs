// mantenimiento.rs: la limpieza periódica de la base de datos. Corre sola, en segundo plano, mientras el servidor está
// encendido: no hace falta que nadie la lance. Solo borra cosas que ya no sirven para nada:
//   - sesiones del personal vencidas hace más de un día,
//   - códigos de verificación de celular vencidos hace más de un día,
//   - conversaciones de visitantes que nunca escribieron nada, de hace más de una semana.
// Nunca toca conversaciones de clientes, órdenes, apartados ni indicadores. Si una limpieza falla, solo se deja el
// aviso en la terminal y se reintenta en la próxima vuelta.

use std::time::Duration;

use sqlx::PgPool;

// Cada cuánto se hace la limpieza, y cuánto se espera tras el arranque para no sumar trabajo al encender el servidor.
const CADA: Duration = Duration::from_secs(6 * 60 * 60);
const ESPERA_INICIAL: Duration = Duration::from_secs(90);

// Pone a trabajar la limpieza en segundo plano. Se llama una sola vez, al arrancar el servidor.
pub fn iniciar(pool: PgPool) {
    tokio::spawn(async move {
        tokio::time::sleep(ESPERA_INICIAL).await;
        loop {
            limpiar(&pool).await;
            tokio::time::sleep(CADA).await;
        }
    });
}

async fn limpiar(pool: &PgPool) {
    let tareas: [(&'static str, &'static str); 3] = [
        (
            "sesiones vencidas",
            "delete from Acceso.Sesiones where SesionesFechaExpiracion < now() - interval '1 day'",
        ),
        (
            "códigos de verificación vencidos",
            "delete from Acceso.VerificacionesTelefono \
             where VerificacionesTelefonoFechaExpiracion < now() - interval '1 day'",
        ),
        (
            "conversaciones vacías de visitantes",
            "delete from Agente.Conversaciones c \
             where c.ConversacionesCliente is null \
               and c.ConversacionesFechaInicio < now() - interval '7 days' \
               and not exists (select 1 from Agente.Mensajes m where m.MensajesConversacion = c.ConversacionesCodigo) \
               and not exists (select 1 from Acceso.VerificacionesTelefono v \
                               where v.VerificacionesTelefonoConversacion = c.ConversacionesCodigo)",
        ),
    ];
    for (nombre, sql) in tareas {
        match sqlx::query(sql).execute(pool).await {
            Ok(resultado) if resultado.rows_affected() > 0 => {
                println!("Mantenimiento: se limpiaron {} ({}).", nombre, resultado.rows_affected());
            }
            Ok(_) => {}
            Err(error) => eprintln!("Mantenimiento: no se pudo limpiar {}: {}", nombre, error),
        }
    }
}
