// repositorio_gestion.rs (catalogo): el SQL que ESCRIBE (altas, cambios y bajas) categorías y productos,
// más la lista de categorías del panel. Aquí no se decide nada: las reglas están en gestion.rs.
//
// "Eliminar" nunca borra la fila: pone Estado = 'E'. Los apartados conservan su historial.
// Los nombres repetidos los frena la base con índices únicos entre registros activos (08_catalogo.sql);
// aquí se reconoce ese error y se convierte en Resultado::NombreRepetido.

use sqlx::error::ErrorKind;
use sqlx::PgPool;

use super::apartados::PENDIENTE;
use super::modelo::{CaracteristicaPanel, CategoriaPanel, FichaPanel, ImagenPanel, Resultado};
use crate::modulos::comun::codigos::generar_codigo;
use super::validaciones::DatosProducto;

// ¿El error de la base es "ya existe un registro con ese valor único"?
fn es_nombre_repetido(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .is_some_and(|e| matches!(e.kind(), ErrorKind::UniqueViolation))
}

// ---------------------------------------------------------------------------------------------
// Categorías
// ---------------------------------------------------------------------------------------------

// Las categorías activas con cuántos productos activos tiene cada una.
pub async fn listar_categorias(pool: &PgPool) -> Result<Vec<CategoriaPanel>, sqlx::Error> {
    sqlx::query_as::<_, CategoriaPanel>(
        "select c.CategoriasCodigo::text as codigo, c.CategoriasNombre as nombre, \
                (select count(*) from Catalogo.Productos p \
                 where p.ProductosCategoria = c.CategoriasCodigo and p.ProductosEstado = 'A')::bigint as productos \
         from Catalogo.Categorias c \
         where c.CategoriasEstado = 'A' \
         order by c.CategoriasNombre",
    )
    .fetch_all(pool)
    .await
}

pub async fn crear_categoria(
    pool: &PgPool,
    codigo: &str,
    nombre: &str,
) -> Result<Resultado, sqlx::Error> {
    let resultado = sqlx::query(
        "insert into Catalogo.Categorias (CategoriasCodigo, CategoriasNombre) values ($1, $2)",
    )
    .bind(codigo)
    .bind(nombre)
    .execute(pool)
    .await;
    match resultado {
        Ok(_) => Ok(Resultado::Hecho),
        Err(error) if es_nombre_repetido(&error) => Ok(Resultado::NombreRepetido),
        Err(error) => Err(error),
    }
}

pub async fn renombrar_categoria(
    pool: &PgPool,
    codigo: &str,
    nombre: &str,
) -> Result<Resultado, sqlx::Error> {
    let resultado = sqlx::query(
        "update Catalogo.Categorias set CategoriasNombre = $2 \
         where CategoriasCodigo = $1 and CategoriasEstado = 'A'",
    )
    .bind(codigo)
    .bind(nombre)
    .execute(pool)
    .await;
    match resultado {
        Ok(filas) if filas.rows_affected() == 0 => Ok(Resultado::NoEncontrado),
        Ok(_) => Ok(Resultado::Hecho),
        Err(error) if es_nombre_repetido(&error) => Ok(Resultado::NombreRepetido),
        Err(error) => Err(error),
    }
}

// Solo se elimina una categoría sin productos activos (si los tiene, devuelve EnUso).
pub async fn eliminar_categoria(pool: &PgPool, codigo: &str) -> Result<Resultado, sqlx::Error> {
    let filas = sqlx::query(
        "update Catalogo.Categorias set CategoriasEstado = 'E' \
         where CategoriasCodigo = $1 and CategoriasEstado = 'A' \
           and not exists (select 1 from Catalogo.Productos p \
                           where p.ProductosCategoria = $1 and p.ProductosEstado = 'A')",
    )
    .bind(codigo)
    .execute(pool)
    .await?;
    if filas.rows_affected() > 0 {
        return Ok(Resultado::Hecho);
    }
    // No se eliminó: o no existe, o tiene productos.
    let (existe,): (bool,) = sqlx::query_as(
        "select exists (select 1 from Catalogo.Categorias \
                        where CategoriasCodigo = $1 and CategoriasEstado = 'A')",
    )
    .bind(codigo)
    .fetch_one(pool)
    .await?;
    Ok(if existe { Resultado::EnUso } else { Resultado::NoEncontrado })
}

// ---------------------------------------------------------------------------------------------
// Productos (la lista para el panel está en repositorio.rs: listar_productos)
// ---------------------------------------------------------------------------------------------

// "$5::text::numeric": el precio viaja como texto y la base lo convierte a número.
// El INSERT sale de un SELECT sobre la categoría: si la categoría no existe o fue eliminada, no inserta nada.
pub async fn crear_producto(
    pool: &PgPool,
    codigo: &str,
    datos: &DatosProducto,
) -> Result<Resultado, sqlx::Error> {
    let resultado = sqlx::query(
        "insert into Catalogo.Productos \
            (ProductosCodigo, ProductosCategoria, ProductosNombre, ProductosDescripcion, \
             ProductosPrecio, ProductosStock) \
         select $1, c.CategoriasCodigo, $3, $4, $5::text::numeric, $6 \
         from Catalogo.Categorias c \
         where c.CategoriasCodigo = $2 and c.CategoriasEstado = 'A'",
    )
    .bind(codigo)
    .bind(&datos.categoria)
    .bind(&datos.nombre)
    .bind(&datos.descripcion)
    .bind(&datos.precio)
    .bind(datos.stock)
    .execute(pool)
    .await;
    match resultado {
        Ok(filas) if filas.rows_affected() == 0 => Ok(Resultado::CategoriaInvalida),
        Ok(_) => Ok(Resultado::Hecho),
        Err(error) if es_nombre_repetido(&error) => Ok(Resultado::NombreRepetido),
        Err(error) => Err(error),
    }
}

pub async fn actualizar_producto(
    pool: &PgPool,
    codigo: &str,
    datos: &DatosProducto,
) -> Result<Resultado, sqlx::Error> {
    let resultado = sqlx::query(
        "update Catalogo.Productos p \
         set ProductosCategoria = c.CategoriasCodigo, ProductosNombre = $3, ProductosDescripcion = $4, \
             ProductosPrecio = $5::text::numeric, ProductosStock = $6, ProductosFechaActualizacion = now() \
         from Catalogo.Categorias c \
         where p.ProductosCodigo = $1 and p.ProductosEstado = 'A' \
           and c.CategoriasCodigo = $2 and c.CategoriasEstado = 'A'",
    )
    .bind(codigo)
    .bind(&datos.categoria)
    .bind(&datos.nombre)
    .bind(&datos.descripcion)
    .bind(&datos.precio)
    .bind(datos.stock)
    .execute(pool)
    .await;
    match resultado {
        Ok(filas) if filas.rows_affected() > 0 => Ok(Resultado::Hecho),
        Ok(_) => {
            // No se cambió nada: o el producto no existe, o la categoría elegida ya no es válida.
            let (existe,): (bool,) = sqlx::query_as(
                "select exists (select 1 from Catalogo.Productos \
                                where ProductosCodigo = $1 and ProductosEstado = 'A')",
            )
            .bind(codigo)
            .fetch_one(pool)
            .await?;
            Ok(if existe { Resultado::CategoriaInvalida } else { Resultado::NoEncontrado })
        }
        Err(error) if es_nombre_repetido(&error) => Ok(Resultado::NombreRepetido),
        Err(error) => Err(error),
    }
}

// Solo se elimina un producto sin apartados pendientes (si los tiene, devuelve EnUso).
pub async fn eliminar_producto(pool: &PgPool, codigo: &str) -> Result<Resultado, sqlx::Error> {
    let filas = sqlx::query(
        "update Catalogo.Productos set ProductosEstado = 'E', ProductosFechaActualizacion = now() \
         where ProductosCodigo = $1 and ProductosEstado = 'A' \
           and not exists (select 1 from Catalogo.Reservas r \
                           where r.ReservasProducto = $1 and r.ReservasEstadoReserva = $2)",
    )
    .bind(codigo)
    .bind(PENDIENTE)
    .execute(pool)
    .await?;
    if filas.rows_affected() > 0 {
        return Ok(Resultado::Hecho);
    }
    let (existe,): (bool,) = sqlx::query_as(
        "select exists (select 1 from Catalogo.Productos \
                        where ProductosCodigo = $1 and ProductosEstado = 'A')",
    )
    .bind(codigo)
    .fetch_one(pool)
    .await?;
    Ok(if existe { Resultado::EnUso } else { Resultado::NoEncontrado })
}

// ---------------------------------------------------------------------------------------------
// Ficha del producto (características e imágenes)
// ---------------------------------------------------------------------------------------------

// La ficha tal como está guardada, para editarla. None si el producto no existe o fue eliminado.
pub async fn obtener_ficha(pool: &PgPool, producto: &str) -> Result<Option<FichaPanel>, sqlx::Error> {
    let existe: Option<(String,)> = sqlx::query_as(
        "select ProductosCodigo::text from Catalogo.Productos where ProductosCodigo = $1 and ProductosEstado = 'A'",
    )
    .bind(producto)
    .fetch_optional(pool)
    .await?;
    if existe.is_none() {
        return Ok(None);
    }
    let caracteristicas = sqlx::query_as::<_, CaracteristicaPanel>(
        "select CaracteristicasGrupo as grupo, CaracteristicasTitulo as titulo, \
                CaracteristicasValor as valor, CaracteristicasIcono as icono \
         from Catalogo.Caracteristicas \
         where CaracteristicasProducto = $1 and CaracteristicasEstado = 'A' \
         order by CaracteristicasOrden, CaracteristicasTitulo",
    )
    .bind(producto)
    .fetch_all(pool)
    .await?;
    let imagenes = sqlx::query_as::<_, ImagenPanel>(
        "select ImagenesEtiqueta as etiqueta, ImagenesUrl as url \
         from Catalogo.Imagenes \
         where ImagenesProducto = $1 and ImagenesEstado = 'A' \
         order by ImagenesOrden",
    )
    .bind(producto)
    .fetch_all(pool)
    .await?;
    Ok(Some(FichaPanel { caracteristicas, imagenes }))
}

// Reemplaza TODA la ficha del producto por la que llega (ya revisada), en una sola transacción: o se guarda
// completa o no se toca nada. El orden en que vienen es el orden en que se muestran.
pub async fn guardar_ficha(
    pool: &PgPool,
    producto: &str,
    ficha: &FichaPanel,
) -> Result<Resultado, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let existe: Option<(String,)> = sqlx::query_as(
        "select ProductosCodigo::text from Catalogo.Productos \
         where ProductosCodigo = $1 and ProductosEstado = 'A' for update",
    )
    .bind(producto)
    .fetch_optional(&mut *tx)
    .await?;
    if existe.is_none() {
        return Ok(Resultado::NoEncontrado);
    }

    sqlx::query("delete from Catalogo.Caracteristicas where CaracteristicasProducto = $1")
        .bind(producto)
        .execute(&mut *tx)
        .await?;
    sqlx::query("delete from Catalogo.Imagenes where ImagenesProducto = $1")
        .bind(producto)
        .execute(&mut *tx)
        .await?;

    for (orden, c) in ficha.caracteristicas.iter().enumerate() {
        sqlx::query(
            "insert into Catalogo.Caracteristicas \
                (CaracteristicasCodigo, CaracteristicasProducto, CaracteristicasGrupo, CaracteristicasTitulo, \
                 CaracteristicasValor, CaracteristicasIcono, CaracteristicasOrden) \
             values ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(generar_codigo())
        .bind(producto)
        .bind(&c.grupo)
        .bind(&c.titulo)
        .bind(&c.valor)
        .bind(&c.icono)
        .bind(orden as i32)
        .execute(&mut *tx)
        .await?;
    }
    for (orden, i) in ficha.imagenes.iter().enumerate() {
        sqlx::query(
            "insert into Catalogo.Imagenes \
                (ImagenesCodigo, ImagenesProducto, ImagenesEtiqueta, ImagenesUrl, ImagenesOrden) \
             values ($1, $2, $3, $4, $5)",
        )
        .bind(generar_codigo())
        .bind(producto)
        .bind(&i.etiqueta)
        .bind(&i.url)
        .bind(orden as i32)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(Resultado::Hecho)
}
