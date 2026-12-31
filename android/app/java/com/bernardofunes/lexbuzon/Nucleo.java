package com.bernardofunes.lexbuzon;

import android.content.Context;
import android.content.SharedPreferences;
import android.net.ConnectivityManager;
import android.net.LinkProperties;
import android.net.Network;
import android.net.NetworkCapabilities;
import android.os.PowerManager;

import org.json.JSONException;
import org.json.JSONObject;

import java.io.File;
import java.util.function.Consumer;

/** El motor de correo en Rust y lo que este le pide al teléfono. */
final class Nucleo {
    static final class Falla extends Exception {
        Falla(String m) {
            super(m);
        }
    }

    private static Context app;
    private static boolean listo;
    private static PowerManager.WakeLock despierto;
    /** La pantalla, mientras está a la vista. */
    static volatile Consumer<JSONObject> pantalla;
    static volatile boolean visible;

    static native String iniciar(String dir, boolean atento, int medida);
    static native String orden(String que, String datos);
    static native String archivo(String que, String datos, String ruta, String version);
    static native String anexar(String ruta);
    static native void atender(boolean si);
    static native void medir(int medida);
    static native void renovar();
    static native boolean revisar(int ms);

    static synchronized void preparar(Context c) throws Falla {
        if (listo) return;
        app = c.getApplicationContext();
        despierto = app.getSystemService(PowerManager.class).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "LexBuzon:correo");
        despierto.setReferenceCounted(false);
        System.loadLibrary("lexbuzon");
        File dir = new File(app.getFilesDir(), "correo");
        dir.mkdirs();
        ConnectivityManager red = app.getSystemService(ConnectivityManager.class);
        valor(iniciar(dir.getPath(), visible || Avisos.modo(app).equals("instante"), red.isActiveNetworkMetered() ? 0 : 1));
        listo = true;
        vigilarRed(red);
    }

    /** Al cambiar de red las conexiones viejas ya no sirven: se abren otras de inmediato. */
    private static void vigilarRed(ConnectivityManager red) {
        red.registerDefaultNetworkCallback(new ConnectivityManager.NetworkCallback() {
            Network actual = red.getActiveNetwork();

            @Override
            public void onAvailable(Network n) {
                if (n.equals(actual)) return;
                actual = n;
                if (visible || Avisos.modo(app).equals("instante")) renovar();
            }

            @Override
            public void onLost(Network n) {
                actual = null;
            }

            @Override
            public void onCapabilitiesChanged(Network n, NetworkCapabilities c) {
                medir(c.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) ? 1 : 0);
            }

            @Override
            public void onLinkPropertiesChanged(Network n, LinkProperties p) {
            }
        });
    }

    /** Extrae el resultado o lanza el motivo. */
    static Object valor(String respuesta) throws Falla {
        try {
            JSONObject j = new JSONObject(respuesta);
            if (j.has("mal")) throw new Falla(j.getString("mal"));
            return j.get("bien");
        } catch (JSONException e) {
            throw new Falla("Respuesta inesperada del motor.");
        }
    }

    // ── Lo que llama Rust ──

    static String leerClave(String correo) {
        return Caja.leer(app, correo);
    }

    static boolean guardarClave(String correo, String clave) {
        return Caja.guardar(app, correo, clave);
    }

    static void borrarClave(String correo) {
        Caja.borrar(app, correo);
    }

    static void aviso(String json) {
        try {
            JSONObject a = new JSONObject(json);
            String tipo = a.getString("tipo");
            if (tipo.equals("despierta")) {
                if (!visible) despierto.acquire(30_000);
                return;
            }
            if (tipo.equals("nuevo")) {
                a.put("visible", visible);
                if (!visible && !Avisos.modo(app).equals("no")) Avisos.mostrar(app, a);
            }
            Consumer<JSONObject> p = pantalla;
            if (p != null) p.accept(a);
        } catch (JSONException ignorado) {
            // El motor siempre envía JSON válido.
        }
    }

    static SharedPreferences ajustes(Context c) {
        return c.getSharedPreferences("lexbuzon", Context.MODE_PRIVATE);
    }

    private Nucleo() {
    }
}
