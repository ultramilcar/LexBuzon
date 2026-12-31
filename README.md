# LexBuzon

Correo electrónico para Windows y Android, con el motor en Rust. Viene listo para los buzones de Spaceship y admite cualquier proveedor con IMAP y SMTP.

- Windows: [instalador más reciente](https://github.com/ultramilcar/LexBuzon/releases/latest).
- Android 11 o posterior: el archivo `LexBuzon.apk` de la versión más nueva que empiece por `android-v` en [Releases](https://github.com/ultramilcar/LexBuzon/releases).

## Qué hay aquí

- `nucleo/` — motor de correo compartido (recibir, enviar, sincronizar, exportar).
- `src-tauri/` — programa de Windows: ventana, credenciales, PDF, avisos y actualizaciones.
- `android/` — aplicación de Android: ventana, llaves, PDF, avisos y actualizaciones, sin Gradle ni bibliotecas de terceros en Java.
- `ui/` — interfaz de Windows; `ui/movil/` — interfaz del teléfono.
- `pruebas/` — servidor de correo de prueba, correos ficticios y recorridos automáticos.

## Privacidad

- La aplicación se conecta directo al servidor de correo; nada pasa por otros servidores.
- La contraseña se guarda en el Administrador de credenciales de Windows o cifrada con una llave del Android Keystore, nunca legible en un archivo.
- La copia para leer sin conexión queda en `%APPDATA%\sv.bernardofunes.lexbuzon` o en el espacio privado de la aplicación en el teléfono. En Android no se copia a la nube.
- Las imágenes de internet dentro de los correos se bloquean hasta que el usuario pide verlas.
- Aparte del correo, solo consulta GitHub (versiones nuevas) y, si el usuario lo activa, Gravatar (fotos) y Google Drive.
- Drive se consulta con permiso de solo lectura, que se da en el navegador del usuario. El pase se guarda junto a la contraseña del correo.

Este repositorio no contiene correos, contraseñas ni datos de clientes. Todo lo que hay en `pruebas/` es ficticio.

## Probar y publicar

`pruebas/servidor.sh` levanta un servidor Dovecot local (Linux) y `LEXBUZON_SERVIDOR=1 cargo test -p nucleo` prueba el motor contra él. `pruebas/telefono.py` recorre la aplicación instalada en un Android virtual.

Cada envío a `main` publica solo lo que tenga un número nuevo: Windows en `src-tauri/tauri.conf.json`, Android en `android/version.txt`. El permiso de Drive se incluye al construir, desde los secretos `DRIVE_ID` y `DRIVE_SECRETO`; en Google es de uso personal, así que solo sirve para la cuenta que lo creó.

La firma de Android sale del secreto `FIRMA` del repositorio; si se pierde o cambia, los teléfonos rechazarán las actualizaciones.
