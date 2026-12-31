//! Nombres de carpetas del servidor: codificación (UTF-7 modificado), papel de cada una y los bloques de Archivos.
use base64::{alphabet, engine::{general_purpose::NO_PAD, GeneralPurpose}, Engine};

pub const BLOQUES: [&str; 3] = ["Clientes", "Casos", "Varios"];

const IMAP: GeneralPurpose = GeneralPurpose::new(&alphabet::IMAP_MUTF7, NO_PAD);

/// Texto normal a nombre IMAP (RFC 3501, 5.1.3).
pub fn codificar(s: &str) -> String {
    let mut sale = String::new();
    let mut lote: Vec<u8> = vec![];
    let cerrar = |lote: &mut Vec<u8>, sale: &mut String| {
        if !lote.is_empty() {
            sale.push('&');
            sale.push_str(&IMAP.encode(&lote));
            sale.push('-');
            lote.clear();
        }
    };
    for c in s.chars() {
        if (' '..='~').contains(&c) {
            cerrar(&mut lote, &mut sale);
            sale.push(c);
            if c == '&' {
                sale.push('-');
            }
        } else {
            let mut b = [0u16; 2];
            for u in c.encode_utf16(&mut b) {
                lote.extend(u.to_be_bytes());
            }
        }
    }
    cerrar(&mut lote, &mut sale);
    sale
}

/// Nombre IMAP a texto normal; si no es válido se devuelve igual.
pub fn descifrar(s: &str) -> String {
    let mut sale = String::new();
    let mut resto = s;
    while let Some(i) = resto.find('&') {
        sale.push_str(&resto[..i]);
        let Some(f) = resto[i..].find('-') else { return s.into() };
        let dentro = &resto[i + 1..i + f];
        if dentro.is_empty() {
            sale.push('&');
        } else {
            let Ok(b) = IMAP.decode(dentro) else { return s.into() };
            let u: Vec<u16> = b.chunks_exact(2).map(|p| u16::from_be_bytes([p[0], p[1]])).collect();
            sale.push_str(&String::from_utf16_lossy(&u));
        }
        resto = &resto[i + f + 1..];
    }
    sale + resto
}

/// Dovecot (el servidor de Spaceship) puede rechazar estos signos en un nombre, como en "S.A. de C.V.": se guardan con un gemelo.
const GEMELOS: [(char, char); 3] = [('.', '\u{2024}'), ('/', '\u{2215}'), ('\\', '\u{29f5}')];

pub fn proteger(nombre: &str) -> String {
    GEMELOS.iter().fold(nombre.to_string(), |n, (a, b)| n.replace(*a, &b.to_string()))
}
pub fn mostrar(nombre: &str) -> String {
    GEMELOS.iter().fold(nombre.to_string(), |n, (a, b)| n.replace(*b, &a.to_string()))
}

pub fn nombre_valido(n: &str) -> Result<String, String> {
    let n = n.split_whitespace().collect::<Vec<_>>().join(" ");
    if n.is_empty() {
        return Err("Escriba un nombre para la carpeta.".into());
    }
    if n.chars().count() > 80 {
        return Err("El nombre es demasiado largo (máximo 80 letras).".into());
    }
    if n.chars().any(|c| c.is_control() || "*%\"".contains(c)) {
        return Err("El nombre no puede llevar los signos * % \".".into());
    }
    Ok(n)
}

/// Papel de una carpeta por su nombre, cuando el servidor no lo indica.
pub fn papel_por_nombre(hoja: &str) -> Option<&'static str> {
    Some(match hoja.to_lowercase().as_str() {
        "sent" | "sent items" | "sent messages" | "sent mail" | "enviados" | "elementos enviados" => "enviados",
        "drafts" | "draft" | "borradores" => "borradores",
        "spam" | "junk" | "junk e-mail" | "junk email" | "bulk mail" | "correo no deseado" => "spam",
        "trash" | "deleted" | "deleted items" | "deleted messages" | "papelera" => "papelera",
        _ => return None,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn ida_y_vuelta() {
        for n in ["Clientes", "José Isaí Muñoz", "Pérez & Compañía", "Año 2026", "日本", "a&b", "📁 Recibos"] {
            assert_eq!(descifrar(&codificar(n)), n);
        }
        assert_eq!(codificar("Año"), "A&APE-o");
        assert_eq!(descifrar("roto&xx"), "roto&xx");
    }
    #[test]
    fn separador_dentro_del_nombre() {
        let p = proteger("Inversiones S.A. de C.V.");
        assert!(!p.contains('.'));
        assert_eq!(mostrar(&p), "Inversiones S.A. de C.V.");
    }
    #[test]
    fn nombres() {
        assert_eq!(nombre_valido("  Ana   Ejemplo ").unwrap(), "Ana Ejemplo");
        assert!(nombre_valido(" ").is_err());
        assert!(nombre_valido("a*b").is_err());
    }
}
