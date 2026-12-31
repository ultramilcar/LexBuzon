"""SMTP de prueba: exige contraseña y entrega en los buzones ficticios del IMAP local."""
import asyncio, imaplib, ssl, sys, time
from email.utils import formatdate
from aiosmtpd.controller import Controller
from aiosmtpd.smtp import AuthResult, SMTP

CLAVES = {"ana@prueba.test": "clave-de-prueba", "luis@prueba.test": "otra-clave"}

def autenticar(server, session, envelope, mecanismo, datos):
    u, c = datos.login.decode(), datos.password.decode()
    return AuthResult(success=CLAVES.get(u) == c, handled=False)

class Entrega:
    async def handle_DATA(self, server, session, envelope):
        if b"rechazar-esto" in envelope.content:
            return "550 5.7.1 Mensaje rechazado por la prueba"
        for d in envelope.rcpt_tos:
            if d in CLAVES:
                await asyncio.get_event_loop().run_in_executor(None, self.dejar, d, envelope)
        return "250 2.0.0 Ok"

    def dejar(self, d, envelope):
        m = imaplib.IMAP4_SSL("127.0.0.1", 9993, ssl_context=ssl._create_unverified_context())
        m.login(d, CLAVES[d])
        cab = f"Return-Path: <{envelope.mail_from}>\r\nReceived: from lexbuzon by smtp.prueba.test with ESMTPSA; {formatdate()}\r\n".encode()
        m.append("INBOX", None, None, cab + envelope.original_content)
        m.logout()

class Seguro(Controller):
    def factory(self):
        return SMTP(self.handler, authenticator=autenticar, auth_required=True, auth_require_tls=False, data_size_limit=60_000_000, enable_SMTPUTF8=True)

if __name__ == "__main__":
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    ctx.load_cert_chain(sys.argv[1], sys.argv[2])
    Seguro(Entrega(), hostname="127.0.0.1", port=9465, ssl_context=ctx).start()
    while True:
        time.sleep(60)
