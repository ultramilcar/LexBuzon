package com.bernardofunes.lexbuzon;

import android.annotation.SuppressLint;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import android.os.PowerManager;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.print.Escritor;
import android.print.PrintAttributes;
import android.print.PrintDocumentAdapter;
import android.print.PrintManager;
import android.provider.Settings;
import android.view.WindowInsetsController;
import android.webkit.WebView;
import android.webkit.WebViewClient;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;
import java.util.function.Consumer;

/** Lo que depende del teléfono: elegir, abrir y compartir archivos, PDF, impresión, avisos y versión. */
final class Sistema {
    private final Principal v;

    Sistema(Principal v) {
        this.v = v;
    }

    /** Espera algo que el usuario resuelve en otra pantalla. */
    private static <T> T esperar(Consumer<CompletableFuture<T>> f) {
        CompletableFuture<T> c = new CompletableFuture<>();
        f.accept(c);
        try {
            return c.get();
        } catch (InterruptedException | ExecutionException e) {
            throw new IllegalStateException(e);
        }
    }

    Object hacer(String que, JSONObject d) throws Nucleo.Falla, IOException, JSONException {
        switch (que) {
            case "listo" -> v.yaLista();
            case "version" -> {
                return Actualizador.version(v);
            }
            case "vibrar" -> vibrar();
            case "tema" -> {
                boolean oscuro = d.optBoolean("oscuro", true);
                Nucleo.ajustes(v).edit().putString("tema", oscuro ? "oscuro" : "claro").apply();
                v.runOnUiThread(() -> tema(oscuro));
            }
            case "modo_avisos" -> {
                return Avisos.modo(v);
            }
            case "poner_avisos" -> {
                return ponerAvisos(d.getString("modo"));
            }
            case "elegir_adjuntos" -> {
                List<Uri> l = esperar(c -> v.elegir("*/*", true, c::complete));
                return anexar(l);
            }
            case "abrir_adjunto" -> {
                File f = adjunto(d);
                abrir(new Intent(Intent.ACTION_VIEW).setDataAndType(Archivos.uri(f), Archivos.tipo(f.getName())), "No hay una aplicación para abrir ese archivo. Puede guardarlo o compartirlo.");
            }
            case "compartir_adjunto" -> compartir(List.of(adjunto(d)));
            case "guardar_adjunto" -> Archivos.aDescargas(v, adjunto(d));
            case "abrir_enlace" -> {
                Uri u = Uri.parse(d.getString("enlace"));
                if (!"https".equals(u.getScheme()) && !"http".equals(u.getScheme())) throw new Nucleo.Falla("Ese enlace no se puede abrir.");
                abrir(new Intent(Intent.ACTION_VIEW, u), "No hay un navegador para abrir ese enlace.");
            }
            case "imprimir" -> {
                File h = Archivos.sitio(v, "salida");
                String nombre = documento(d, h);
                preparar(h, a -> v.getSystemService(PrintManager.class).print(nombre, a, papel()));
            }
            case "exportar" -> exportar(d);
            case "buscar_version" -> {
                Actualizador.Nueva n = Actualizador.buscar(v);
                return n == null ? null : new JSONObject().put("version", n.version);
            }
            case "actualizar" -> {
                Actualizador.Nueva n = Actualizador.buscar(v);
                if (n == null) throw new Nucleo.Falla("Ya tiene la última versión.");
                // Android pide una sola vez este permiso; al volver de esa pantalla se continúa.
                if (!v.getPackageManager().canRequestPackageInstalls() && !Sistema.<Boolean>esperar(c -> v.permisoInstalar(c::complete)))
                    throw new Nucleo.Falla("Para actualizar, permita a LexBuzon instalar aplicaciones.");
                Actualizador.instalar(v, n);
            }
            default -> throw new Nucleo.Falla("Orden desconocida: " + que);
        }
        return null;
    }

    private void vibrar() {
        Vibrator x = v.getSystemService(Vibrator.class);
        x.vibrate(VibrationEffect.createPredefined(VibrationEffect.EFFECT_TICK));
    }

    void tema(boolean oscuro) {
        v.raiz.setBackgroundColor(oscuro ? 0xFF06141B : 0xFFCCD0CF);
        WindowInsetsController c = v.getWindow().getInsetsController();
        if (c != null) c.setSystemBarsAppearance(oscuro ? 0 : WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS, WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS);
    }

    @SuppressLint("BatteryLife")
    private String ponerAvisos(String modo) {
        if (!modo.equals("no") && !Sistema.<Boolean>esperar(c -> v.permisoAvisos(c::complete))) {
            // Sin permiso no habría avisos: se deja dicho en vez de fingir que quedaron activos.
            v.decir("Android tiene bloqueadas las notificaciones de LexBuzon. Actívelas en los ajustes del teléfono.");
            modo = "no";
        }
        Avisos.ponerModo(v, modo);
        if (modo.equals("instante") && !v.getSystemService(PowerManager.class).isIgnoringBatteryOptimizations(v.getPackageName())) {
            // Sin esta excepción, Android corta la conexión con el teléfono en reposo.
            v.runOnUiThread(() -> {
                try {
                    v.startActivity(new Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:" + v.getPackageName())));
                } catch (ActivityNotFoundException e) {
                    // Algunos teléfonos no la ofrecen.
                }
            });
        }
        return modo;
    }

    JSONArray anexar(List<Uri> l) throws IOException, Nucleo.Falla {
        JSONArray a = new JSONArray();
        Nucleo.preparar(v);
        for (Uri u : l) a.put(Nucleo.valor(Nucleo.anexar(Archivos.traer(v, u).getPath())));
        return a;
    }

    private File adjunto(JSONObject d) throws Nucleo.Falla, IOException, JSONException {
        File s = Archivos.sitio(v, "salida"), t = new File(s, "adjunto");
        JSONObject r = (JSONObject) Nucleo.valor(Nucleo.archivo("adjunto", d.toString(), t.getPath(), ""));
        File f = new File(s, r.getString("nombre"));
        if (!t.renameTo(f)) throw new IOException("No se pudo preparar el archivo.");
        return f;
    }

    private void abrir(Intent i, String siNo) throws Nucleo.Falla {
        String e = Sistema.esperar(c -> v.runOnUiThread(() -> {
            try {
                v.startActivity(i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION));
                c.complete("");
            } catch (ActivityNotFoundException x) {
                c.complete(siNo);
            }
        }));
        if (!e.isEmpty()) throw new Nucleo.Falla(e);
    }

    private void compartir(List<File> l) throws Nucleo.Falla {
        ArrayList<Uri> u = new ArrayList<>();
        for (File f : l) u.add(Archivos.uri(f));
        Intent i = new Intent(u.size() == 1 ? Intent.ACTION_SEND : Intent.ACTION_SEND_MULTIPLE).setType(u.size() == 1 ? Archivos.tipo(l.get(0).getName()) : "*/*");
        if (u.size() == 1) i.putExtra(Intent.EXTRA_STREAM, u.get(0));
        else i.putParcelableArrayListExtra(Intent.EXTRA_STREAM, u);
        ClipData c = ClipData.newRawUri("", u.get(0));
        for (int n = 1; n < u.size(); n++) c.addItem(new ClipData.Item(u.get(n)));
        i.setClipData(c);
        i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        abrir(Intent.createChooser(i, null), "No hay con qué compartir.");
    }

    // ── PDF e impresión ──

    private static PrintAttributes papel() {
        return new PrintAttributes.Builder().setMediaSize(PrintAttributes.MediaSize.NA_LETTER).setResolution(new PrintAttributes.Resolution("pdf", "pdf", 300, 300)).setColorMode(PrintAttributes.COLOR_MODE_COLOR).setMinMargins(PrintAttributes.Margins.NO_MARGINS).build();
    }

    /** Escribe el documento en la carpeta y devuelve el nombre sugerido, sin extensión. */
    private String documento(JSONObject d, File carpeta) throws Nucleo.Falla, JSONException {
        return ((JSONObject) Nucleo.valor(Nucleo.archivo("documento", d.toString(), new File(carpeta, "documento.html").getPath(), Actualizador.version(v)))).getString("nombre");
    }

    /** Dibuja el documento en una vista aparte, sin permiso para ejecutar nada, y lo entrega listo para imprimir. */
    private void preparar(File carpeta, Consumer<PrintDocumentAdapter> f) throws IOException {
        String html = new String(Files.readAllBytes(new File(carpeta, "documento.html").toPath()), StandardCharsets.UTF_8)
                .replaceFirst("<head>", "<head><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src data: https:; style-src 'unsafe-inline'; font-src data:\">");
        v.runOnUiThread(() -> {
            WebView w = new WebView(v);
            w.getSettings().setAllowFileAccess(false);
            w.getSettings().setTextZoom(100);
            w.setWebViewClient(new WebViewClient() {
                private boolean ya;

                @Override
                public void onPageFinished(WebView x, String u) {
                    if (ya) return;
                    ya = true;
                    // Un instante para que las letras incluidas terminen de cargarse. Espera la ventana, porque esta vista no está en pantalla y sus propias esperas nunca se cumplirían.
                    v.raiz.postDelayed(() -> f.accept(x.createPrintDocumentAdapter("LexBuzon")), 450);
                }
            });
            w.loadDataWithBaseURL(null, html, "text/html", "utf-8", null);
            ultima = w;
        });
    }

    /** Mientras se imprime, la vista no debe desaparecer. */
    @SuppressWarnings("unused")
    private WebView ultima;

    private void exportar(JSONObject d) throws Nucleo.Falla, IOException, JSONException {
        File s = Archivos.sitio(v, "salida");
        String nombre = documento(d, s);
        File pdf = new File(s, nombre + ".pdf");
        List<File> l = new ArrayList<>(List.of(pdf));
        CompletableFuture<String> fin = new CompletableFuture<>();
        preparar(s, a -> Escritor.guardar(a, papel(), pdf, e -> fin.complete(e == null ? "" : e)));
        try {
            String e = fin.get(90, java.util.concurrent.TimeUnit.SECONDS);
            if (!e.isEmpty()) throw new Nucleo.Falla(e);
        } catch (InterruptedException | ExecutionException | java.util.concurrent.TimeoutException e) {
            throw new Nucleo.Falla("El PDF tardó demasiado en generarse.");
        }
        if (d.optBoolean("respaldo")) {
            File o = new File(s, nombre + ".eml");
            Nucleo.valor(Nucleo.archivo("original", d.toString(), o.getPath(), ""));
            l.add(o);
        }
        if ("guardar".equals(d.optString("modo"))) for (File f : l) Archivos.aDescargas(v, f);
        else compartir(l);
    }
}
