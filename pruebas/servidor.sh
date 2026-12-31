#!/bin/bash
# Levanta un servidor de correo de prueba (Dovecot + SMTP) en esta computadora, con cuentas ficticias.
set -e
D=${1:-/tmp/correo-prueba}
aqui=$(cd "$(dirname "$0")" && pwd)
doveadm -c $D/dovecot.conf stop 2>/dev/null || true
pkill -f smtp_prueba.py 2>/dev/null || true
sleep 0.5; rm -rf $D; mkdir -p $D/correo
openssl req -x509 -newkey rsa:2048 -nodes -days 30 -subj /CN=localhost -keyout $D/llave.pem -out $D/cert.pem 2>/dev/null
id -u buzon >/dev/null 2>&1 || useradd -r -s /usr/sbin/nologin buzon
U=$(id -u buzon); G=$(id -g buzon)
printf 'ana@prueba.test:{PLAIN}clave-de-prueba\nluis@prueba.test:{PLAIN}otra-clave\n' > $D/usuarios
cat > $D/dovecot.conf <<C
base_dir = $D/run
state_dir = $D/estado
log_path = $D/dovecot.log
protocols = imap
listen = 127.0.0.1
ssl = required
ssl_cert = <$D/cert.pem
ssl_key = <$D/llave.pem
mail_location = maildir:$D/correo/%u
first_valid_uid = $U
mail_max_userip_connections = 30
protocol imap {
  mail_plugins = quota imap_quota
}
plugin {
  quota = count:Buzon
  quota_vsizes = yes
  quota_rule = *:storage=5G
}
passdb {
  driver = passwd-file
  args = $D/usuarios
}
userdb {
  driver = static
  args = uid=$U gid=$G home=$D/correo/%u
}
namespace inbox {
  inbox = yes
  separator = ${SEPARADOR:-/}
  prefix = ${PREFIJO:-}
  mailbox Sent {
    special_use = \Sent
    auto = subscribe
  }
  mailbox Drafts {
    special_use = \Drafts
    auto = subscribe
  }
  mailbox Spam {
    special_use = \Junk
    auto = subscribe
  }
  mailbox Trash {
    special_use = \Trash
    auto = subscribe
  }
}
service imap-login {
  inet_listener imap {
    port = 0
  }
  inet_listener imaps {
    port = 9993
    ssl = yes
  }
}
C
chown -R $U:$G $D/correo; chmod 755 $D
dovecot -c $D/dovecot.conf
nohup python3 $aqui/smtp_prueba.py $D/cert.pem $D/llave.pem > $D/smtp.log 2>&1 &
sleep 1.5
echo "servidor listo"
