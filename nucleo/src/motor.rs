//! Una cuenta en marcha: mantiene la copia local igual a la del servidor y ejecuta lo que pide la interfaz.
//! El servidor manda: lo que se borra o mueve en la web de Spaceship desaparece aquí, y al revés.
use crate::{
    base::{self, e, Carpeta, Res},
    carpetas::{self, BLOQUES},
    conexion::{self, es_red, texto, Fallo, Sesion},
    enviar::{self, Archivo, Hilo, Redactado},
    mensaje, Aviso, Compartido, Cuenta,
};
use imap::types::{Flag, UnsolicitedResponse};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    net::{Shutdown, TcpStream},
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering::{Relaxed, SeqCst}},
        mpsc, Arc, Mutex, MutexGuard,
    },
    time::{Duration, Instant},
};

/// Cuánto se baja por adelantado, para leer sin conexión. Del resto se baja solo el comienzo, y lo demás al abrirlo.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Medida {
    /// Peso máximo de un correo que se baja completo.
    pub tope: u32,
    /// Cuántos por carpeta, comenzando por los más recientes.
    pub recientes: u32,
}
impl Medida {
    pub const COMPUTADORA: Medida = Medida { tope: 6 << 20, recientes: u32::MAX };
    pub const TELEFONO: Medida = Medida { tope: 2 << 20, recientes: 400 };
    /// Con los datos del plan telefónico.
    pub const AHORRO: Medida = Medida { tope: 120 << 10, recientes: 100 };
}
const COMIENZO: u32 = 48 << 10;
const PAUSA: Duration = Duration::from_secs(60);

#[derive(Clone, PartialEq, Default)]
pub struct Estado {
    /// "conectando", "bien", "sin_red" o "clave"
    pub conexion: &'static str,
    pub detalle: String,
    pub primera_vez: bool,
}

pub enum Senal {
    Revisar,
    Carpeta(i64),
}

pub struct Motor {
    pub cuenta: Mutex<Cuenta>,
    pub correo: String,
    base: Mutex<Connection>,
    acciones: Mutex<Option<Sesion>>,
    estado: Mutex<Estado>,
    senal: Mutex<mpsc::Sender<Senal>>,
    vivo: AtomicBool,
    activa: AtomicI64,
    /// Correos que se acaban de mover o borrar aquí: no deben reaparecer si una revisión ya iba en camino.
    idos: Mutex<HashSet<(i64, u32)>>,
    /// Cuenta el inicio y el fin de cada cambio de marcas: impar, hay uno en curso.
    marcas: AtomicU64,
    marcando: Mutex<()>,
    /// Con la aplicación a la vista (o vigilando) se mantiene la conexión; si no, solo se revisa cuando se pide.
    atento: AtomicBool,
    /// Conexiones abiertas, para cortarlas cuando cambia la red o el teléfono despierta.
    enchufes: Mutex<Vec<(&'static str, TcpStream)>>,
    renovar: AtomicBool,
    vueltas: AtomicU64,
    medida: Mutex<Medida>,
    comun: Arc<Compartido>,
}

fn seguro<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}
fn conjunto(uids: &[u32]) -> String {
    uids.iter().map(u32::to_string).collect::<Vec<_>>().join(",")
}
fn marcas(f: &[Flag]) -> (bool, bool, bool, bool) {
    (f.contains(&Flag::Seen), f.contains(&Flag::Flagged), f.contains(&Flag::Answered), f.contains(&Flag::Deleted))
}

impl Motor {
    pub fn iniciar(cuenta: Cuenta, dir: &Path, comun: Arc<Compartido>, atento: bool, medida: Medida) -> Res<Arc<Motor>> {
        let base = base::abrir(&dir.join(format!("{}.sqlite", mensaje::nombre_de_archivo(&cuenta.correo))))?;
        let (tx, rx) = mpsc::channel();
        let m = Arc::new(Motor {
            correo: cuenta.correo.clone(),
            cuenta: Mutex::new(cuenta),
            base: Mutex::new(base),
            acciones: Mutex::new(None),
            estado: Mutex::new(Estado { conexion: "conectando", ..Default::default() }),
            senal: Mutex::new(tx),
            vivo: AtomicBool::new(true),
            activa: AtomicI64::new(0),
            idos: Mutex::default(),
            marcas: AtomicU64::new(0),
            marcando: Mutex::default(),
            atento: AtomicBool::new(atento),
            enchufes: Mutex::default(),
            renovar: AtomicBool::new(false),
            vueltas: AtomicU64::new(0),
            medida: Mutex::new(medida),
            comun,
        });
        let a = m.clone();
        std::thread::spawn(move || a.vigilar(rx));
        let a = m.clone();
        std::thread::spawn(move || a.esperar_nuevos());
        Ok(m)
    }

    pub fn detener(&self) {
        self.vivo.store(false, Relaxed);
        self.avisar_revision(Senal::Revisar);
    }
    pub fn avisar_revision(&self, s: Senal) {
        let _ = seguro(&self.senal).send(s);
    }
    fn vivo(&self) -> bool {
        self.vivo.load(Relaxed)
    }
    fn b(&self) -> MutexGuard<'_, Connection> {
        seguro(&self.base)
    }
    fn cambio(&self) {
        if self.vivo() {
            (self.comun.avisar)(Aviso::Cambio { cuenta: self.correo.clone() });
        }
    }
    fn poner_estado(&self, conexion: &'static str, detalle: String) {
        let mut g = seguro(&self.estado);
        if g.conexion != conexion || g.detalle != detalle {
            g.conexion = conexion;
            g.detalle = detalle;
            drop(g);
            self.cambio();
        }
    }

    fn conectar(&self, para: &'static str) -> Result<Sesion, Fallo> {
        let clave = self.comun.claves.leer(&self.correo).ok_or(Fallo::Clave)?;
        let c = seguro(&self.cuenta).clone();
        conexion::recibir_con(&c, &clave, &|t| {
            let mut g = seguro(&self.enchufes);
            // Cada tarea usa una sola conexión: la anterior ya se cerró.
            g.retain(|x| x.0 != para);
            g.push((para, t));
        })
    }

    /// Corta las conexiones y empieza de nuevo: tras cambiar de red o despertar, las viejas parecen vivas y no responden.
    pub fn renovar(&self) {
        for (_, t) in seguro(&self.enchufes).drain(..) {
            let _ = t.shutdown(Shutdown::Both);
        }
        self.renovar.store(true, SeqCst);
        self.avisar_revision(Senal::Revisar);
    }
    pub fn atender(&self, si: bool) {
        if self.atento.swap(si, SeqCst) == si {
            return;
        }
        if si {
            return self.renovar();
        }
        // Solo se suelta la conexión que espera avisos; lo que se esté enviando o moviendo termina.
        for (_, t) in seguro(&self.enchufes).iter().filter(|x| x.0 == "espera") {
            let _ = t.shutdown(Shutdown::Both);
        }
    }
    pub fn medir(&self, m: Medida) {
        let mut g = seguro(&self.medida);
        if *g != m {
            *g = m;
            drop(g);
            self.avisar_revision(Senal::Revisar);
        }
    }
    /// Revisa ahora y espera el resultado. `false` si no se logró en ese tiempo.
    pub fn revisar_ya(&self, tiempo: Duration) -> bool {
        let antes = self.vueltas.load(SeqCst);
        let inicio = Instant::now();
        self.avisar_revision(Senal::Revisar);
        while inicio.elapsed() < tiempo {
            // La vuelta en curso pudo empezar antes: se espera la que sigue.
            if self.vueltas.load(SeqCst) >= antes + 1 {
                return true;
            }
            if seguro(&self.estado).conexion == "clave" {
                return false;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        false
    }

    // ───────────── Revisión continua ─────────────

    fn vigilar(&self, rx: mpsc::Receiver<Senal>) {
        let mut sesion: Option<Sesion> = None;
        let mut vuelta = 0u32;
        let mut pedidas: HashSet<i64> = HashSet::new();
        while self.vivo() {
            if self.renovar.swap(false, SeqCst) {
                sesion = None;
            }
            let r = match sesion.take() {
                Some(s) => Ok(s),
                None => self.conectar("revision"),
            };
            let mut espera = PAUSA;
            match r {
                Ok(mut s) => {
                    let completa = vuelta % 10 == 0;
                    match self.revisar(&mut s, completa, &pedidas, &rx) {
                        Ok(()) => {
                            vuelta += 1;
                            self.vueltas.fetch_add(1, SeqCst);
                            pedidas.clear();
                            self.poner_estado("bien", String::new());
                            sesion = Some(s);
                        }
                        Err(Falla::Imap(x)) if !es_red(&x) => {
                            self.poner_estado("bien", texto(x));
                            sesion = Some(s);
                        }
                        Err(Falla::Imap(x)) => {
                            self.poner_estado("sin_red", texto(x));
                            espera = Duration::from_secs(10);
                        }
                        Err(Falla::Local(x)) => self.poner_estado("bien", x),
                    }
                }
                Err(Fallo::Clave) => {
                    self.poner_estado("clave", Fallo::Clave.texto());
                    espera = Duration::from_secs(600);
                }
                Err(f) => {
                    self.poner_estado("sin_red", f.texto());
                    espera = Duration::from_secs(15);
                }
            }
            let r = if self.atento.load(SeqCst) { rx.recv_timeout(espera) } else { rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected) };
            match r {
                Ok(Senal::Carpeta(c)) => drop(pedidas.insert(c)),
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
                _ => {}
            }
            while let Ok(s) = rx.try_recv() {
                if let Senal::Carpeta(c) = s {
                    pedidas.insert(c);
                }
            }
        }
    }

    fn revisar(&self, s: &mut Sesion, completa: bool, pedidas: &HashSet<i64>, rx: &mpsc::Receiver<Senal>) -> Result<(), Falla> {
        self.leer_carpetas(s)?;
        let mut lista = base::carpetas(&self.b())?;
        lista.retain(|c| c.elegible);
        let activa = self.activa.load(Relaxed);
        // Primero lo que se está viendo y Recibidos.
        lista.sort_by_key(|c| (c.id != activa, c.papel != "recibidos", c.papel == "spam" || c.papel == "papelera"));
        for c in &lista {
            if !self.vivo() {
                return Ok(());
            }
            let huella = match s.status(&c.servidor, "(MESSAGES UIDNEXT UIDVALIDITY UNSEEN)") {
                Ok(m) => format!("{}-{:?}-{:?}-{:?}", m.exists, m.uid_next, m.uid_validity, m.unseen),
                Err(x) if es_red(&x) => return Err(x.into()),
                Err(_) => String::new(),
            };
            let previa: Option<String> = self.b().query_row("SELECT huella FROM carpetas WHERE id=?", [c.id], |r| r.get(0)).optional().map_err(e)?.flatten();
            let siempre = c.id == activa || c.papel == "recibidos" || pedidas.contains(&c.id);
            if completa || siempre || huella.is_empty() || previa.as_deref() != Some(&huella) {
                self.sincronizar(s, c)?;
                self.b().execute("UPDATE carpetas SET huella=? WHERE id=?", params![huella, c.id]).map_err(e)?;
            }
        }
        if completa {
            self.leer_espacio(s)?;
        }
        // Con los encabezados listos, se bajan los cuerpos para leer sin conexión y buscar dentro.
        for c in &lista {
            if self.bajar_cuerpos(s, c, rx)? {
                break;
            }
        }
        Ok(())
    }

    /// Espacio usado y total del buzón, en KB, si el servidor lo informa.
    fn leer_espacio(&self, s: &mut Sesion) -> Result<(), Falla> {
        if !s.capabilities()?.has_str("QUOTA") {
            return Ok(());
        }
        let r = match s.get_quota_root("INBOX") {
            Ok(r) => r,
            Err(x) if es_red(&x) => return Err(x.into()),
            Err(_) => return Ok(()),
        };
        let v = r.quotas().iter().flat_map(|q| q.resources.iter()).find(|x| x.name == imap::types::QuotaResourceName::Storage).map(|x| format!("{} {}", x.usage, x.limit));
        if let Some(v) = v {
            self.b().execute("INSERT OR REPLACE INTO datos VALUES('espacio',?)", [v]).map_err(e)?;
        }
        Ok(())
    }

    /// Carpetas del servidor y el papel de cada una. Crea las que faltan para enviar, borrar o guardar borradores.
    fn leer_carpetas(&self, s: &mut Sesion) -> Result<(), Falla> {
        use imap_proto::NameAttribute as A;
        struct Hallada {
            servidor: String,
            nombre: String,
            papel: String,
            elegible: bool,
        }
        let leer = |s: &mut Sesion| -> Result<(Vec<Hallada>, String), Falla> {
            let l = s.list(Some(""), Some("*"))?;
            let mut sep = "/".to_string();
            let mut v: Vec<Hallada> = vec![];
            for n in l.iter() {
                if let Some(d) = n.delimiter() {
                    sep = d.into();
                }
                let papel = n.attributes().iter().find_map(|a| match a {
                    A::Sent => Some("enviados"),
                    A::Junk => Some("spam"),
                    A::Trash => Some("papelera"),
                    A::Drafts => Some("borradores"),
                    _ => None,
                });
                let elegible = !n.attributes().iter().any(|a| matches!(a, A::NoSelect) || matches!(a, A::Extension(x) if x.eq_ignore_ascii_case("\\NonExistent")));
                v.push(Hallada { servidor: n.name().into(), nombre: String::new(), papel: papel.unwrap_or_default().into(), elegible });
            }
            Ok((v, sep))
        };
        let (mut v, sep) = leer(s)?;
        // Algunos servidores ponen todo dentro de "INBOX.".
        let dentro = format!("INBOX{sep}");
        let prefijo = if v.len() > 1 && v.iter().all(|h| h.servidor.eq_ignore_ascii_case("INBOX") || h.servidor.to_uppercase().starts_with(&dentro.to_uppercase())) { dentro } else { String::new() };
        let mut faltan = false;
        for (papel, nombre) in [("enviados", "Sent"), ("borradores", "Drafts"), ("spam", "Spam"), ("papelera", "Trash")] {
            if v.iter().any(|h| h.papel == papel && h.elegible) {
                continue;
            }
            let hoja = |h: &Hallada| carpetas::descifrar(h.servidor.strip_prefix(&prefijo).unwrap_or(&h.servidor));
            if let Some(h) = v.iter_mut().find(|h| h.elegible && h.papel.is_empty() && carpetas::papel_por_nombre(&hoja(h)) == Some(papel)) {
                h.papel = papel.into();
            } else {
                let n = format!("{prefijo}{nombre}");
                match s.create(&n) {
                    Ok(()) => drop(s.subscribe(&n)),
                    Err(x) if es_red(&x) => return Err(x.into()),
                    Err(_) => {}
                }
                v.push(Hallada { servidor: n, nombre: String::new(), papel: papel.into(), elegible: true });
                faltan = true;
            }
        }
        let mut vistos = HashSet::new();
        for h in &mut v {
            let llano = carpetas::descifrar(h.servidor.strip_prefix(&prefijo).unwrap_or(&h.servidor));
            if h.servidor.eq_ignore_ascii_case("INBOX") {
                h.papel = "recibidos".into();
            }
            // Un papel lo cumple una sola carpeta.
            if !h.papel.is_empty() && !vistos.insert(h.papel.clone()) {
                h.papel.clear();
            }
            h.nombre = carpetas::mostrar(&llano);
            if h.papel.is_empty() {
                let mut p = llano.splitn(2, sep.as_str());
                let raiz = p.next().unwrap_or_default();
                h.papel = match (BLOQUES.iter().find(|b| b.eq_ignore_ascii_case(raiz)), p.next()) {
                    (Some(b), None) => format!("bloque:{b}"),
                    (Some(b), Some(resto)) => {
                        h.nombre = carpetas::mostrar(&resto.replace(&sep, " / "));
                        format!("en:{b}")
                    }
                    _ => {
                        h.nombre = carpetas::mostrar(&llano.replace(&sep, " / "));
                        "otra".into()
                    }
                };
            }
        }
        let g = self.b();
        let antes: HashMap<String, Carpeta> = base::carpetas(&g)?.into_iter().map(|c| (c.servidor.clone(), c)).collect();
        let mut distinto = faltan;
        for h in &v {
            match antes.get(&h.servidor) {
                Some(c) if c.nombre == h.nombre && c.papel == h.papel && c.elegible == h.elegible => {}
                _ => {
                    distinto = true;
                    g.execute(
                        "INSERT INTO carpetas(servidor,nombre,papel,elegible) VALUES(?,?,?,?) ON CONFLICT(servidor) DO UPDATE SET nombre=excluded.nombre, papel=excluded.papel, elegible=excluded.elegible",
                        params![h.servidor, h.nombre, h.papel, h.elegible],
                    )
                    .map_err(e)?;
                }
            }
        }
        for (n, c) in &antes {
            if !v.iter().any(|h| &h.servidor == n) {
                distinto = true;
                g.execute("DELETE FROM carpetas WHERE id=?", [c.id]).map_err(e)?;
            }
        }
        g.execute_batch("CREATE TABLE IF NOT EXISTS datos(clave TEXT PRIMARY KEY, valor TEXT)").map_err(e)?;
        g.execute("INSERT OR REPLACE INTO datos VALUES('prefijo',?),('separador',?)", params![prefijo, sep]).map_err(e)?;
        drop(g);
        if distinto {
            self.cambio();
        }
        Ok(())
    }

    /// Deja la copia de una carpeta igual a la del servidor.
    fn sincronizar(&self, s: &mut Sesion, c: &Carpeta) -> Result<(), Falla> {
        let m = match s.examine(&c.servidor) {
            Ok(m) => m,
            Err(x) if es_red(&x) => return Err(x.into()),
            Err(_) => return Ok(()),
        };
        let primera = c.validez != m.uid_validity;
        if primera {
            // El servidor renumeró la carpeta: la copia anterior ya no sirve.
            let g = self.b();
            g.execute("DELETE FROM mensajes WHERE carpeta=?", [c.id]).map_err(e)?;
            g.execute("UPDATE carpetas SET validez=? WHERE id=?", params![m.uid_validity, c.id]).map_err(e)?;
        }
        let marcas_antes = self.marcas.load(SeqCst);
        let mut alla: HashMap<u32, (bool, bool, bool)> = HashMap::new();
        if m.exists > 0 {
            for f in s.uid_fetch("1:*", "(UID FLAGS)")?.iter() {
                let (visto, pend, resp, borrado) = marcas(f.flags());
                if let (Some(u), false) = (f.uid, borrado) {
                    alla.insert(u, (visto, pend, resp));
                }
            }
        }
        {
            let idos = seguro(&self.idos);
            alla.retain(|u, _| !idos.contains(&(c.id, *u)));
        }
        let mut nuevos: Vec<u32> = vec![];
        let mut distinto = false;
        {
            let mut g = self.b();
            let t = g.transaction().map_err(e)?;
            let aqui: HashMap<u32, (i64, bool, bool, bool)> = {
                let mut q = t.prepare("SELECT uid,id,visto,pendiente,respondido FROM mensajes WHERE carpeta=?").map_err(e)?;
                let r = q.query_map([c.id], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))).map_err(e)?;
                r.collect::<Result<_, _>>().map_err(e)?
            };
            // Si aquí se marcó algo mientras el servidor respondía, lo leído ya es viejo: se deja para la revisión siguiente.
            let al_dia = marcas_antes % 2 == 0 && self.marcas.load(SeqCst) == marcas_antes;
            for (u, (id, v, p, r)) in &aqui {
                match alla.get(u) {
                    None => {
                        distinto = true;
                        t.execute("DELETE FROM mensajes WHERE id=?", [id]).map_err(e)?;
                    }
                    Some(x) if al_dia && *x != (*v, *p, *r) => {
                        distinto = true;
                        t.execute("UPDATE mensajes SET visto=?,pendiente=?,respondido=? WHERE id=?", params![x.0, x.1, x.2, id]).map_err(e)?;
                    }
                    _ => {}
                }
            }
            nuevos.extend(alla.keys().filter(|u| !aqui.contains_key(u)));
            t.commit().map_err(e)?;
        }
        if distinto {
            self.cambio();
        }
        nuevos.sort_unstable_by(|a, b| b.cmp(a));
        let mut avisos: Vec<Value> = vec![];
        for lote in nuevos.chunks(100) {
            if !self.vivo() {
                return Ok(());
            }
            if primera {
                seguro(&self.estado).primera_vez = true;
            }
            let r = s.uid_fetch(conjunto(lote), "(UID FLAGS INTERNALDATE RFC822.SIZE BODY.PEEK[HEADER])")?;
            let mut g = self.b();
            let t = g.transaction().map_err(e)?;
            for f in r.iter() {
                let Some(uid) = f.uid else { continue };
                let (visto, pend, resp, borrado) = marcas(f.flags());
                if borrado || seguro(&self.idos).contains(&(c.id, uid)) {
                    continue;
                }
                let mut fila = mensaje::fila(uid, f.header().unwrap_or_default(), f.internal_date().map(|d| d.timestamp()), f.size.unwrap_or(0));
                (fila.visto, fila.pendiente, fila.respondido) = (visto, pend, resp);
                base::insertar(&t, c.id, &fila)?;
                if c.papel == "recibidos" && !primera && !visto {
                    let de = if fila.de_nombre.is_empty() { &fila.de_correo } else { &fila.de_nombre };
                    avisos.push(json!({"id": t.last_insert_rowid(), "de": de, "asunto": fila.asunto}));
                }
                self.recordar_contactos(&t, c, &fila)?;
            }
            t.commit().map_err(e)?;
            drop(g);
            self.cambio();
        }
        seguro(&self.estado).primera_vez = false;
        if !avisos.is_empty() {
            (self.comun.avisar)(Aviso::Nuevo { cuenta: self.correo.clone(), correos: avisos });
        }
        Ok(())
    }

    fn recordar_contactos(&self, t: &Connection, c: &Carpeta, f: &base::Fila) -> Res<()> {
        if matches!(c.papel.as_str(), "spam" | "papelera" | "borradores") {
            return Ok(());
        }
        let propios = f.de_correo.eq_ignore_ascii_case(&self.correo);
        let mut l = vec![];
        if propios {
            // A quien se le escribe pesa mucho más que quien escribe (boletines, avisos).
            for p in serde_json::from_str::<Vec<Value>>(&f.para).unwrap_or_default() {
                l.push((p["correo"].as_str().unwrap_or_default().to_string(), p["nombre"].as_str().unwrap_or_default().to_string(), 50));
            }
        } else {
            l.push((f.de_correo.clone(), f.de_nombre.clone(), 1));
        }
        for (correo, nombre, peso) in l.into_iter().filter(|x| !x.0.is_empty()) {
            t.execute(
                "INSERT INTO contactos VALUES(?1,?2,?3) ON CONFLICT(correo) DO UPDATE SET veces=veces+?3, nombre=CASE WHEN nombre='' THEN ?2 ELSE nombre END",
                params![correo, nombre, peso],
            )
            .map_err(e)?;
        }
        Ok(())
    }

    /// Devuelve `true` si algo más urgente pide paso.
    fn bajar_cuerpos(&self, s: &mut Sesion, c: &Carpeta, rx: &mpsc::Receiver<Senal>) -> Result<bool, Falla> {
        let mut elegida = false;
        loop {
            let m = *seguro(&self.medida);
            // (número, uid, peso, completo)
            let lote: Vec<(i64, u32, u32, bool)> = {
                let g = self.b();
                let corte: i64 = g
                    .query_row("SELECT fecha FROM mensajes WHERE carpeta=? ORDER BY fecha DESC LIMIT 1 OFFSET ?", params![c.id, m.recientes], |r| r.get(0))
                    .optional()
                    .map_err(e)?
                    .unwrap_or(i64::MIN);
                let mut q = g
                    .prepare("SELECT id,uid,tam,(tam<=?2 AND fecha>?3) FROM mensajes WHERE carpeta=?1 AND (con_cuerpo=0 OR (con_cuerpo=3 AND tam<=?2 AND fecha>?3)) ORDER BY fecha DESC LIMIT 25")
                    .map_err(e)?;
                let r = q.query_map(params![c.id, m.tope, corte], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).map_err(e)?;
                r.collect::<Result<_, _>>().map_err(e)?
            };
            if lote.is_empty() || !self.vivo() {
                return Ok(false);
            }
            if !elegida {
                // La renumeración se detecta al sincronizar; aquí basta con no seguir si cambió.
                let m = s.examine(&c.servidor)?;
                let validez: Option<u32> = self.b().query_row("SELECT validez FROM carpetas WHERE id=?", [c.id], |r| r.get(0)).optional().map_err(e)?.flatten();
                if m.uid_validity != validez {
                    return Ok(false);
                }
                elegida = true;
            }
            for completo in [true, false] {
                let mut suma = 0;
                let corte: Vec<_> = lote.iter().filter(|x| x.3 == completo).take_while(|x| { let antes = suma; suma += if completo { x.2 } else { COMIENZO }; antes == 0 || suma <= 6 << 20 }).collect();
                if corte.is_empty() {
                    continue;
                }
                let que = if completo { "(UID BODY.PEEK[])".to_string() } else { format!("(UID BODY.PEEK[]<0.{COMIENZO}>)") };
                let r = s.uid_fetch(conjunto(&corte.iter().map(|x| x.1).collect::<Vec<_>>()), que)?;
                let cuerpos: HashMap<u32, &[u8]> = r.iter().filter_map(|f| Some((f.uid?, f.body()?))).collect();
                for (id, uid, tam, _) in corte {
                    match cuerpos.get(uid) {
                        // Un correo que cabe en el comienzo ya llegó completo.
                        Some(b) if completo || *tam < COMIENZO && b.len() as u32 == *tam => self.guardar_cuerpo(*id, b)?,
                        Some(b) => self.guardar_comienzo(*id, b)?,
                        // Ya no está en el servidor; la próxima revisión lo quita.
                        None => drop(self.b().execute("UPDATE mensajes SET con_cuerpo=2 WHERE id=?", [id]).map_err(e)?),
                    }
                }
            }
            self.cambio();
            if let Ok(x) = rx.try_recv() {
                self.avisar_revision(x);
                return Ok(true);
            }
        }
    }

    /// Lo que se muestra en la tarjeta y por lo que se busca: vista previa, cantidad de adjuntos y texto.
    fn resumir(crudo: &[u8]) -> (String, usize, String) {
        match mensaje::leer(crudo) {
            Some(m) => {
                let t: String = mensaje::texto_de(&m).chars().take(30_000).collect();
                let nombres: Vec<String> = mensaje::adjuntos(&m).into_iter().filter(|a| a.cid.is_none()).map(|a| a.nombre).collect();
                (mensaje::extracto(&m), nombres.len(), format!(" {} {t}", nombres.join(" ")))
            }
            None => Default::default(),
        }
    }

    fn guardar_comienzo(&self, id: i64, crudo: &[u8]) -> Res<()> {
        let (extracto, n, texto) = Self::resumir(crudo);
        self.b()
            .execute("UPDATE mensajes SET extracto=?, adjuntos=?, busca=busca||?, con_cuerpo=3 WHERE id=? AND con_cuerpo=0", params![extracto, n, base::normalizar(&texto), id])
            .map_err(e)?;
        Ok(())
    }

    fn guardar_cuerpo(&self, id: i64, crudo: &[u8]) -> Res<()> {
        let (extracto, n, texto) = Self::resumir(crudo);
        let mut g = self.b();
        let t = g.transaction().map_err(e)?;
        let hay = t
            .execute("UPDATE mensajes SET extracto=?, adjuntos=?, busca=busca||?, con_cuerpo=1 WHERE id=? AND con_cuerpo<>1", params![extracto, n, base::normalizar(&texto), id])
            .map_err(e)?;
        if hay > 0 {
            t.execute("INSERT OR REPLACE INTO cuerpos VALUES(?,?)", params![id, crudo]).map_err(e)?;
        }
        t.commit().map_err(e)
    }

    /// Conexión aparte que el servidor usa para avisar en el momento en que entra o se borra un correo.
    fn esperar_nuevos(&self) {
        while self.vivo() {
            if !self.atento.load(SeqCst) {
                std::thread::sleep(Duration::from_millis(700));
                continue;
            }
            if let Ok(mut s) = self.conectar("espera") {
                if s.examine("INBOX").is_ok() {
                    // Pudo entrar algo mientras se conectaba.
                    self.avisar_revision(Senal::Revisar);
                    loop {
                        let inicio = Instant::now();
                        let r = {
                            let mut h = s.idle();
                            h.timeout(Duration::from_secs(5 * 60)).keepalive(false);
                            h.wait_while(|r| !matches!(r, UnsolicitedResponse::Exists(_) | UnsolicitedResponse::Expunge(_) | UnsolicitedResponse::Fetch { .. } | UnsolicitedResponse::Vanished { .. }))
                        };
                        if !self.vivo() || r.is_err() || !self.atento.load(SeqCst) {
                            break;
                        }
                        if r.is_ok_and(|x| x == imap::extensions::idle::WaitOutcome::MailboxChanged) {
                            (self.comun.avisar)(Aviso::Despierta);
                            self.avisar_revision(Senal::Revisar);
                        }
                        // Si el servidor corta la espera de inmediato, no insistir sin pausa.
                        if inicio.elapsed() < Duration::from_millis(300) {
                            std::thread::sleep(Duration::from_secs(1));
                        }
                    }
                }
            }
            let v = self.vueltas.load(SeqCst);
            for _ in 0..40 {
                if !self.vivo() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(500));
                // En cuanto la otra conexión lo logra, esta también.
                if self.vueltas.load(SeqCst) != v {
                    break;
                }
            }
        }
    }

    // ───────────── Consultas ─────────────

    pub fn resumen(&self) -> Res<Value> {
        let g = self.b();
        let mut q = g
            .prepare("SELECT c.id,c.nombre,c.papel,c.elegible,COUNT(m.id),COALESCE(SUM(m.visto=0),0),COALESCE(SUM(m.pendiente),0) FROM carpetas c LEFT JOIN mensajes m ON m.carpeta=c.id GROUP BY c.id ORDER BY c.nombre COLLATE NOCASE")
            .map_err(e)?;
        let l: Vec<Value> = q
            .query_map([], |r| {
                Ok(json!({"id": r.get::<_, i64>(0)?, "nombre": r.get::<_, String>(1)?, "papel": r.get::<_, String>(2)?, "elegible": r.get::<_, bool>(3)?,
                    "total": r.get::<_, i64>(4)?, "sin_abrir": r.get::<_, i64>(5)?, "pendientes": r.get::<_, i64>(6)?}))
            })
            .map_err(e)?
            .collect::<Result<_, _>>()
            .map_err(e)?;
        let espacio: Option<String> = g.query_row("SELECT valor FROM datos WHERE clave='espacio'", [], |r| r.get(0)).optional().unwrap_or(None);
        let espacio = espacio.and_then(|t| t.split_once(' ').map(|(a, b)| json!({"usado": a.parse::<u64>().unwrap_or(0), "total": b.parse::<u64>().unwrap_or(0)})));
        let peso: i64 = g.query_row("SELECT COALESCE(SUM(tam),0) FROM mensajes", [], |r| r.get(0)).map_err(e)?;
        let x = seguro(&self.estado).clone();
        let c = seguro(&self.cuenta).clone();
        Ok(json!({"espacio": espacio, "peso": peso / 1024, "cuenta": c, "carpetas": l, "conexion": x.conexion, "detalle": x.detalle, "primera_vez": x.primera_vez}))
    }

    /// Correos de una carpeta: primero los sin abrir y los pendientes, luego los demás; en cada grupo, del más reciente al más antiguo.
    /// Sin carpeta se busca en todas.
    pub fn lista(&self, carpeta: Option<i64>, filtro: &str, busca: &str, desde: i64, cuantos: i64) -> Res<Value> {
        if let (Some(c), 0) = (carpeta, desde) {
            if self.activa.swap(c, Relaxed) != c {
                self.avisar_revision(Senal::Carpeta(c));
            }
        }
        let mut donde = vec!["1".to_string()];
        let mut p: Vec<rusqlite::types::Value> = vec![];
        if let Some(c) = carpeta {
            donde.push("m.carpeta=?".into());
            p.push(c.into());
        }
        match filtro {
            "sin_abrir" => donde.push("m.visto=0".into()),
            "pendientes" => donde.push("m.pendiente=1".into()),
            "adjuntos" => donde.push("m.adjuntos>0".into()),
            _ => {}
        }
        for palabra in base::normalizar(busca).split_whitespace() {
            donde.push("instr(m.busca,?)>0".into());
            p.push(palabra.to_string().into());
        }
        let donde = donde.join(" AND ");
        let g = self.b();
        let total: i64 = g.query_row(&format!("SELECT COUNT(*) FROM mensajes m WHERE {donde}"), rusqlite::params_from_iter(&p), |r| r.get(0)).map_err(e)?;
        let orden = if carpeta.is_some() { "(m.visto=0 OR m.pendiente) DESC, m.fecha DESC, m.id DESC" } else { "m.fecha DESC, m.id DESC" };
        p.push(cuantos.clamp(1, 500).into());
        p.push(desde.into());
        let mut q = g
            .prepare(&format!(
                "SELECT m.id,m.de_nombre,m.de_correo,m.para,m.asunto,m.fecha,m.visto,m.pendiente,m.respondido,m.adjuntos,m.extracto,m.carpeta,c.nombre,c.papel
                 FROM mensajes m JOIN carpetas c ON c.id=m.carpeta WHERE {donde} ORDER BY {orden} LIMIT ? OFFSET ?"
            ))
            .map_err(e)?;
        let l: Vec<Value> = q
            .query_map(rusqlite::params_from_iter(&p), |r| {
                let para: Vec<Value> = serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default();
                Ok(json!({"id": r.get::<_, i64>(0)?, "de": {"nombre": r.get::<_, String>(1)?, "correo": r.get::<_, String>(2)?}, "para": para, "asunto": r.get::<_, String>(4)?,
                    "fecha": r.get::<_, i64>(5)?, "visto": r.get::<_, bool>(6)?, "pendiente": r.get::<_, bool>(7)?, "respondido": r.get::<_, bool>(8)?, "adjuntos": r.get::<_, i64>(9)?,
                    "extracto": r.get::<_, String>(10)?, "carpeta": r.get::<_, i64>(11)?, "carpeta_nombre": r.get::<_, String>(12)?, "papel": r.get::<_, String>(13)?}))
            })
            .map_err(e)?
            .collect::<Result<_, _>>()
            .map_err(e)?;
        Ok(json!({"total": total, "mensajes": l}))
    }

    pub fn contactos(&self, busca: &str) -> Res<Value> {
        let g = self.b();
        let mut q = g.prepare("SELECT nombre,correo FROM contactos ORDER BY veces DESC LIMIT 3000").map_err(e)?;
        let l: Vec<(String, String)> = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(e)?.collect::<Result<_, _>>().map_err(e)?;
        let b = base::normalizar(busca.trim());
        Ok(l.into_iter().filter(|(n, c)| base::normalizar(n).contains(&b) || c.contains(&b)).take(6).map(|(n, c)| json!({"nombre": n, "correo": c})).collect())
    }

    /// El correo exactamente como está en el servidor.
    pub fn crudo(&self, id: i64) -> Res<Vec<u8>> {
        let copia: Option<Vec<u8>> = self.b().query_row("SELECT crudo FROM cuerpos WHERE id=?", [id], |r| r.get(0)).optional().map_err(e)?;
        if let Some(b) = copia {
            return Ok(b);
        }
        let (c, uids) = self.ubicar(&[id])?.into_iter().next().ok_or("Ese correo ya no está en la carpeta.")?;
        let b = self
            .con_sesion(|s| {
                self.elegir(s, &c, true)?;
                let r = s.uid_fetch(conjunto(&uids), "(UID BODY.PEEK[])")?;
                let b = r.iter().find_map(|f| f.body().map(<[u8]>::to_vec));
                Ok(b)
            })?
            .ok_or("Ese correo ya no está en el servidor.")?;
        self.guardar_cuerpo(id, &b)?;
        Ok(b)
    }

    pub fn abrir(&self, id: i64) -> Res<Value> {
        let crudo = self.crudo(id)?;
        let mut v = mensaje::vista(&crudo);
        let r: Value = self
            .b()
            .query_row(
                "SELECT m.de_nombre,m.de_correo,m.asunto,m.fecha,m.visto,m.pendiente,m.respondido,m.carpeta,c.nombre,c.papel,m.tam,m.mid FROM mensajes m JOIN carpetas c ON c.id=m.carpeta WHERE m.id=?",
                [id],
                |r| {
                    Ok(json!({"id": id, "de": {"nombre": r.get::<_, String>(0)?, "correo": r.get::<_, String>(1)?}, "asunto": r.get::<_, String>(2)?, "fecha": r.get::<_, i64>(3)?,
                        "visto": r.get::<_, bool>(4)?, "pendiente": r.get::<_, bool>(5)?, "respondido": r.get::<_, bool>(6)?, "carpeta": r.get::<_, i64>(7)?,
                        "carpeta_nombre": r.get::<_, String>(8)?, "papel": r.get::<_, String>(9)?, "tam": r.get::<_, i64>(10)?, "mid": r.get::<_, String>(11)?}))
                },
            )
            .optional()
            .map_err(e)?
            .ok_or("Ese correo ya no está en la carpeta.")?;
        for (k, x) in r.as_object().unwrap() {
            v[k] = x.clone();
        }
        v["propio"] = json!(v["de"]["correo"].as_str().is_some_and(|c| c.eq_ignore_ascii_case(&self.correo)));
        Ok(v)
    }

    // ───────────── Acciones ─────────────

    /// Ejecuta algo en el servidor; si la conexión guardada ya se cerró, abre otra y repite una vez.
    fn con_sesion<R>(&self, f: impl Fn(&mut Sesion) -> Result<R, Falla>) -> Res<R> {
        let mut g = seguro(&self.acciones);
        let reusada = g.is_some();
        for intento in 0..2 {
            if g.is_none() {
                *g = Some(self.conectar("acciones").map_err(|f| match f {
                    Fallo::Red(_) => "Sin conexión con el servidor. Intente de nuevo cuando vuelva el internet.".to_string(),
                    f => f.texto(),
                })?);
            }
            match f(g.as_mut().unwrap()) {
                Ok(r) => return Ok(r),
                Err(Falla::Local(x)) => return Err(x),
                Err(Falla::Imap(x)) => {
                    if es_red(&x) {
                        *g = None;
                        if intento == 0 && reusada {
                            continue;
                        }
                    }
                    return Err(texto(x));
                }
            }
        }
        unreachable!()
    }

    /// Entra a una carpeta y confirma que su numeración es la de la copia: así nunca se toca un correo equivocado.
    fn elegir(&self, s: &mut Sesion, c: &Carpeta, solo_leer: bool) -> Result<(), Falla> {
        let m = if solo_leer { s.examine(&c.servidor)? } else { s.select(&c.servidor)? };
        if m.uid_validity != c.validez {
            self.avisar_revision(Senal::Carpeta(c.id));
            return Err(Falla::Local("La carpeta cambió en el servidor. Se está actualizando; intente de nuevo en un momento.".into()));
        }
        Ok(())
    }

    /// Agrupa los correos por la carpeta en que están.
    fn ubicar(&self, ids: &[i64]) -> Res<Vec<(Carpeta, Vec<u32>)>> {
        let g = self.b();
        let mut m: Vec<(i64, Vec<u32>)> = vec![];
        for id in ids {
            let f: Option<(i64, u32)> = g.query_row("SELECT carpeta,uid FROM mensajes WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional().map_err(e)?;
            if let Some((c, u)) = f {
                match m.iter_mut().find(|x| x.0 == c) {
                    Some(x) => x.1.push(u),
                    None => m.push((c, vec![u])),
                }
            }
        }
        m.into_iter().map(|(c, u)| Ok((base::carpeta(&g, c)?, u))).collect()
    }

    fn olvidar(&self, c: &Carpeta, uids: &[u32]) -> Res<()> {
        // Un candado a la vez, para no trabarse con la revisión que corre en paralelo.
        seguro(&self.idos).extend(uids.iter().map(|u| (c.id, *u)));
        let mut g = self.b();
        let t = g.transaction().map_err(e)?;
        for u in uids {
            t.execute("DELETE FROM mensajes WHERE carpeta=? AND uid=?", params![c.id, u]).map_err(e)?;
        }
        t.commit().map_err(e)
    }

    /// `marca`: "visto" o "pendiente". Pendiente se guarda como destacado (estrella), que también se ve en la web de Spaceship.
    pub fn marcar(&self, ids: &[i64], marca: &str, valor: bool) -> Res<()> {
        let (bandera, columna) = match marca {
            "visto" => ("\\Seen", "visto"),
            "pendiente" => ("\\Flagged", "pendiente"),
            "respondido" => ("\\Answered", "respondido"),
            _ => return Err("Marca desconocida".into()),
        };
        let grupos = self.ubicar(ids)?;
        let _uno = seguro(&self.marcando);
        self.marcas.fetch_add(1, SeqCst);
        let r = self.marcar_grupos(&grupos, bandera, columna, valor);
        self.marcas.fetch_add(1, SeqCst);
        for (c, _) in &grupos {
            self.avisar_revision(Senal::Carpeta(c.id));
        }
        self.cambio();
        r
    }

    fn marcar_grupos(&self, grupos: &[(Carpeta, Vec<u32>)], bandera: &str, columna: &str, valor: bool) -> Res<()> {
        for (c, uids) in grupos {
            for lote in uids.chunks(300) {
                self.con_sesion(|s| {
                    self.elegir(s, c, false)?;
                    s.uid_store(conjunto(lote), format!("{}FLAGS.SILENT ({bandera})", if valor { '+' } else { '-' }))?;
                    Ok(())
                })?;
                let g = self.b();
                for u in lote {
                    g.execute(&format!("UPDATE mensajes SET {columna}=? WHERE carpeta=? AND uid=?"), params![valor, c.id, u]).map_err(e)?;
                }
            }
        }
        Ok(())
    }

    pub fn mover(&self, ids: &[i64], destino: i64) -> Res<()> {
        let d = base::carpeta(&self.b(), destino)?;
        if !d.elegible {
            return Err("En esa carpeta no se pueden guardar correos.".into());
        }
        for (c, uids) in self.ubicar(ids)? {
            if c.id == d.id {
                continue;
            }
            for lote in uids.chunks(300) {
                self.con_sesion(|s| {
                    self.elegir(s, &c, false)?;
                    let set = conjunto(lote);
                    if s.capabilities()?.has_str("MOVE") {
                        s.uid_mv(&set, &d.servidor)?;
                    } else {
                        s.uid_copy(&set, &d.servidor)?;
                        self.quitar(s, &set)?;
                    }
                    Ok(())
                })?;
                self.olvidar(&c, lote)?;
            }
        }
        self.avisar_revision(Senal::Carpeta(d.id));
        self.cambio();
        Ok(())
    }

    fn quitar(&self, s: &mut Sesion, set: &str) -> Result<(), Falla> {
        s.uid_store(set, "+FLAGS.SILENT (\\Deleted)")?;
        if s.capabilities()?.has_str("UIDPLUS") {
            s.uid_expunge(set)?;
        } else {
            s.expunge()?;
        }
        Ok(())
    }

    /// A la papelera; se puede recuperar.
    pub fn borrar(&self, ids: &[i64]) -> Res<()> {
        let p = base::por_papel(&self.b(), "papelera")?.ok_or("El buzón aún no tiene papelera. Espere a que termine de actualizarse.")?;
        self.mover(ids, p.id)
    }

    /// Eliminación definitiva. Solo se permite desde Papelera, Spam y Borradores.
    pub fn eliminar(&self, ids: &[i64]) -> Res<usize> {
        let grupos = self.ubicar(ids)?;
        if grupos.iter().any(|(c, _)| !matches!(c.papel.as_str(), "papelera" | "spam" | "borradores")) {
            return Err("Solo se elimina definitivamente desde Papelera, Spam o Borradores.".into());
        }
        let mut n = 0;
        for (c, uids) in grupos {
            for lote in uids.chunks(300) {
                self.con_sesion(|s| {
                    self.elegir(s, &c, false)?;
                    self.quitar(s, &conjunto(lote))
                })?;
                self.olvidar(&c, lote)?;
                n += lote.len();
            }
        }
        self.cambio();
        Ok(n)
    }

    /// Elimina todo lo que se ve en Papelera o Spam. Lo que haya entrado después de confirmar se queda.
    pub fn vaciar(&self, carpeta: i64) -> Res<usize> {
        let ids: Vec<i64> = {
            let g = self.b();
            if !matches!(base::carpeta(&g, carpeta)?.papel.as_str(), "papelera" | "spam") {
                return Err("Solo se pueden vaciar la Papelera y Spam.".into());
            }
            let mut q = g.prepare("SELECT id FROM mensajes WHERE carpeta=?").map_err(e)?;
            let r = q.query_map([carpeta], |r| r.get(0)).map_err(e)?.collect::<Result<_, _>>().map_err(e)?;
            r
        };
        self.eliminar(&ids)
    }

    /// Devuelve a Recibidos o a Enviados, según quién lo escribió.
    pub fn devolver(&self, ids: &[i64]) -> Res<()> {
        let (propios, ajenos): (Vec<i64>, Vec<i64>) = {
            let g = self.b();
            ids.iter().partition(|id| g.query_row("SELECT de_correo FROM mensajes WHERE id=?", [id], |r| r.get::<_, String>(0)).is_ok_and(|c| c.eq_ignore_ascii_case(&self.correo)))
        };
        for (l, papel) in [(propios, "enviados"), (ajenos, "recibidos")] {
            if !l.is_empty() {
                let c = base::por_papel(&self.b(), papel)?.ok_or("El buzón aún se está actualizando.")?;
                self.mover(&l, c.id)?;
            }
        }
        Ok(())
    }

    fn ruta(&self, bloque: &str, nombre: Option<&str>) -> Res<String> {
        let g = self.b();
        let dato = |k: &str| g.query_row("SELECT valor FROM datos WHERE clave=?", [k], |r| r.get::<_, String>(0)).map_err(|_| "El buzón aún se está actualizando. Intente en un momento.".to_string());
        let (pre, sep) = (dato("prefijo")?, dato("separador")?);
        // Si el bloque ya existe se respeta cómo está escrito en el servidor.
        let raiz = base::por_papel(&g, &format!("bloque:{bloque}"))?.map(|c| c.servidor).unwrap_or(format!("{pre}{bloque}"));
        Ok(match nombre {
            Some(n) => format!("{raiz}{sep}{}", carpetas::codificar(&carpetas::proteger(n))),
            None => raiz,
        })
    }

    fn registrar(&self, servidor: &str, nombre: &str, papel: &str) -> Res<i64> {
        let g = self.b();
        g.execute("INSERT OR IGNORE INTO carpetas(servidor,nombre,papel) VALUES(?,?,?)", params![servidor, nombre, papel]).map_err(e)?;
        g.query_row("SELECT id FROM carpetas WHERE servidor=?", [servidor], |r| r.get(0)).map_err(e)
    }

    /// Crea una carpeta dentro de Clientes, Casos o Varios (o el bloque mismo, sin nombre) y devuelve su número.
    pub fn crear_carpeta(&self, bloque: &str, nombre: Option<&str>) -> Res<i64> {
        let bloque = *BLOQUES.iter().find(|b| **b == bloque).ok_or("Bloque desconocido")?;
        let nombre = nombre.map(carpetas::nombre_valido).transpose()?;
        let crear = |servidor: &str| {
            self.con_sesion(|s| match s.create(servidor) {
                Ok(()) => Ok(drop(s.subscribe(servidor))),
                Err(imap::Error::No(n)) if n.information.to_uppercase().contains("EXISTS") => Ok(()),
                Err(x) => Err(x.into()),
            })
        };
        let raiz = self.ruta(bloque, None)?;
        let previo = base::por_papel(&self.b(), &format!("bloque:{bloque}"))?;
        let id_raiz = match previo {
            Some(c) if c.elegible => c.id,
            _ => {
                crear(&raiz)?;
                self.b().execute("UPDATE carpetas SET elegible=1 WHERE servidor=?", [&raiz]).map_err(e)?;
                self.registrar(&raiz, bloque, &format!("bloque:{bloque}"))?
            }
        };
        let Some(nombre) = nombre else { return Ok(id_raiz) };
        self.sin_repetir(bloque, &nombre, None)?;
        let servidor = self.ruta(bloque, Some(&nombre))?;
        crear(&servidor)?;
        let id = self.registrar(&servidor, &nombre, &format!("en:{bloque}"))?;
        self.avisar_revision(Senal::Carpeta(id));
        self.cambio();
        Ok(id)
    }

    fn sin_repetir(&self, bloque: &str, nombre: &str, menos: Option<i64>) -> Res<()> {
        let papel = format!("en:{bloque}");
        let igual = base::carpetas(&self.b())?.into_iter().any(|c| c.papel == papel && Some(c.id) != menos && base::normalizar(&c.nombre) == base::normalizar(nombre));
        if igual { Err(format!("Ya existe “{nombre}” en {bloque}.")) } else { Ok(()) }
    }

    pub fn renombrar_carpeta(&self, id: i64, nombre: &str) -> Res<()> {
        let c = base::carpeta(&self.b(), id)?;
        let bloque = c.papel.strip_prefix("en:").ok_or("Esa carpeta no se puede renombrar.")?.to_string();
        let nombre = carpetas::nombre_valido(nombre)?;
        if nombre == c.nombre {
            return Ok(());
        }
        self.sin_repetir(&bloque, &nombre, Some(id))?;
        let nueva = self.ruta(&bloque, Some(&nombre))?;
        self.con_sesion(|s| {
            s.rename(&c.servidor, &nueva)?;
            let _ = s.unsubscribe(&c.servidor);
            let _ = s.subscribe(&nueva);
            Ok(())
        })?;
        self.b().execute("UPDATE carpetas SET servidor=?, nombre=? WHERE id=?", params![nueva, nombre, id]).map_err(e)?;
        self.cambio();
        Ok(())
    }

    /// Solo se quita una carpeta vacía: aquí nunca se pierden correos.
    pub fn quitar_carpeta(&self, id: i64) -> Res<()> {
        let c = base::carpeta(&self.b(), id)?;
        if !c.papel.starts_with("en:") {
            return Err("Esa carpeta no se puede quitar.".into());
        }
        self.con_sesion(|s| {
            let n = s.status(&c.servidor, "(MESSAGES)")?.exists;
            if n > 0 {
                return Err(Falla::Local(format!("La carpeta tiene {n} correo{}. Trasládelos o bórrelos antes de quitarla.", if n == 1 { "" } else { "s" })));
            }
            s.delete(&c.servidor)?;
            let _ = s.unsubscribe(&c.servidor);
            Ok(())
        })?;
        self.b().execute("DELETE FROM carpetas WHERE id=?", [id]).map_err(e)?;
        self.cambio();
        Ok(())
    }

    // ───────────── Envío ─────────────

    fn hilo(&self, id: i64) -> Option<Hilo> {
        let crudo = self.crudo(id).ok()?;
        let m = mensaje::leer(&crudo)?;
        let responde = m.message_id()?.to_string();
        let mut referencias = mensaje::ids(m.references());
        if referencias.is_empty() {
            referencias = mensaje::ids(m.in_reply_to());
        }
        referencias.retain(|r| *r != responde);
        // Las primeras y las últimas bastan para mantener unida la conversación.
        if referencias.len() > 20 {
            referencias.drain(1..referencias.len() - 19);
        }
        referencias.push(responde.clone());
        Some(Hilo { responde, referencias })
    }

    fn preparar(&self, r: &mut Redactado, borrador: bool) -> Res<(Vec<lettre::Address>, String, Vec<u8>, Vec<u8>)> {
        let para = match r.destinatarios() {
            Err(x) if !borrador => return Err(x),
            x => x.unwrap_or_default(),
        };
        let mut archivos: Vec<Archivo> = vec![];
        if let Some(o) = &r.de_original {
            let crudo = self.crudo(o.id)?;
            let m = mensaje::leer(&crudo).ok_or("No se pudo leer el correo original.")?;
            archivos.extend(mensaje::adjuntos(&m).into_iter().enumerate().filter(|(i, _)| o.indices.contains(i)).map(|(_, a)| Archivo { nombre: a.nombre, tipo: a.tipo, datos: a.datos }));
        }
        for f in &r.anexos {
            let ruta = seguro(&self.comun.anexos).get(f).cloned().ok_or("Uno de los adjuntos ya no está disponible. Quítelo y agréguelo de nuevo.")?;
            let nombre = ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let datos = std::fs::read(&ruta).map_err(|_| format!("No se pudo leer “{nombre}”. Quizá se movió o está abierto en otro programa."))?;
            archivos.push(Archivo { tipo: enviar::tipo_de(&nombre).into(), nombre, datos });
        }
        // 50 MB es el tope de Spaceship; al adjuntar, los archivos crecen alrededor de un 37 %.
        let peso: usize = archivos.iter().map(|a| a.datos.len()).sum();
        if peso > 36 << 20 {
            return Err(format!("Los adjuntos pesan {} MB y el tope es de unos 36 MB. Envíelos en varios correos o por enlace.", peso >> 20));
        }
        let hilo = r.responde_a.filter(|_| !r.reenvia).and_then(|id| self.hilo(id));
        let mid = enviar::identificador(&self.correo);
        let nombre = seguro(&self.cuenta).nombre.clone();
        let ahora = chrono::Utc::now().timestamp();
        let copia = enviar::armar(&nombre, &self.correo, r, &mid, hilo.as_ref(), archivos, true, ahora)?;
        let sale = if r.cco.is_empty() { copia.clone() } else { sin_cco(&copia) };
        Ok((para, mid, sale, copia))
    }

    /// Envía y guarda la copia en Enviados. Devuelve un aviso si se envió pero algo secundario falló.
    pub fn enviar(&self, mut r: Redactado) -> Res<Option<String>> {
        use lettre::Transport;
        let (para, mid, sale, copia) = self.preparar(&mut r, false)?;
        if para.is_empty() {
            return Err("Escriba al menos un destinatario.".into());
        }
        if para.len() > 50 {
            return Err("Spaceship permite hasta 50 destinatarios por correo.".into());
        }
        let clave = self.comun.claves.leer(&self.correo).ok_or_else(|| Fallo::Clave.texto())?;
        let c = seguro(&self.cuenta).clone();
        let sobre = lettre::address::Envelope::new(Some(self.correo.parse().map_err(|_| "El correo de la cuenta no es válido.")?), para).map_err(|x| x.to_string())?;
        conexion::enviar(&c, &clave).map_err(|f| f.texto())?.send_raw(&sobre, &sale).map_err(|x| conexion::fallo_smtp(&x).texto())?;
        // Desde aquí el correo ya salió: ningún fallo debe hacer creer que no se envió.
        let mut aviso = None;
        if self.guardar_en("enviados", &copia, &mid, "\\Seen").is_err() {
            aviso = Some("El correo se envió, pero no se pudo guardar la copia en Enviados.".to_string());
        }
        if let Some(id) = r.responde_a {
            if !r.reenvia {
                let _ = self.marcar(&[id], "respondido", true);
                let _ = self.marcar(&[id], "pendiente", false);
            }
        }
        if let Some(b) = r.borrador {
            let _ = self.eliminar(&[b]);
        }
        Ok(aviso)
    }

    pub fn guardar_borrador(&self, mut r: Redactado) -> Res<()> {
        let (_, mid, _, copia) = self.preparar(&mut r, true)?;
        self.guardar_en("borradores", &copia, &mid, "\\Seen \\Draft")?;
        if let Some(b) = r.borrador {
            let _ = self.eliminar(&[b]);
        }
        Ok(())
    }

    /// Guarda un correo en una carpeta, salvo que el servidor ya lo haya puesto ahí.
    fn guardar_en(&self, papel: &str, crudo: &[u8], mid: &str, banderas: &str) -> Res<()> {
        let c = base::por_papel(&self.b(), papel)?.ok_or("El buzón aún se está actualizando.")?;
        self.con_sesion(|s| {
            s.examine(&c.servidor)?;
            if !s.uid_search(format!("HEADER Message-ID \"{mid}\""))?.is_empty() {
                return Ok(());
            }
            let mut a = s.append(&c.servidor, crudo);
            for b in banderas.split(' ') {
                a.flag(match b {
                    "\\Draft" => Flag::Draft,
                    _ => Flag::Seen,
                });
            }
            a.finish()?;
            Ok(())
        })?;
        self.avisar_revision(Senal::Carpeta(c.id));
        Ok(())
    }
}

/// El mismo correo sin el encabezado de copia oculta.
fn sin_cco(b: &[u8]) -> Vec<u8> {
    let fin = b.windows(4).position(|w| w == b"\r\n\r\n").map_or(b.len(), |i| i + 2);
    let mut sale = vec![];
    let mut saltar = false;
    for l in b[..fin].split_inclusive(|c| *c == b'\n') {
        if !matches!(l.first(), Some(b' ' | b'\t')) {
            saltar = l.len() >= 4 && l[..4].eq_ignore_ascii_case(b"bcc:");
        }
        if !saltar {
            sale.extend_from_slice(l);
        }
    }
    sale.extend_from_slice(&b[fin..]);
    sale
}

pub enum Falla {
    Imap(imap::Error),
    Local(String),
}
impl From<imap::Error> for Falla {
    fn from(x: imap::Error) -> Self {
        Falla::Imap(x)
    }
}
impl From<String> for Falla {
    fn from(x: String) -> Self {
        Falla::Local(x)
    }
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn copia_oculta() {
        let c = b"To: a@b.com\r\nBcc: x@y.com,\r\n z@y.com\r\nSubject: Bcc: no\r\n\r\nBcc: cuerpo\r\n\r\nfin";
        assert_eq!(super::sin_cco(c), b"To: a@b.com\r\nSubject: Bcc: no\r\n\r\nBcc: cuerpo\r\n\r\nfin");
    }
}
