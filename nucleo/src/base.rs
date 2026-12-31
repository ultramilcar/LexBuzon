//! Copia local de los correos (SQLite), una por cuenta.
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

pub type Res<T> = Result<T, String>;
pub fn e(x: rusqlite::Error) -> String {
    format!("Falló la copia local: {x}")
}

pub fn abrir(ruta: &Path) -> Res<Connection> {
    let c = Connection::open(ruta).map_err(e)?;
    c.busy_timeout(std::time::Duration::from_secs(10)).map_err(e)?;
    // secure_delete: lo que se elimina no queda legible dentro del archivo.
    c.execute_batch(
        "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON; PRAGMA secure_delete=ON;
         CREATE TABLE IF NOT EXISTS carpetas(
            id INTEGER PRIMARY KEY, servidor TEXT NOT NULL UNIQUE, nombre TEXT NOT NULL, papel TEXT NOT NULL,
            validez INTEGER, elegible INTEGER NOT NULL DEFAULT 1, huella TEXT);
         CREATE TABLE IF NOT EXISTS mensajes(
            id INTEGER PRIMARY KEY, carpeta INTEGER NOT NULL REFERENCES carpetas(id) ON DELETE CASCADE, uid INTEGER NOT NULL,
            de_nombre TEXT NOT NULL, de_correo TEXT NOT NULL, para TEXT NOT NULL, asunto TEXT NOT NULL,
            fecha INTEGER NOT NULL, visto INTEGER NOT NULL, pendiente INTEGER NOT NULL, respondido INTEGER NOT NULL,
            adjuntos INTEGER NOT NULL DEFAULT 0, tam INTEGER NOT NULL, extracto TEXT NOT NULL DEFAULT '',
            mid TEXT NOT NULL, busca TEXT NOT NULL, con_cuerpo INTEGER NOT NULL DEFAULT 0, UNIQUE(carpeta, uid));
         CREATE INDEX IF NOT EXISTS por_carpeta ON mensajes(carpeta, fecha DESC);
         CREATE TABLE IF NOT EXISTS cuerpos(id INTEGER PRIMARY KEY REFERENCES mensajes(id) ON DELETE CASCADE, crudo BLOB NOT NULL);
         CREATE TABLE IF NOT EXISTS contactos(correo TEXT PRIMARY KEY, nombre TEXT NOT NULL, veces INTEGER NOT NULL);",
    )
    .map_err(e)?;
    Ok(c)
}

#[derive(Clone, Debug)]
pub struct Carpeta {
    pub id: i64,
    pub servidor: String,
    pub nombre: String,
    pub papel: String,
    pub validez: Option<u32>,
    pub elegible: bool,
}

const CAMPOS: &str = "id,servidor,nombre,papel,validez,elegible";
fn carpeta_de(r: &rusqlite::Row) -> rusqlite::Result<Carpeta> {
    Ok(Carpeta { id: r.get(0)?, servidor: r.get(1)?, nombre: r.get(2)?, papel: r.get(3)?, validez: r.get(4)?, elegible: r.get(5)? })
}
pub fn carpetas(c: &Connection) -> Res<Vec<Carpeta>> {
    let mut s = c.prepare(&format!("SELECT {CAMPOS} FROM carpetas ORDER BY nombre COLLATE NOCASE")).map_err(e)?;
    let l = s.query_map([], carpeta_de).map_err(e)?.collect::<Result<_, _>>().map_err(e)?;
    Ok(l)
}
pub fn carpeta(c: &Connection, id: i64) -> Res<Carpeta> {
    c.query_row(&format!("SELECT {CAMPOS} FROM carpetas WHERE id=?"), [id], carpeta_de).optional().map_err(e)?.ok_or("Esa carpeta ya no existe.".into())
}
pub fn por_papel(c: &Connection, papel: &str) -> Res<Option<Carpeta>> {
    c.query_row(&format!("SELECT {CAMPOS} FROM carpetas WHERE papel=? ORDER BY id LIMIT 1"), [papel], carpeta_de).optional().map_err(e)
}

/// Datos de un correo tomados de sus encabezados.
pub struct Fila {
    pub uid: u32,
    pub de_nombre: String,
    pub de_correo: String,
    pub para: String,
    pub asunto: String,
    pub fecha: i64,
    pub visto: bool,
    pub pendiente: bool,
    pub respondido: bool,
    pub tam: u32,
    pub mid: String,
}

pub fn insertar(c: &Connection, carpeta: i64, f: &Fila) -> Res<()> {
    let busca = normalizar(&format!("{} {} {} {}", f.de_nombre, f.de_correo, f.para, f.asunto));
    c.prepare_cached(
        "INSERT OR IGNORE INTO mensajes(carpeta,uid,de_nombre,de_correo,para,asunto,fecha,visto,pendiente,respondido,tam,mid,busca)
         VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)",
    )
    .and_then(|mut s| s.execute(params![carpeta, f.uid, f.de_nombre, f.de_correo, f.para, f.asunto, f.fecha, f.visto, f.pendiente, f.respondido, f.tam, f.mid, busca]))
    .map_err(e)?;
    Ok(())
}

/// Texto en minúsculas y sin tildes, para buscar.
pub fn normalizar(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        })
        .collect()
}
