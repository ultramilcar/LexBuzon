package com.bernardofunes.lexbuzon;

import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;
import android.content.pm.PackageManager;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;

/** Versiones publicadas en GitHub con la etiqueta android-vX.Y.Z (las de Windows llevan otra). */
public class Actualizador extends BroadcastReceiver {
    static final class Nueva {
        final String version, enlace, huella;

        Nueva(String version, String enlace, String huella) {
            this.version = version;
            this.enlace = enlace;
            this.huella = huella;
        }
    }

    static String version(Context c) {
        try {
            return c.getPackageManager().getPackageInfo(c.getPackageName(), 0).versionName;
        } catch (PackageManager.NameNotFoundException e) {
            throw new IllegalStateException(e);
        }
    }

    static boolean mayor(String a, String b) {
        String[] x = a.split("\\."), y = b.split("\\.");
        for (int i = 0; i < 3; i++) {
            int d = Integer.compare(i < x.length ? Integer.parseInt(x[i]) : 0, i < y.length ? Integer.parseInt(y[i]) : 0);
            if (d != 0) return d > 0;
        }
        return false;
    }

    private static HttpURLConnection ir(String u) throws IOException {
        HttpURLConnection h = (HttpURLConnection) new URL(u).openConnection();
        h.setConnectTimeout(12_000);
        h.setReadTimeout(30_000);
        h.setRequestProperty("User-Agent", "LexBuzon");
        if (h.getResponseCode() != 200) throw new IOException("GitHub respondió " + h.getResponseCode() + ".");
        return h;
    }

    /** null si ya se tiene la última. */
    static Nueva buscar(Context c) throws IOException {
        String t;
        try (InputStream i = ir(c.getString(R.string.versiones)).getInputStream()) {
            java.io.ByteArrayOutputStream o = new java.io.ByteArrayOutputStream();
            Archivos.copiar(i, o);
            t = new String(o.toByteArray(), StandardCharsets.UTF_8);
        }
        try {
            Nueva mejor = null;
            JSONArray l = new JSONArray(t);
            for (int n = 0; n < l.length(); n++) {
                JSONObject r = l.getJSONObject(n);
                String e = r.optString("tag_name");
                if (!e.matches("android-v\\d+\\.\\d+\\.\\d+") || r.optBoolean("draft") || r.optBoolean("prerelease")) continue;
                String v = e.substring(9);
                if (!mayor(v, mejor == null ? version(c) : mejor.version)) continue;
                JSONArray a = r.getJSONArray("assets");
                for (int k = 0; k < a.length(); k++) {
                    JSONObject x = a.getJSONObject(k);
                    String h = x.optString("digest");
                    if (x.getString("name").equals("LexBuzon.apk") && h.startsWith("sha256:")) mejor = new Nueva(v, x.getString("browser_download_url"), h.substring(7));
                }
            }
            return mejor;
        } catch (JSONException e) {
            throw new IOException("GitHub respondió algo inesperado.");
        }
    }

    /** Descarga, confirma que llegó íntegra y se la entrega a Android, que además comprueba la firma. */
    static void instalar(Context c, Nueva n) throws IOException {
        File f = new File(Archivos.sitio(c, "salida"), "LexBuzon.apk");
        try (InputStream i = ir(n.enlace).getInputStream(); OutputStream o = new FileOutputStream(f)) {
            MessageDigest md = MessageDigest.getInstance("SHA-256");
            byte[] b = new byte[65536];
            for (int k; (k = i.read(b)) > 0; ) {
                md.update(b, 0, k);
                o.write(b, 0, k);
            }
            StringBuilder s = new StringBuilder();
            for (byte x : md.digest()) s.append(String.format("%02x", x));
            if (!s.toString().equalsIgnoreCase(n.huella)) throw new IOException("La descarga llegó incompleta. Intente de nuevo.");
        } catch (java.security.NoSuchAlgorithmException e) {
            throw new IOException(e);
        }
        PackageInstaller p = c.getPackageManager().getPackageInstaller();
        PackageInstaller.SessionParams sp = new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        sp.setAppPackageName(c.getPackageName());
        int id = p.createSession(sp);
        try (PackageInstaller.Session s = p.openSession(id)) {
            try (InputStream i = new FileInputStream(f); OutputStream o = s.openWrite("lexbuzon", 0, f.length())) {
                Archivos.copiar(i, o);
                s.fsync(o);
            }
            s.commit(PendingIntent.getBroadcast(c, id, new Intent(c, Actualizador.class), PendingIntent.FLAG_UPDATE_CURRENT | (android.os.Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0)).getIntentSender());
        }
    }

    @Override
    public void onReceive(Context c, Intent i) {
        if (i.getIntExtra(PackageInstaller.EXTRA_STATUS, -1) == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            @SuppressWarnings("deprecation") Intent p = i.getParcelableExtra(Intent.EXTRA_INTENT);
            if (p != null) c.startActivity(p.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        }
    }
}
