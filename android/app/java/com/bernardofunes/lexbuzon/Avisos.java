package com.bernardofunes.lexbuzon;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.job.JobInfo;
import android.app.job.JobScheduler;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Notificaciones de correo nuevo y cómo se vigila el buzón: "instante", "rato" o "no". */
final class Avisos {
    static final String CORREO = "correo", VIGILA = "vigila";
    private static final int COLOR = 0xFF4A5C6A;

    static String modo(Context c) {
        return Nucleo.ajustes(c).getString("avisos", "rato");
    }

    static void ponerModo(Context c, String modo) {
        Nucleo.ajustes(c).edit().putString("avisos", modo).commit();
        aplicar(c);
    }

    /** Deja en marcha solo lo que el modo necesita. */
    static void aplicar(Context c) {
        String m = modo(c);
        JobScheduler j = c.getSystemService(JobScheduler.class);
        if (m.equals("no")) {
            j.cancel(1);
        } else if (j.getPendingJob(1) == null) {
            // También en "instante", por si el sistema cierra la vigilancia.
            j.schedule(new JobInfo.Builder(1, new ComponentName(c, Vigia.class))
                    .setPeriodic(15 * 60_000L)
                    .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                    .setPersisted(true)
                    .build());
        }
        Intent s = new Intent(c, Atento.class);
        if (m.equals("instante")) {
            try {
                c.startForegroundService(s);
            } catch (RuntimeException e) {
                // Android a veces no lo permite en segundo plano; se reintenta al abrir la aplicación.
            }
        } else {
            c.stopService(s);
        }
    }

    static void canales(Context c) {
        NotificationManager n = c.getSystemService(NotificationManager.class);
        NotificationChannel a = new NotificationChannel(CORREO, "Correos nuevos", NotificationManager.IMPORTANCE_HIGH);
        a.setDescription("Quién escribe y el asunto");
        a.setLockscreenVisibility(Notification.VISIBILITY_PRIVATE);
        NotificationChannel b = new NotificationChannel(VIGILA, "Vigilancia del buzón", NotificationManager.IMPORTANCE_MIN);
        b.setDescription("Notificación fija mientras los avisos son al instante");
        b.setShowBadge(false);
        n.createNotificationChannel(a);
        n.createNotificationChannel(b);
    }

    private static PendingIntent abrir(Context c, String cuenta, long id) {
        Intent i = new Intent(c, Principal.class).setAction("correo").putExtra("cuenta", cuenta).putExtra("id", id)
                .setFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_CLEAR_TOP);
        return PendingIntent.getActivity(c, (int) (id % Integer.MAX_VALUE), i, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    static void mostrar(Context c, JSONObject a) throws JSONException {
        NotificationManager n = c.getSystemService(NotificationManager.class);
        String cuenta = a.getString("cuenta");
        JSONArray l = a.getJSONArray("correos");
        // En la pantalla bloqueada no se muestra de quién es ni de qué trata.
        Notification reserva = new Notification.Builder(c, CORREO).setSmallIcon(R.drawable.aviso).setColor(COLOR).setContentTitle("LexBuzon").setContentText("Correo nuevo").build();
        for (int i = Math.min(l.length(), 8) - 1; i >= 0; i--) {
            JSONObject m = l.getJSONObject(i);
            long id = m.getLong("id");
            String asunto = m.optString("asunto").isEmpty() ? "(sin asunto)" : m.getString("asunto");
            n.notify("correo", (int) (id % Integer.MAX_VALUE), new Notification.Builder(c, CORREO)
                    .setSmallIcon(R.drawable.aviso).setColor(COLOR)
                    .setContentTitle(m.getString("de")).setContentText(asunto)
                    .setStyle(new Notification.BigTextStyle().bigText(asunto))
                    .setSubText(cuenta).setGroup(cuenta).setAutoCancel(true)
                    .setCategory(Notification.CATEGORY_EMAIL)
                    .setPublicVersion(reserva).setContentIntent(abrir(c, cuenta, id)).build());
        }
        n.notify("grupo", cuenta.hashCode(), new Notification.Builder(c, CORREO)
                .setSmallIcon(R.drawable.aviso).setColor(COLOR).setSubText(cuenta)
                .setGroup(cuenta).setGroupSummary(true).setGroupAlertBehavior(Notification.GROUP_ALERT_CHILDREN)
                .setAutoCancel(true).setPublicVersion(reserva).setContentIntent(abrir(c, cuenta, 0)).build());
    }

    /** Al abrir la aplicación ya no hacen falta. */
    static void limpiar(Context c) {
        NotificationManager n = c.getSystemService(NotificationManager.class);
        for (var x : n.getActiveNotifications()) if (x.getTag() != null) n.cancel(x.getTag(), x.getId());
    }

    private Avisos() {
    }
}
