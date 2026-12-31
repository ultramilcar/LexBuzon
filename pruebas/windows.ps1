# Recorre el programa instalado en Windows contra un servidor de correo de prueba en la misma computadora.
param([string]$Instalador)
$ErrorActionPreference = "Stop"
$programa = "$env:LOCALAPPDATA\LexBuzon\lexbuzon.exe"
New-Item -ItemType Directory -Force capturas, guardados | Out-Null
$cap = "$PWD\capturas"

function Escritorio($nombre) {
  Add-Type -AssemblyName System.Windows.Forms, System.Drawing
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $img = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  [System.Drawing.Graphics]::FromImage($img).CopyFromScreen(0, 0, 0, 0, $img.Size)
  $img.Save("$cap\$nombre.png")
}
function Exigir($bien, $que) { if ($bien) { "bien: $que" } else { Escritorio "falla"; throw "MAL: $que" } }
# Con la ventana oculta quedan auxiliares internas, que no cuentan.
function Ventana { Get-Process lexbuzon -ErrorAction SilentlyContinue | Where-Object MainWindowTitle -cmatch "^(\(\d+\) )?LexBuzon$" }

# Servidor de correo de prueba
Invoke-WebRequest "https://repo1.maven.org/maven2/com/icegreen/greenmail-standalone/2.1.3/greenmail-standalone-2.1.3.jar" -OutFile greenmail.jar
$java = "-Dgreenmail.smtps.hostname=127.0.0.1", "-Dgreenmail.smtps.port=9465", "-Dgreenmail.imaps.hostname=127.0.0.1", "-Dgreenmail.imaps.port=9993", "-Dgreenmail.users=ana:clave-de-prueba@prueba.test,luis:otra-clave@prueba.test", "-Dgreenmail.users.login=email", "-jar", "greenmail.jar"
Start-Process java -ArgumentList $java -RedirectStandardOutput greenmail.log -RedirectStandardError greenmail.err -WindowStyle Hidden
foreach ($i in 1..40) { if (Test-NetConnection 127.0.0.1 -Port 9993 -InformationLevel Quiet -WarningAction SilentlyContinue) { break }; Start-Sleep 1 }
python pruebas/sembrar.py 9993
if ($LASTEXITCODE) { Get-Content greenmail.log -Tail 20; throw "no se pudo sembrar" }

Start-Process $Instalador -ArgumentList "/S" -Wait
Exigir (Test-Path $programa) "se instala sin permisos de administrador"

# Puerto con que la prueba maneja la ventana.
foreach ($raiz in "HKCU:", "HKLM:") {
  $llave = "$raiz\Software\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments"
  New-Item -Force $llave | Out-Null
  New-ItemProperty -Force $llave -Name "lexbuzon.exe" -Value "--remote-debugging-port=9222 --remote-allow-origins=*" | Out-Null
}
$env:LEXBUZON_GUARDAR = "$PWD\guardados"
[IO.File]::WriteAllBytes("$PWD\guardados\Escrito de prueba.pdf", (New-Object byte[] 48000))
# Google simulado: el permiso de Drive se da en el navegador de Windows, como lo haría el usuario.
Start-Process python -ArgumentList "pruebas/google.py", "8098" -RedirectStandardError google.log -WindowStyle Hidden
$env:LEXBUZON_GOOGLE = "http://127.0.0.1:8098"
Start-Process $programa
Start-Sleep 12
Escritorio "00-escritorio"
$env:PYTHONIOENCODING = "utf-8"; $env:PYTHONUTF8 = "1"
python pruebas/recorrido.py $cap 9222
$fallo = $LASTEXITCODE
Escritorio "90-escritorio"
if ($fallo) { Get-Content greenmail.log -Tail 30; throw "el recorrido encontró fallas" }

Get-ChildItem guardados | Format-Table Name, Length
$pdf = Get-ChildItem guardados\*Certificaci*.pdf | Select-Object -First 1
$eml = Get-ChildItem guardados\*Certificaci*.eml | Select-Object -First 1
Exigir ($pdf.Length -gt 20000 -and $eml.Length -gt 300000) "guarda el PDF y el correo original"
$huella = (Get-FileHash -LiteralPath $eml.FullName -Algorithm SHA256).Hash.ToLower()
pip install --quiet pypdf
$texto = python -c "import pypdf,sys; print(' '.join(p.extract_text() for p in pypdf.PdfReader(sys.argv[1]).pages))" $pdf.FullName
Exigir (($texto -replace '\s', '') -match $huella) "la huella impresa en el PDF es la del correo original"
Copy-Item -LiteralPath $pdf.FullName "$cap\exportado.pdf"
Exigir ((cmdkey /list | Out-String) -match "LexBuzon") "la contraseña está en el Administrador de credenciales"
Exigir ((cmdkey /list | Out-String) -match "google-drive") "el pase de Drive está en el Administrador de credenciales"
Exigir (-not (Get-ChildItem "$env:APPDATA\sv.bernardofunes.lexbuzon" -Recurse -File -Include *.json | Select-String "pase-largo")) "el pase de Drive no queda en ningún archivo"
Exigir (-not (Get-ChildItem "$env:APPDATA\sv.bernardofunes.lexbuzon" -Recurse -File -Include *.json | Select-String "clave-de-prueba")) "la contraseña no queda en ningún archivo"

# Cerrar deja el programa junto al reloj; abrirlo otra vez muestra la misma ventana.
$p = Ventana; $id = $p.Id
$p.CloseMainWindow() | Out-Null; Start-Sleep 3
Get-Process lexbuzon | Format-Table Id, MainWindowHandle, MainWindowTitle | Out-String
Exigir (-not (Ventana) -and (Get-Process -Id $id -ErrorAction SilentlyContinue)) "al cerrar sigue activo sin ventana"
python -c "import sys; sys.argv=['x','9993','0']; import imaplib,ssl; m=imaplib.IMAP4_SSL('127.0.0.1',9993,ssl_context=ssl._create_unverified_context()); m.login('ana@prueba.test','clave-de-prueba'); m.append('INBOX',None,None,'From: Juzgado Ficticio <j@tribunal.test>\r\nTo: ana@prueba.test\r\nSubject: Aviso de prueba\r\nMessage-ID: <aviso@tribunal.test>\r\n\r\nTexto'.encode())"
Start-Sleep 4; Escritorio "92-aviso"
Start-Process $programa; Start-Sleep 5
Exigir ((Ventana).Id -eq $id) "al abrirlo de nuevo vuelve la misma ventana"

# Actualizar con el programa abierto: se cierra, se instala, vuelve a abrir y conserva la cuenta.
Start-Process $Instalador -ArgumentList "/P", "/UPDATE", "/R"
foreach ($i in 1..45) { Start-Sleep 2; $v = Ventana; if ($v -and $v.Id -ne $id) { break } }
Start-Sleep 10
Escritorio "91-actualizado"
Exigir ((Ventana) -and (Ventana).Id -ne $id) "se actualiza con el programa abierto y vuelve a abrir"
Exigir ((Get-Content "$env:APPDATA\sv.bernardofunes.lexbuzon\cuentas.json" -Raw) -match "ana@prueba.test") "conserva la cuenta"
Get-Process lexbuzon | Stop-Process -Force
