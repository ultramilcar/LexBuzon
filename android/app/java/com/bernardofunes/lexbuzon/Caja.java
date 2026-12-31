package com.bernardofunes.lexbuzon;

import android.content.Context;
import android.content.SharedPreferences;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;

import java.nio.charset.StandardCharsets;
import java.security.KeyStore;

import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/** Contraseñas cifradas con una llave que vive en el Android Keystore y no se puede extraer del teléfono. */
final class Caja {
    private static final String LLAVE = "claves";

    private static SharedPreferences hoja(Context c) {
        return c.getSharedPreferences("claves", Context.MODE_PRIVATE);
    }

    private static SecretKey llave() throws Exception {
        KeyStore k = KeyStore.getInstance("AndroidKeyStore");
        k.load(null);
        if (k.getKey(LLAVE, null) instanceof SecretKey s) return s;
        KeyGenerator g = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
        g.init(new KeyGenParameterSpec.Builder(LLAVE, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build());
        return g.generateKey();
    }

    static synchronized String leer(Context c, String correo) {
        String t = hoja(c).getString(correo, null);
        if (t == null) return null;
        try {
            byte[] b = Base64.decode(t, Base64.NO_WRAP);
            Cipher x = Cipher.getInstance("AES/GCM/NoPadding");
            x.init(Cipher.DECRYPT_MODE, llave(), new GCMParameterSpec(128, b, 0, 12));
            x.updateAAD(correo.getBytes(StandardCharsets.UTF_8));
            return new String(x.doFinal(b, 12, b.length - 12), StandardCharsets.UTF_8);
        } catch (Exception e) {
            return null;
        }
    }

    static synchronized boolean guardar(Context c, String correo, String clave) {
        try {
            Cipher x = Cipher.getInstance("AES/GCM/NoPadding");
            x.init(Cipher.ENCRYPT_MODE, llave());
            x.updateAAD(correo.getBytes(StandardCharsets.UTF_8));
            byte[] iv = x.getIV(), d = x.doFinal(clave.getBytes(StandardCharsets.UTF_8));
            byte[] b = new byte[12 + d.length];
            System.arraycopy(iv, 0, b, 0, 12);
            System.arraycopy(d, 0, b, 12, d.length);
            return hoja(c).edit().putString(correo, Base64.encodeToString(b, Base64.NO_WRAP)).commit();
        } catch (Exception e) {
            return false;
        }
    }

    static synchronized void borrar(Context c, String correo) {
        hoja(c).edit().remove(correo).commit();
    }

    private Caja() {
    }
}
