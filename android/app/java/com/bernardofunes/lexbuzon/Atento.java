package com.bernardofunes.lexbuzon;

import android.app.Notification;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.IBinder;

/** Mantiene abierta la conexión con el servidor para avisar en el momento. Exige una notificación fija. */
public class Atento extends Service {
    @Override
    public int onStartCommand(Intent i, int f, int id) {
        Avisos.canales(this);
        PendingIntent abrir = PendingIntent.getActivity(this, 0, new Intent(this, Principal.class), PendingIntent.FLAG_IMMUTABLE);
        Notification n = new Notification.Builder(this, Avisos.VIGILA)
                .setSmallIcon(R.drawable.aviso).setColor(0xFF4A5C6A)
                .setContentTitle("Atento a sus correos").setContentText("Se cambia en Ajustes de LexBuzon")
                .setOngoing(true).setShowWhen(false).setContentIntent(abrir).build();
        try {
            if (Build.VERSION.SDK_INT >= 34) startForeground(1, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
            else startForeground(1, n);
        } catch (RuntimeException e) {
            stopSelf();
            return START_NOT_STICKY;
        }
        new Thread(() -> {
            try {
                Nucleo.preparar(this);
                Nucleo.atender(true);
            } catch (Nucleo.Falla e) {
                stopSelf();
            }
        }).start();
        return START_STICKY;
    }

    @Override
    public IBinder onBind(Intent i) {
        return null;
    }
}
