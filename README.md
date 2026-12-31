# LexBuzon

Correo electrónico para Windows, hecho en Rust con Tauri. Viene listo para los buzones de Spaceship y admite cualquier proveedor con IMAP y SMTP.

El instalador más reciente está en [Releases](https://github.com/ultramilcar/LexBuzon/releases/latest).

- `nucleo/` — motor de correo (recibir, enviar, sincronizar, exportar). No depende de Windows: servirá también para Android.
- `src-tauri/` — programa de Windows: ventana, credenciales, PDF, avisos y actualizaciones.
- `ui/` — interfaz.
- `pruebas/` — servidor de correo de prueba, correos ficticios y recorrido automático.

## Privacidad

- El programa se conecta directo al servidor de correo; nada pasa por otros servidores.
- La contraseña se guarda en el Administrador de credenciales de Windows, nunca en un archivo.
- La copia para leer sin conexión queda en `%APPDATA%\sv.bernardofunes.lexbuzon`, en la computadora del usuario.
- Las imágenes de internet dentro de los correos se bloquean hasta que el usuario pide verlas.
- Aparte del correo, solo consulta GitHub (versiones nuevas) y, si está activado en Ajustes, Gravatar (fotos).

Este repositorio no contiene correos, contraseñas ni datos de clientes. Todo lo que hay en `pruebas/` es ficticio.

## Probar

`pruebas/servidor.sh` levanta un servidor Dovecot local (Linux) y `LEXBUZON_SERVIDOR=1 cargo test -p nucleo` prueba el motor contra él.
Cada envío a `main` con un número de versión nuevo en `src-tauri/tauri.conf.json` publica el instalador.
