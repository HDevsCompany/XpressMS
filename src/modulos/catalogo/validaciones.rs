// validaciones.rs (catalogo): reglas para revisar lo que escribe el personal al crear o editar categorías
// y productos. Son funciones "puras": se prueban solas con "cargo test". La base solo guarda lo que ya pasó por aquí.

use super::modelo::{CaracteristicaPanel, FichaPanel, ImagenPanel};
use crate::modulos::servicio_tecnico::validaciones::{limpiar_texto, normalizar_precio};

const STOCK_MAXIMO: i64 = 100_000;

// Un producto ya revisado y limpio, listo para guardarse.
pub struct DatosProducto {
    pub categoria: String,
    pub nombre: String,
    pub descripcion: String,
    pub precio: String, // "1299.00"
    pub stock: i32,
}

// Nombre de una categoría: entre 2 y 60 caracteres.
pub fn validar_categoria(nombre: &str) -> Result<String, String> {
    limpiar_texto(nombre, 2, 60)
        .ok_or_else(|| "El nombre de la categoría debe tener entre 2 y 60 caracteres.".to_string())
}

// Revisa todos los campos de un producto. Si hay un error, devuelve el mensaje para mostrarle a la persona.
pub fn validar_producto(
    categoria: &str,
    nombre: &str,
    descripcion: &str,
    precio: &str,
    stock: i64,
) -> Result<DatosProducto, String> {
    let categoria = categoria.trim().to_string();
    if categoria.chars().count() != 9 {
        return Err("Elige una categoría.".to_string());
    }
    let nombre = limpiar_texto(nombre, 3, 120)
        .ok_or("El nombre del producto debe tener entre 3 y 120 caracteres.")?;
    let descripcion = limpiar_texto(descripcion, 10, 500)
        .ok_or("La descripción debe tener entre 10 y 500 caracteres.")?;
    // A diferencia de los servicios, un producto siempre tiene precio.
    let precio = normalizar_precio(precio)?.ok_or("El precio es obligatorio.")?;
    if !(0..=STOCK_MAXIMO).contains(&stock) {
        return Err("El stock debe ser un número entre 0 y 100000.".to_string());
    }
    Ok(DatosProducto {
        categoria,
        nombre,
        descripcion,
        precio,
        stock: stock as i32,
    })
}

const MAX_CARACTERISTICAS: usize = 40;
const MAX_IMAGENES: usize = 8;

// ¿La dirección de una imagen es aceptable? Solo https (una foto en internet) o «dibujo:nombre» (los dibujos
// de la plataforma). Nada de «javascript:», «data:» ni direcciones sin cifrar.
fn url_de_imagen_valida(url: &str) -> bool {
    if let Some(nombre) = url.strip_prefix("dibujo:") {
        return !nombre.is_empty()
            && nombre.len() <= 20
            && nombre.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-');
    }
    url.len() <= 300
        && url.starts_with("https://")
        && url.len() > "https://".len()
        && !url.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"' || c == '<' || c == '>')
}

// Revisa la ficha completa. Devuelve la ficha limpia (textos sin espacios repetidos, grupo en mayúsculas)
// o el mensaje para la persona.
pub fn validar_ficha(ficha: FichaPanel) -> Result<FichaPanel, String> {
    if ficha.caracteristicas.len() > MAX_CARACTERISTICAS {
        return Err(format!("Una ficha admite hasta {} características.", MAX_CARACTERISTICAS));
    }
    if ficha.imagenes.len() > MAX_IMAGENES {
        return Err(format!("La galería admite hasta {} imágenes.", MAX_IMAGENES));
    }

    let mut caracteristicas: Vec<CaracteristicaPanel> = Vec::new();
    for c in ficha.caracteristicas {
        let grupo = limpiar_texto(&c.grupo, 1, 40)
            .ok_or("El grupo de cada característica debe tener entre 1 y 40 caracteres (por ejemplo, Memoria).")?
            .to_uppercase();
        let titulo = limpiar_texto(&c.titulo, 1, 40)
            .ok_or("El título de cada característica debe tener entre 1 y 40 caracteres (por ejemplo, Capacidad).")?;
        let valor = limpiar_texto(&c.valor, 1, 120)
            .ok_or("El valor de cada característica debe tener entre 1 y 120 caracteres (por ejemplo, 16 GB).")?;
        let icono = match c.icono.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(icono)
                if icono.len() <= 20 && icono.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit()) =>
            {
                Some(icono.to_string())
            }
            Some(_) => return Err("El ícono no es válido.".to_string()),
        };
        if caracteristicas.iter().any(|otra| otra.grupo == grupo && otra.titulo.to_lowercase() == titulo.to_lowercase()) {
            return Err(format!("La característica «{} · {}» está repetida.", grupo, titulo));
        }
        caracteristicas.push(CaracteristicaPanel { grupo, titulo, valor, icono });
    }

    let mut imagenes: Vec<ImagenPanel> = Vec::new();
    for i in ficha.imagenes {
        let etiqueta = limpiar_texto(&i.etiqueta, 1, 40)
            .ok_or("La etiqueta de cada imagen debe tener entre 1 y 40 caracteres (por ejemplo, Vista lateral).")?;
        let url = i.url.trim().to_string();
        if !url_de_imagen_valida(&url) {
            return Err(
                "La dirección de cada imagen debe empezar con https:// (o ser «dibujo:nombre»).".to_string(),
            );
        }
        imagenes.push(ImagenPanel { etiqueta, url });
    }
    Ok(FichaPanel { caracteristicas, imagenes })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn categorias() {
        assert_eq!(validar_categoria("  Laptops  "), Ok("Laptops".to_string()));
        assert!(validar_categoria("a").is_err());
        assert!(validar_categoria(&"a".repeat(61)).is_err());
    }

    #[test]
    fn producto_valido_se_limpia() {
        let datos = validar_producto(
            "CAT000001",
            "  Mouse   inalámbrico  ",
            "Mouse óptico inalámbrico de 1600 DPI con receptor USB.",
            "S/ 45,5",
            12,
        )
        .ok()
        .unwrap();
        assert_eq!(datos.nombre, "Mouse inalámbrico");
        assert_eq!(datos.precio, "45.50");
        assert_eq!(datos.stock, 12);
    }

    #[test]
    fn producto_invalido() {
        let ok = |c: &str, n: &str, d: &str, p: &str, s: i64| validar_producto(c, n, d, p, s).is_ok();
        let desc = "Descripción suficientemente larga.";
        assert!(ok("CAT000001", "Mouse", desc, "45", 0)); // stock 0 es válido (agotado)
        assert!(!ok("CAT1", "Mouse", desc, "45", 1)); // categoría mal
        assert!(!ok("CAT000001", "Mo", desc, "45", 1)); // nombre corto
        assert!(!ok("CAT000001", "Mouse", "corta", "45", 1)); // descripción corta
        assert!(!ok("CAT000001", "Mouse", desc, "", 1)); // sin precio
        assert!(!ok("CAT000001", "Mouse", desc, "abc", 1)); // precio inválido
        assert!(!ok("CAT000001", "Mouse", desc, "45", -1)); // stock negativo
        assert!(!ok("CAT000001", "Mouse", desc, "45", 100_001)); // stock enorme
    }

    #[test]
    fn ficha_valida_y_limpia() {
        let ficha = FichaPanel {
            caracteristicas: vec![CaracteristicaPanel {
                grupo: " memoria ".to_string(),
                titulo: "Capacidad".to_string(),
                valor: "16   GB".to_string(),
                icono: Some("ram".to_string()),
            }],
            imagenes: vec![
                ImagenPanel { etiqueta: "Frontal".to_string(), url: "https://ejemplo.com/a.jpg".to_string() },
                ImagenPanel { etiqueta: "Lateral".to_string(), url: "dibujo:lateral".to_string() },
            ],
        };
        let limpia = validar_ficha(ficha).unwrap();
        assert_eq!(limpia.caracteristicas[0].grupo, "MEMORIA");
        assert_eq!(limpia.caracteristicas[0].valor, "16 GB");
    }

    #[test]
    fn ficha_rechaza_lo_peligroso_o_repetido() {
        let con_imagen = |url: &str| FichaPanel {
            caracteristicas: vec![],
            imagenes: vec![ImagenPanel { etiqueta: "X".to_string(), url: url.to_string() }],
        };
        assert!(validar_ficha(con_imagen("javascript:alert(1)")).is_err());
        assert!(validar_ficha(con_imagen("http://ejemplo.com/a.jpg")).is_err());
        assert!(validar_ficha(con_imagen("https://")).is_err());
        assert!(validar_ficha(con_imagen("https://a.com/x y.jpg")).is_err());
        assert!(validar_ficha(con_imagen("dibujo:LATERAL")).is_err());
        let repetida = CaracteristicaPanel {
            grupo: "A".to_string(),
            titulo: "B".to_string(),
            valor: "C".to_string(),
            icono: None,
        };
        let ficha = FichaPanel { caracteristicas: vec![repetida.clone(), repetida], imagenes: vec![] };
        assert!(validar_ficha(ficha).is_err());
    }
}
