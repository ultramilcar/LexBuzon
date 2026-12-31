//! Puente entre la aplicación de Android (Java) y el motor de correo (Rust).
use jni::{
    objects::{GlobalRef, JClass, JObject, JString, JValue},
    sys::{jboolean, jint, jstring},
    JNIEnv, JavaVM,
};
use nucleo::{motor::Medida, Aviso, Buzones, Claves};
use serde_json::{json, Value};
use std::{panic::{catch_unwind, AssertUnwindSafe}, sync::OnceLock, time::Duration};

static JAVA: OnceLock<(JavaVM, GlobalRef)> = OnceLock::new();
static BUZONES: OnceLock<Buzones> = OnceLock::new();

/// Llama a un método estático de `Nucleo` desde cualquier hilo.
fn java<R>(f: impl FnOnce(&mut JNIEnv, &JClass) -> jni::errors::Result<R>) -> Option<R> {
    let (vm, clase) = JAVA.get()?;
    let mut env = vm.attach_current_thread().ok()?;
    let _ = env.push_local_frame(16);
    // SAFETY: `clase` es una referencia global a una clase, viva mientras viva el proceso.
    let c = unsafe { JClass::from_raw(clase.as_obj().as_raw()) };
    let r = f(&mut env, &c);
    if r.is_err() && env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
    // SAFETY: no se devuelve ninguna referencia local.
    let _ = unsafe { env.pop_local_frame(&JObject::null()) };
    r.ok()
}

/// Las contraseñas se cifran en Java, con una llave que no sale del Android Keystore.
struct Caja;
impl Claves for Caja {
    fn leer(&self, correo: &str) -> Option<String> {
        java(|e, c| {
            let a = e.new_string(correo)?;
            let r = e.call_static_method(c, "leerClave", "(Ljava/lang/String;)Ljava/lang/String;", &[JValue::Object(&a)])?.l()?;
            if r.is_null() {
                return Ok(None);
            }
            Ok(Some(e.get_string(&JString::from(r))?.into()))
        })
        .flatten()
    }
    fn guardar(&self, correo: &str, clave: &str) -> Result<(), String> {
        let bien = java(|e, c| {
            let (a, b) = (e.new_string(correo)?, e.new_string(clave)?);
            e.call_static_method(c, "guardarClave", "(Ljava/lang/String;Ljava/lang/String;)Z", &[JValue::Object(&a), JValue::Object(&b)])?.z()
        });
        if bien == Some(true) { Ok(()) } else { Err("El teléfono no pudo guardar la contraseña de forma segura.".into()) }
    }
    fn borrar(&self, correo: &str) {
        java(|e, c| {
            let a = e.new_string(correo)?;
            e.call_static_method(c, "borrarClave", "(Ljava/lang/String;)V", &[JValue::Object(&a)])?.v()
        });
    }
}

fn avisar(a: Aviso) {
    let v = match a {
        Aviso::Cambio { cuenta } => json!({"tipo": "cambio", "cuenta": cuenta}),
        Aviso::Nuevo { cuenta, correos } => json!({"tipo": "nuevo", "cuenta": cuenta, "correos": correos}),
        Aviso::Despierta => json!({"tipo": "despierta"}),
    };
    java(|e, c| {
        let t = e.new_string(v.to_string())?;
        e.call_static_method(c, "aviso", "(Ljava/lang/String;)V", &[JValue::Object(&t)])?.v()
    });
}

fn medida(n: jint) -> Medida {
    if n == 0 { Medida::AHORRO } else { Medida::TELEFONO }
}
fn texto(env: &mut JNIEnv, t: &JString) -> String {
    env.get_string(t).map(Into::into).unwrap_or_default()
}
/// Ejecuta y devuelve {"bien": …} o {"mal": "…"}. Un error interno no cierra la aplicación.
fn responder(env: &mut JNIEnv, f: impl FnOnce(&Buzones) -> Result<Value, String>) -> jstring {
    let r = catch_unwind(AssertUnwindSafe(|| f(BUZONES.get().ok_or("El correo aún no ha iniciado.")?))).unwrap_or_else(|_| Err("Algo falló por dentro. Intente de nuevo.".into()));
    let v = match r {
        Ok(v) => json!({"bien": v}),
        Err(e) => json!({"mal": e}),
    };
    env.new_string(v.to_string()).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_bernardofunes_lexbuzon_Nucleo_iniciar(mut env: JNIEnv, clase: JClass, dir: JString, atento: jboolean, m: jint) -> jstring {
    let dir = texto(&mut env, &dir);
    if let (Ok(vm), Ok(c)) = (env.get_java_vm(), env.new_global_ref(&clase)) {
        let _ = JAVA.set((vm, c));
    }
    if BUZONES.get().is_none() {
        match Buzones::abrir_con(dir.into(), Box::new(Caja), Box::new(avisar), atento != 0, medida(m)) {
            Ok(b) => drop(BUZONES.set(b)),
            Err(e) => return responder(&mut env, |_| Err(e.clone())),
        }
    }
    responder(&mut env, |_| Ok(Value::Null))
}

#[no_mangle]
pub extern "system" fn Java_com_bernardofunes_lexbuzon_Nucleo_orden(mut env: JNIEnv, _: JClass, que: JString, datos: JString) -> jstring {
    let (que, datos) = (texto(&mut env, &que), texto(&mut env, &datos));
    responder(&mut env, |b| b.orden(&que, &serde_json::from_str(&datos).map_err(|e| e.to_string())?))
}

/// Escribe en `ruta` un adjunto, el correo original o el documento para PDF, y devuelve su nombre.
#[no_mangle]
pub extern "system" fn Java_com_bernardofunes_lexbuzon_Nucleo_archivo(mut env: JNIEnv, _: JClass, que: JString, datos: JString, ruta: JString, version: JString) -> jstring {
    let (que, datos, ruta, version) = (texto(&mut env, &que), texto(&mut env, &datos), texto(&mut env, &ruta), texto(&mut env, &version));
    responder(&mut env, |b| {
        let v: Value = serde_json::from_str(&datos).map_err(|e| e.to_string())?;
        let (nombre, tipo, contenido) = match que.as_str() {
            "adjunto" => {
                let a = b.adjunto(&v)?;
                (a.nombre, a.tipo, a.datos)
            }
            "original" => (String::new(), "message/rfc822".into(), b.crudo(&v)?),
            "documento" => {
                let (html, nombre) = b.documento(&v, &version)?;
                (nombre, "text/html".into(), html.into_bytes())
            }
            _ => return Err("Archivo desconocido".into()),
        };
        std::fs::write(&ruta, contenido).map_err(|e| format!("No se pudo guardar: {e}"))?;
        Ok(json!({"nombre": nombre, "tipo": tipo, "peligroso": nucleo::mensaje::peligroso(&nombre)}))
    })
}

#[no_mangle]
pub extern "system" fn Java_com_bernardofunes_lexbuzon_Nucleo_anexar(mut env: JNIEnv, _: JClass, ruta: JString) -> jstring {
    let ruta = texto(&mut env, &ruta);
    responder(&mut env, |b| b.anexar(ruta.into()).ok_or("No se pudo leer ese archivo.".into()))
}

#[no_mangle]
pub extern "system" fn Java_com_bernardofunes_lexbuzon_Nucleo_atender(_: JNIEnv, _: JClass, si: jboolean) {
    if let Some(b) = BUZONES.get() {
        b.atender(si != 0);
    }
}
#[no_mangle]
pub extern "system" fn Java_com_bernardofunes_lexbuzon_Nucleo_medir(_: JNIEnv, _: JClass, m: jint) {
    if let Some(b) = BUZONES.get() {
        b.medir(medida(m));
    }
}
#[no_mangle]
pub extern "system" fn Java_com_bernardofunes_lexbuzon_Nucleo_renovar(_: JNIEnv, _: JClass) {
    if let Some(b) = BUZONES.get() {
        b.renovar();
    }
}
#[no_mangle]
pub extern "system" fn Java_com_bernardofunes_lexbuzon_Nucleo_revisar(_: JNIEnv, _: JClass, ms: jint) -> jboolean {
    BUZONES.get().is_some_and(|b| b.revisar_ya(Duration::from_millis(ms.max(0) as u64))) as jboolean
}
