//! Motor de correo de LexBuzon. No depende de la ventana: la misma base servirá para Android.
pub mod base;
pub mod carpetas;
pub mod conexion;
pub mod drive;
pub mod enviar;
pub mod exportar;
pub mod fotos;
pub mod mensaje;
pub mod motor;
mod red;

use motor::{Medida, Motor};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{atomic::{AtomicU64, Ordering::Relaxed}, Arc, Mutex},
};

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Cuenta {
    pub nombre: String,
    pub correo: String,
    #[serde(default = "servidor")]
    pub imap: String,
    #[serde(default = "p993")]
    pub puerto_imap: u16,
    #[serde(default = "servidor")]
    pub smtp: String,
    #[serde(default = "p465")]
    pub puerto_smtp: u16,
}
fn servidor() -> String {
    "mail.spacemail.com".into()
}
fn p993() -> u16 {
    993
}
fn p465() -> u16 {
    465
}

/// Lugar seguro para las contraseñas (en Windows, el Administrador de credenciales).
pub trait Claves: Send + Sync {
    fn leer(&self, correo: &str) -> Option<String>;
    fn guardar(&self, correo: &str, clave: &str) -> Result<(), String>;
    fn borrar(&self, correo: &str);
}

#[derive(Clone, Debug)]
pub enum Aviso {
    /// La copia local cambió: hay que volver a dibujar.
    Cambio { cuenta: String },
    /// Correos recién llegados, del más reciente al más antiguo: {id, de, asunto}.
    Nuevo { cuenta: String, correos: Vec<Value> },
    /// Llegó algo con el teléfono en reposo: hay que mantenerlo despierto mientras se baja.
    Despierta,
}

pub struct Compartido {
    pub claves: Box<dyn Claves>,
    pub avisar: Box<dyn Fn(Aviso) + Send + Sync>,
    /// Archivos que el usuario eligió para adjuntar. La interfaz solo conoce su número, nunca una ruta.
    pub anexos: Mutex<HashMap<u64, PathBuf>>,
}

pub struct Buzones {
    dir: PathBuf,
    comun: Arc<Compartido>,
    motores: Mutex<Vec<Arc<Motor>>>,
    ajustes: Mutex<Value>,
    ficha: AtomicU64,
    ritmo: Mutex<(bool, Medida)>,
    drive: drive::Drive,
}

fn dato<T: DeserializeOwned>(v: &Value, k: &str) -> Result<T, String> {
    serde_json::from_value(v[k].clone()).map_err(|_| format!("Falta el dato “{k}”."))
}
/// Escribe completo o no escribe: un corte de luz no deja el archivo a medias.
fn escribir(ruta: &Path, v: &Value) -> Result<(), String> {
    let nuevo = ruta.with_extension("nuevo");
    std::fs::write(&nuevo, serde_json::to_vec_pretty(v).unwrap()).and_then(|_| std::fs::rename(&nuevo, ruta)).map_err(|e| format!("No se pudo guardar: {e}"))
}
fn leer(ruta: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(ruta).ok()?).ok()
}

impl Buzones {
    pub fn abrir(dir: PathBuf, claves: Box<dyn Claves>, avisar: Box<dyn Fn(Aviso) + Send + Sync>) -> Result<Buzones, String> {
        Self::abrir_con(dir, claves, avisar, true, Medida::COMPUTADORA)
    }
    /// `atento`: mantener la conexión abierta. En el teléfono, solo con la aplicación a la vista o si se pidió aviso inmediato.
    pub fn abrir_con(dir: PathBuf, claves: Box<dyn Claves>, avisar: Box<dyn Fn(Aviso) + Send + Sync>, atento: bool, medida: Medida) -> Result<Buzones, String> {
        conexion::preparar();
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let comun = Arc::new(Compartido { claves, avisar, anexos: Mutex::default() });
        let cuentas: Vec<Cuenta> = leer(&dir.join("cuentas.json")).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
        let mut motores = vec![];
        for c in cuentas {
            motores.push(Motor::iniciar(c, &dir, comun.clone(), atento, medida)?);
        }
        let ajustes = leer(&dir.join("ajustes.json")).unwrap_or(json!({}));
        let drive = drive::Drive::abrir(&dir, comun.clone());
        Ok(Buzones { drive, dir, comun, motores: Mutex::new(motores), ajustes: Mutex::new(ajustes), ficha: AtomicU64::new(1), ritmo: Mutex::new((atento, medida)) })
    }

    fn motores(&self) -> std::sync::MutexGuard<'_, Vec<Arc<Motor>>> {
        self.motores.lock().unwrap_or_else(|p| p.into_inner())
    }
    pub fn motor(&self, correo: &str) -> Result<Arc<Motor>, String> {
        self.motores().iter().find(|m| m.correo == correo).cloned().ok_or("Esa cuenta no está conectada.".into())
    }
    pub fn atender(&self, si: bool) {
        self.ritmo.lock().unwrap().0 = si;
        self.motores().iter().for_each(|m| m.atender(si));
    }
    pub fn medir(&self, medida: Medida) {
        self.ritmo.lock().unwrap().1 = medida;
        self.motores().iter().for_each(|m| m.medir(medida));
    }
    pub fn renovar(&self) {
        self.motores().iter().for_each(|m| m.renovar());
    }
    /// Revisa todas las cuentas y espera. `true` si todas respondieron.
    pub fn revisar_ya(&self, tiempo: std::time::Duration) -> bool {
        let l = self.motores().clone();
        l.into_iter().map(|m| std::thread::spawn(move || m.revisar_ya(tiempo))).collect::<Vec<_>>().into_iter().all(|h| h.join().unwrap_or(false))
    }
    pub fn ajuste(&self, k: &str, defecto: bool) -> bool {
        self.ajustes.lock().unwrap()[k].as_bool().unwrap_or(defecto)
    }
    pub fn anexar(&self, ruta: PathBuf) -> Option<Value> {
        let m = std::fs::metadata(&ruta).ok().filter(|m| m.is_file())?;
        let nombre = ruta.file_name()?.to_string_lossy().into_owned();
        let n = self.ficha.fetch_add(1, Relaxed);
        self.comun.anexos.lock().unwrap().insert(n, ruta);
        Some(json!({"ficha": n, "nombre": nombre, "tam": m.len()}))
    }
    fn guardar_cuentas(&self) -> Result<(), String> {
        let l: Vec<Cuenta> = self.motores().iter().map(|m| m.cuenta.lock().unwrap().clone()).collect();
        escribir(&self.dir.join("cuentas.json"), &json!(l))
    }

    /// Comprueba los datos con el servidor y, si son correctos, vincula la cuenta (o actualiza la que ya estaba).
    fn conectar(&self, v: &Value) -> Result<Value, String> {
        let mut c: Cuenta = serde_json::from_value(v.clone()).map_err(|_| "Faltan datos para conectar.")?;
        let clave: String = dato(v, "clave")?;
        c.correo = c.correo.trim().to_lowercase();
        c.nombre = mensaje::limpiar(&c.nombre);
        c.imap = c.imap.trim().into();
        c.smtp = c.smtp.trim().into();
        if c.correo.parse::<lettre::Address>().is_err() {
            return Err("Escriba el correo completo, por ejemplo nombre@sudominio.com.".into());
        }
        if clave.is_empty() {
            return Err("Escriba la contraseña del correo.".into());
        }
        let mut s = conexion::recibir(&c, &clave).map_err(|f| f.texto())?;
        let _ = s.logout();
        match conexion::enviar(&c, &clave).map_err(|f| f.texto())?.test_connection() {
            Ok(true) => {}
            Ok(false) => return Err("El servidor de envío no respondió. Intente de nuevo.".into()),
            Err(e) => {
                return Err(match conexion::fallo_smtp(&e) {
                    conexion::Fallo::Clave => "La cuenta recibe correos, pero el servidor de envío no aceptó la contraseña.".into(),
                    f => f.texto(),
                })
            }
        }
        self.comun.claves.guardar(&c.correo, &clave)?;
        if let Ok(m) = self.motor(&c.correo) {
            m.detener();
            self.motores().retain(|x| x.correo != c.correo);
        }
        let correo = c.correo.clone();
        let (atento, medida) = *self.ritmo.lock().unwrap();
        let m = Motor::iniciar(c, &self.dir, self.comun.clone(), atento, medida)?;
        self.motores().push(m);
        self.guardar_cuentas()?;
        Ok(json!(correo))
    }

    /// Desvincula la cuenta de esta computadora. En el servidor no se toca nada.
    fn quitar(&self, correo: &str) -> Result<Value, String> {
        self.motor(correo)?.detener();
        self.motores().retain(|m| m.correo != correo);
        self.guardar_cuentas()?;
        self.comun.claves.borrar(correo);
        let base = mensaje::nombre_de_archivo(correo);
        // Los hilos sueltan el archivo al terminar lo que estén haciendo.
        let dir = self.dir.clone();
        std::thread::spawn(move || {
            for _ in 0..60 {
                let quedan = ["", "-wal", "-shm"].iter().filter(|x| { let r = dir.join(format!("{base}.sqlite{x}")); r.exists() && std::fs::remove_file(r).is_err() }).count();
                if quedan == 0 {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_secs(5));
            }
        });
        Ok(Value::Null)
    }

    /// Documento para imprimir o guardar en PDF, y su nombre sugerido.
    pub fn documento(&self, v: &Value, version: &str) -> Result<(String, String), String> {
        let id: i64 = dato(v, "id")?;
        let m = self.motor(&dato::<String>(v, "cuenta")?)?;
        let crudo = m.crudo(id)?;
        let d = m.abrir(id)?;
        let cuerpo: String = dato(v, "cuerpo")?;
        let servidor = d["fecha"].as_i64().unwrap_or(0);
        let html = exportar::documento(&exportar::Datos {
            crudo: &crudo,
            buzon: &m.correo,
            carpeta: d["carpeta_nombre"].as_str().map(|n| if n == "INBOX" { "Recibidos" } else { n }).unwrap_or_default(),
            servidor,
            propio: d["propio"] == true,
            cuerpo: &cuerpo,
            ahora: chrono::Utc::now().timestamp(),
            version,
        })?;
        Ok((html, exportar::nombre_sugerido(servidor, d["asunto"].as_str().unwrap_or_default())))
    }

    pub fn crudo(&self, v: &Value) -> Result<Vec<u8>, String> {
        self.motor(&dato::<String>(v, "cuenta")?)?.crudo(dato(v, "id")?)
    }
    pub fn adjunto(&self, v: &Value) -> Result<mensaje::Adjunto, String> {
        let crudo = self.crudo(v)?;
        let i: usize = dato(v, "indice")?;
        mensaje::leer(&crudo).and_then(|m| mensaje::adjuntos(&m).into_iter().nth(i)).ok_or("Ese adjunto ya no está.".into())
    }

    /// Entrada única de la interfaz.
    pub fn orden(&self, que: &str, v: &Value) -> Result<Value, String> {
        let m = || self.motor(&dato::<String>(v, "cuenta")?);
        let listo = |r: Result<(), String>| r.map(|_| Value::Null);
        match que {
            "cuentas" => Ok(self.motores().iter().map(|m| json!(m.cuenta.lock().unwrap().clone())).collect()),
            "conectar" => self.conectar(v),
            "quitar_cuenta" => self.quitar(&dato::<String>(v, "cuenta")?),
            "nombre_cuenta" => {
                m()?.cuenta.lock().unwrap().nombre = mensaje::limpiar(&dato::<String>(v, "nombre")?);
                listo(self.guardar_cuentas())
            }
            "resumen" => m()?.resumen(),
            "revisar" => {
                m()?.avisar_revision(motor::Senal::Revisar);
                Ok(Value::Null)
            }
            "lista" => m()?.lista(v["carpeta"].as_i64(), v["filtro"].as_str().unwrap_or_default(), v["busca"].as_str().unwrap_or_default(), v["desde"].as_i64().unwrap_or(0), v["cuantos"].as_i64().unwrap_or(60)),
            "abrir" => m()?.abrir(dato(v, "id")?),
            "marcar" => listo(m()?.marcar(&dato::<Vec<i64>>(v, "ids")?, &dato::<String>(v, "marca")?, dato(v, "valor")?)),
            "mover" => listo(m()?.mover(&dato::<Vec<i64>>(v, "ids")?, dato(v, "destino")?)),
            "devolver" => listo(m()?.devolver(&dato::<Vec<i64>>(v, "ids")?)),
            "borrar" => listo(m()?.borrar(&dato::<Vec<i64>>(v, "ids")?)),
            "eliminar" => m()?.eliminar(&dato::<Vec<i64>>(v, "ids")?).map(|n| json!(n)),
            "vaciar" => m()?.vaciar(dato(v, "carpeta")?).map(|n| json!(n)),
            "crear_carpeta" => m()?.crear_carpeta(&dato::<String>(v, "bloque")?, v["nombre"].as_str()).map(|n| json!(n)),
            "renombrar_carpeta" => listo(m()?.renombrar_carpeta(dato(v, "carpeta")?, &dato::<String>(v, "nombre")?)),
            "quitar_carpeta" => listo(m()?.quitar_carpeta(dato(v, "carpeta")?)),
            "contactos" => m()?.contactos(v["busca"].as_str().unwrap_or_default()),
            "enviar" => m()?.enviar(serde_json::from_value(v["correo"].clone()).map_err(|e| e.to_string())?).map(|a| json!(a)),
            "guardar_borrador" => listo(m()?.guardar_borrador(serde_json::from_value(v["correo"].clone()).map_err(|e| e.to_string())?)),
            "foto" => Ok(json!(fotos::leer(&self.dir, &dato::<String>(v, "correo")?, self.ajuste("buscar_fotos", true)))),
            "poner_foto" => listo(fotos::poner(&self.dir, &dato::<String>(v, "correo")?, &dato::<String>(v, "datos")?)),
            "drive_estado" => Ok(self.drive.estado()),
            "drive_conectar" => self.drive.conectar(),
            "drive_esperar" => self.drive.esperar(),
            "drive_cancelar" => { self.drive.cancelar(); Ok(Value::Null) }
            "drive_desconectar" => { self.drive.desconectar(); Ok(Value::Null) }
            "drive_lista" => self.drive.lista(v),
            "drive_traer" => self.drive.traer(v).and_then(|r| self.anexar(r).ok_or("No se pudo leer la copia.".into())),
            "ajustes" => Ok(self.ajustes.lock().unwrap().clone()),
            "ajustar" => {
                let mut g = self.ajustes.lock().unwrap();
                for (k, x) in v["ajustes"].as_object().ok_or("Ajuste no válido")? {
                    g[k] = x.clone();
                }
                listo(escribir(&self.dir.join("ajustes.json"), &g))
            }
            _ => Err(format!("Orden desconocida: {que}")),
        }
    }
}
