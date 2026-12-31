"""Llena el buzón de prueba con correos ficticios."""
import imaplib, ssl, sys, zlib
from datetime import datetime, timedelta, timezone
from email.message import EmailMessage
from email.utils import format_datetime, make_msgid
P = int(sys.argv[1]) if len(sys.argv) > 1 else 9993
SV = timezone(timedelta(hours=-6)); AHORA = datetime.now(SV)
m = imaplib.IMAP4_SSL("127.0.0.1", P, ssl_context=ssl._create_unverified_context()); m.login("ana@prueba.test", "clave-de-prueba")
for c in ("Sent", "Spam", "Trash"): m.create(c)
PNG = (lambda z, c: b"\x89PNG\r\n\x1a\n" + b"".join(len(d).to_bytes(4, "big") + t + d + z.crc32(t + d).to_bytes(4, "big") for t, d in c))(zlib, [(b"IHDR", (120).to_bytes(4, "big") + (40).to_bytes(4, "big") + b"\x08\x02\0\0\0"), (b"IDAT", zlib.compress((b"\0" + b"\x6f\xa5\x8a" * 120) * 40)), (b"IEND", b"")])
def poner(de, asunto, texto, horas, banderas=None, carpeta="INBOX", html=None, adj=(), para="Ana Ejemplo <ana@prueba.test>", cc=None, extra=True, cid=False, auth="spf=pass smtp.mailfrom=x; dkim=pass header.d=x; dmarc=pass"):
    e = EmailMessage(); f = AHORA - timedelta(hours=horas)
    dom = de.split("@")[1].rstrip(">")
    e["From"], e["To"], e["Subject"], e["Date"], e["Message-ID"] = de, para, asunto, format_datetime(f), make_msgid(domain=dom)
    if cc: e["Cc"] = cc
    e.set_content(texto)
    if html:
        e.add_alternative(html, subtype="html")
        if cid: e.get_payload()[1].add_related(PNG, "image", "png", cid="<logo@x>")
    for n, t, d in adj: e.add_attachment(d, maintype=t.split("/")[0], subtype=t.split("/")[1], filename=n)
    b = e.as_bytes().replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
    if extra:
        t = format_datetime(f + timedelta(seconds=4))
        b = (f"Received: from mx.{dom} (mx.{dom} [203.0.113.7])\r\n\tby mail.prueba.test (Postfix) with ESMTPS id 4B2c9; {t}\r\n"
             f"Authentication-Results: mail.prueba.test; {auth.replace('=x', '='+dom)}\r\nReceived: from [10.0.0.4] by mx.{dom} with ESMTPSA; {format_datetime(f)}\r\n").encode() + b
    m.append(carpeta, banderas, imaplib.Time2Internaldate(f), b)
T = "Buenos días, Lic. Ejemplo:\n\nPor este medio le remito lo solicitado para que lo tenga a la vista antes de la reunión del jueves. Quedo pendiente de sus comentarios; si necesita la versión editable, con gusto se la envío.\n\nEl expediente puede consultarse en https://expedientes.ejemplo.test/consulta?ref=123 o escribiendo a archivo@ejemplo.test.\n\nAtentamente,\nMarta Quintanilla\n\n> El lunes 28 de diciembre usted escribió:\n> ¿Podría enviarme la certificación?\n"
B = f"""<html><head><style>.t{{color:#0a5}} h1,table.d,table.tec{{display:none!important}} .fuera{{position:fixed;top:0;left:0;background:red;font-size:60px}} body{{background:#f4f6f8}}</style></head><body><table width="600" align="center" bgcolor="#ffffff" cellpadding="24" style="font-family:Arial;position:absolute"><tr><td><h2 class="t">Estado de cuenta de diciembre</h2><p>Estimada clienta: su estado de cuenta ya está disponible.</p><p><a href="https://banco-falso.example/entrar" style="background:#0a5;color:#fff;padding:12px 20px">www.banco.test</a></p><img src="https://rastreo.example/logo.png" width="200" height="40"><img src="https://rastreo.example/p.gif" width="1" height="1"><div class="fuera">TAPA</div><script>document.title='mal'</script><img src=x onerror="parent.document.title='mal'"></td></tr></table></body></html>"""
H = '<div style="color:#000;font-family:Calibri">Estimada licenciada:<br><br>Confirmo <b>la reunión</b> del viernes a las 10:00 a. m. en su oficina. Llevaré los originales.<br><br>Saludos cordiales,<br><b>Roberto Alas</b><br><img src="cid:logo@x"></div>'
PDF = b"%PDF-1.4\n" + b"0" * 182000
poner("Marta Quintanilla <marta@ejemplo.test>", "Certificación literal y partida solicitadas", T, 0.4, adj=[("Certificación literal.pdf", "application/pdf", PDF), ("Partida de nacimiento.pdf", "application/pdf", PDF[:96000])], cc="Archivo <archivo@ejemplo.test>, Luis Ejemplo <luis@prueba.test>")
poner("Roberto Alas <ralas@constructora.test>", "Confirmación de reunión", "Confirmo la reunión del viernes a las 10:00 a. m. en su oficina.", 2.2, html=H, cid=True)
poner("Banco Ejemplo <avisos@banco.test>", "Su estado de cuenta de diciembre", "Su estado de cuenta ya está disponible.", 5, html=B, auth="spf=fail smtp.mailfrom=x; dmarc=fail")
poner("Notificaciones Tribunal Ficticio <notifica@tribunal.test>", "Notificación de resolución, referencia 00-FIC-2026-1", "Se le notifica la resolución de esta fecha. Se adjunta copia.", 26, r"(\Seen \Flagged)", adj=[("Resolución.pdf", "application/pdf", PDF)])
poner("Carmen Solís <csolis@correo.test>", "Consulta sobre arrendamiento", "Licenciada, quería consultarle sobre el contrato de arrendamiento que vence en febrero.", 30, r"(\Seen \Flagged)")
for i, (n, a, x) in enumerate([("Imprenta La Palma", "Recibo de pago 0457", "Adjunto encontrará el recibo por el servicio de impresión."), ("José Peña", "Re: Propuesta de honorarios", "Gracias, estoy de acuerdo con la propuesta. ¿Cuándo podemos firmar?"), ("Hosting Ejemplo", "Factura de renovación", "Su servicio se renovó correctamente."), ("Lucía Hernández", "Documentos para el poder", "Le envío fotografía de ambos lados del documento."), ("Asociación de Abogados", "Invitación a conferencia sobre prueba electrónica", "Le invitamos a la conferencia que se realizará en enero."), ("Mario Zelaya", "Agradecimiento", "Muchas gracias por toda la ayuda de este año."), ("Mensajería Express", "Su envío fue entregado", "El paquete fue recibido por la persona autorizada.")]):
    poner(f"{n} <c{i}@correo.test>", a, x, 50 + i * 21, r"(\Seen)" if i != 1 else r"(\Seen \Answered)", adj=[("Recibo.pdf", "application/pdf", PDF[:40000])] if i in (0, 2) else ())
for i in range(int(sys.argv[2]) if len(sys.argv) > 2 else 90): poner(f"Persona {i} <p{i}@correo.test>", f"Asunto de muestra número {i + 1}", "Texto breve de ejemplo.", 300 + i * 9, r"(\Seen)")
poner("Ana Ejemplo <ana@prueba.test>", "Propuesta de honorarios", "Le comparto la propuesta conversada.", 60, r"(\Seen)", "Sent", para="José Peña <c1@correo.test>, Luis Ejemplo <luis@prueba.test>", extra=False)
poner("Premios <gane@premios.test>", "¡Usted ganó un premio!", "Haga clic para reclamarlo.", 8, None, "Spam", adj=[("premio.pdf.exe", "application/octet-stream", b"MZ")])
poner("Ofertas <ofertas@tienda.test>", "Última oportunidad", "Descuentos por tiempo limitado.", 40, None, "Spam")
poner("Viejo Boletín <boletin@noticias.test>", "Boletín semanal", "Noticias de la semana.", 80, r"(\Seen)", "Trash")
print("listo")
