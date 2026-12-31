package com.bernardofunes.lexbuzon;

import android.content.ContentProvider;
import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.Environment;
import android.os.ParcelFileDescriptor;
import android.provider.MediaStore;
import android.provider.OpenableColumns;
import android.webkit.MimeTypeMap;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.UUID;

/** Entrega a otras aplicaciones solo los archivos que usted decide abrir o compartir. */
public class Archivos extends ContentProvider {
    private static final String CASA = "com.bernardofunes.lexbuzon.archivos";

    /** Lugar nuevo y vacío para un archivo de paso. */
    static File sitio(Context c, String para) {
        File d = new File(c.getCacheDir(), para + "/" + UUID.randomUUID());
        d.mkdirs();
        return d;
    }

    static void copiar(InputStream i, OutputStream o) throws IOException {
        byte[] b = new byte[65536];
        for (int n; (n = i.read(b)) > 0; ) o.write(b, 0, n);
    }

    static Uri uri(File f) {
        return new Uri.Builder().scheme("content").authority(CASA).appendPath(f.getParentFile().getName()).appendPath(f.getName()).build();
    }

    private File archivo(Uri u) throws FileNotFoundException {
        try {
            File raiz = new File(getContext().getCacheDir(), "salida").getCanonicalFile();
            var p = u.getPathSegments();
            if (p.size() != 2) throw new FileNotFoundException();
            File f = new File(new File(raiz, p.get(0)), p.get(1)).getCanonicalFile();
            if (!f.getPath().startsWith(raiz.getPath() + "/") || !f.isFile()) throw new FileNotFoundException();
            return f;
        } catch (IOException e) {
            throw new FileNotFoundException();
        }
    }

    static String tipo(String nombre) {
        int i = nombre.lastIndexOf('.');
        String x = i < 0 ? "" : nombre.substring(i + 1).toLowerCase(java.util.Locale.ROOT);
        if (x.equals("eml")) return "message/rfc822";
        String t = MimeTypeMap.getSingleton().getMimeTypeFromExtension(x);
        return t == null ? "application/octet-stream" : t;
    }

    /** Copia a Descargas/LexBuzon. Si ya existe uno igual, Android le agrega un número. */
    static void aDescargas(Context c, File f) throws IOException {
        ContentResolver r = c.getContentResolver();
        ContentValues v = new ContentValues();
        v.put(MediaStore.Downloads.DISPLAY_NAME, f.getName());
        v.put(MediaStore.Downloads.MIME_TYPE, tipo(f.getName()));
        v.put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS + "/LexBuzon");
        v.put(MediaStore.Downloads.IS_PENDING, 1);
        Uri u = r.insert(MediaStore.Downloads.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY), v);
        if (u == null) throw new IOException("Android no permitió guardar en Descargas.");
        try (InputStream i = new FileInputStream(f); OutputStream o = r.openOutputStream(u)) {
            copiar(i, o);
        } catch (IOException e) {
            r.delete(u, null, null);
            throw e;
        }
        v.clear();
        v.put(MediaStore.Downloads.IS_PENDING, 0);
        r.update(u, v, null, null);
    }

    /** Trae un archivo elegido o compartido (de Drive, la galería u otra aplicación) para adjuntarlo. */
    static File traer(Context c, Uri u) throws IOException {
        // Otra aplicación no puede hacer que se adjunten los archivos internos de LexBuzon.
        if (!"content".equals(u.getScheme()) || CASA.equals(u.getAuthority())) throw new IOException("Ese archivo no se puede adjuntar.");
        String nombre = null;
        try (Cursor q = c.getContentResolver().query(u, new String[]{OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (q != null && q.moveToFirst()) nombre = q.getString(0);
        } catch (RuntimeException e) {
            // Algunas aplicaciones no dicen el nombre.
        }
        if (nombre == null || nombre.trim().isEmpty()) {
            String x = MimeTypeMap.getSingleton().getExtensionFromMimeType(c.getContentResolver().getType(u));
            nombre = "Archivo" + (x == null ? "" : "." + x);
        }
        nombre = nombre.replaceAll("[\\\\/:*?\"<>|\\p{Cntrl}]", "_");
        File f = new File(sitio(c, "anexos"), nombre);
        try (InputStream i = c.getContentResolver().openInputStream(u); OutputStream o = new FileOutputStream(f)) {
            if (i == null) throw new IOException("No se pudo leer " + nombre + ".");
            byte[] b = new byte[65536];
            long t = 0;
            for (int n; (n = i.read(b)) > 0; ) {
                if ((t += n) > 36L << 20) throw new IOException("“" + nombre + "” pesa más de 36 MB. Envíelo por enlace.");
                o.write(b, 0, n);
            }
        } catch (SecurityException e) {
            throw new IOException("No hay permiso para leer " + nombre + ".");
        }
        return f;
    }

    /** Los archivos de paso no se acumulan en el teléfono. */
    static void limpiar(Context c) {
        long tope = System.currentTimeMillis() - 2 * 86_400_000L;
        for (String p : new String[]{"salida", "anexos"}) {
            File[] l = new File(c.getCacheDir(), p).listFiles();
            if (l != null) for (File d : l) if (d.lastModified() < tope) borrar(d);
        }
    }

    static void borrar(File f) {
        File[] l = f.listFiles();
        if (l != null) for (File x : l) borrar(x);
        f.delete();
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public ParcelFileDescriptor openFile(Uri u, String modo) throws FileNotFoundException {
        if (!"r".equals(modo)) throw new FileNotFoundException("Solo lectura");
        return ParcelFileDescriptor.open(archivo(u), ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override
    public String getType(Uri u) {
        return tipo(u.getLastPathSegment());
    }

    @Override
    public Cursor query(Uri u, String[] p, String s, String[] a, String o) {
        MatrixCursor c = new MatrixCursor(new String[]{OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE});
        try {
            File f = archivo(u);
            c.addRow(new Object[]{f.getName(), f.length()});
        } catch (FileNotFoundException e) {
            // Sin filas.
        }
        return c;
    }

    @Override
    public Uri insert(Uri u, ContentValues v) {
        throw new UnsupportedOperationException();
    }

    @Override
    public int delete(Uri u, String s, String[] a) {
        throw new UnsupportedOperationException();
    }

    @Override
    public int update(Uri u, ContentValues v, String s, String[] a) {
        throw new UnsupportedOperationException();
    }
}
