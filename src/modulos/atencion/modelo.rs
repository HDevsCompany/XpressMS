// modelo.rs (atencion): lo que el panel ve de la atención de Juno: indicadores, conversaciones, clientes y el tablero.

use serde::Serialize;
use sqlx::FromRow;

// Los números crudos de un periodo (una sola fila de la base de datos).
#[derive(FromRow)]
pub struct ResumenCrudo {
    pub conversaciones: i64,   // conversaciones en las que la persona escribió al menos un mensaje
    pub con_intervencion: i64, // las que pidieron hablar con una persona del equipo
    pub valoradas: i64,        // las que dejaron una nota de 1 a 5
    pub nota_media: Option<f64>,
    pub satisfechas: i64, // notas de 4 o 5
    pub registros: i64,
    pub consultas: i64,
    pub citas: i64,
    pub apartados: i64,
    pub derivadas: i64,
    pub abandonadas: i64, // sin resultado y sin actividad por más de 30 minutos
}

// Cuántas conversaciones recibieron cada nota (1 a 5).
#[derive(FromRow, Serialize)]
pub struct NotaConteo {
    pub nota: i32,
    pub total: i64,
}

// Un día de la serie: cuántas conversaciones hubo y cuántas terminaron en cita o apartado.
#[derive(FromRow, Serialize)]
pub struct DiaConteo {
    pub dia: String, // "2026-11-09"
    pub total: i64,
    pub convertidas: i64,
}

// Lo que recibe la pantalla de indicadores: los números y los porcentajes ya calculados (con 1 decimal).
#[derive(Serialize)]
pub struct Indicadores {
    pub desde: String,
    pub hasta: String,
    pub conversaciones: i64,
    pub tiempo_respuesta_seg: Option<f64>, // lo que tarda Juno en responder, en promedio
    pub sin_intervencion: i64,
    pub con_intervencion: i64,
    pub sin_intervencion_pct: Option<f64>, // % resuelto sin ayuda de una persona
    pub valoradas: i64,
    pub nota_media: Option<f64>,
    pub satisfechas: i64,
    pub satisfaccion_pct: Option<f64>, // % de notas 4 o 5 entre las valoradas
    pub registros: i64,
    pub consultas: i64,
    pub citas: i64,
    pub apartados: i64,
    pub derivadas: i64,
    pub abandonadas: i64,
    pub conversion_pct: Option<f64>, // % de conversaciones que terminaron en cita o apartado
    pub notas: Vec<NotaConteo>,
    pub dias: Vec<DiaConteo>,
}

// Una conversación en la lista del panel.
#[derive(FromRow, Serialize)]
pub struct ConversacionPanel {
    pub codigo: String,
    pub titulo: String,
    pub cliente: String,  // nombre del cliente; vacío si no se identificó
    pub telefono: String, // para que el personal pueda responderle; vacío si no se identificó
    pub resultado: String, // consulta, registro, cita, apartado, derivada o vacío
    pub valoracion: Option<i16>,
    pub comentario: String,
    pub pidio_persona: bool,
    pub pidio_fecha: String,     // cuándo pidió hablar con una persona
    pub atendida_fecha: String,  // cuándo se atendió; vacío si sigue pendiente
    pub atendio: String,         // quién la atendió
    pub inicio: String,          // "2026-11-09 15:04"
    pub actividad: String,       // última actividad
    pub mensajes: i64,
}

// Un mensaje de una conversación.
#[derive(FromRow, Serialize)]
pub struct MensajeVista {
    pub emisor: String, // 'P' persona, 'A' Juno
    pub texto: String,
    pub hora: String, // "15:04"
}

// Un cliente en la lista del panel.
#[derive(FromRow, Serialize)]
pub struct ClientePanel {
    pub codigo: String,
    pub tipo_documento: String, // "DNI", "RUC"...
    pub documento: String,
    pub nombre: String,
    pub telefono: String,
    pub telefono_verificado: bool,
    pub correo: String,
    pub registro: String, // "2026-11-09"
    pub ordenes: i64,
    pub apartados: i64,
    pub conversaciones: i64,
}

// El tablero de inicio del panel. Cada dato es opcional: solo llega lo que el rol de la persona puede ver.
#[derive(Serialize, Default)]
pub struct Tablero {
    pub citas_hoy: Option<i64>,           // citas de hoy (el técnico: solo las suyas)
    pub ordenes_en_curso: Option<i64>,    // órdenes que aún no se entregan ni se cancelan
    pub ordenes_por_recoger: Option<i64>, // «Listo para recoger»
    pub apartados_pendientes: Option<i64>,
    pub apartados_por_vencer: Option<i64>, // vencen en las próximas 24 horas
    pub productos_stock_bajo: Option<i64>, // 2 unidades o menos
    pub personas_esperando: Option<i64>,   // conversaciones que pidieron hablar con una persona y siguen sin atender
}
