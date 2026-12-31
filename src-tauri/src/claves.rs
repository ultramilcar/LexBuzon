//! Contraseñas en el Administrador de credenciales de Windows, cifradas para el usuario. Nunca van a un archivo.
pub struct Credenciales;

#[cfg(windows)]
impl nucleo::Claves for Credenciales {
    fn leer(&self, correo: &str) -> Option<String> {
        keyring::Entry::new("LexBuzon", correo).ok()?.get_password().ok()
    }
    fn guardar(&self, correo: &str, clave: &str) -> Result<(), String> {
        keyring::Entry::new("LexBuzon", correo).and_then(|e| e.set_password(clave)).map_err(|e| format!("Windows no pudo guardar la contraseña: {e}"))
    }
    fn borrar(&self, correo: &str) {
        let _ = keyring::Entry::new("LexBuzon", correo).and_then(|e| e.delete_credential());
    }
}

/// Fuera de Windows solo se compila para revisar el código.
#[cfg(not(windows))]
impl nucleo::Claves for Credenciales {
    fn leer(&self, _: &str) -> Option<String> {
        None
    }
    fn guardar(&self, _: &str, _: &str) -> Result<(), String> {
        Err("Solo disponible en Windows.".into())
    }
    fn borrar(&self, _: &str) {}
}

#[cfg(all(test, windows))]
mod pruebas {
    use nucleo::Claves;
    #[test]
    fn ida_y_vuelta() {
        let c = super::Credenciales;
        c.guardar("prueba@lexbuzon.test", "ñandú & \"clave\" 123").unwrap();
        assert_eq!(c.leer("prueba@lexbuzon.test").as_deref(), Some("ñandú & \"clave\" 123"));
        c.borrar("prueba@lexbuzon.test");
        assert_eq!(c.leer("prueba@lexbuzon.test"), None);
    }
}
