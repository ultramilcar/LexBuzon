package com.bernardofunes.lexbuzon;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.content.ClipData;
import android.content.Intent;
import android.content.res.Configuration;
import android.graphics.Color;
import android.graphics.Insets;
import android.net.MailTo;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Process;
import android.os.SystemClock;
import android.util.Log;
import android.view.Gravity;
import android.view.View;
import android.view.WindowInsets;
import android.webkit.JavascriptInterface;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;
import android.widget.ImageView;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Consumer;

/** La única ventana de la aplicación: muestra la interfaz (carpeta ui/) y la conecta con el motor. */
public class Principal extends Activity {
    private static final String CASA = "https://appassets.androidplatform.net";
    private static final String POLITICA = "default-src 'self'; script-src 'self'; img-src 'self' data: blob: https: http:; style-src 'self' 'unsafe-inline'; font-src 'self' data:; connect-src 'self'; frame-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'";
    private static final int ELEGIR = 1, INSTALAR = 3;

    /** Las fotos van en su propia fila: si internet está lento, no frenan los correos. */
    private static final ExecutorService HILOS = Executors.newCachedThreadPool(), FOTOS = Executors.newFixedThreadPool(3);

    FrameLayout raiz;
    WebView vista;
    private Sistema sistema;
    private boolean lista;
    private ImageView portada;
    private final Map<Integer, byte[]> respuestas = new ConcurrentHashMap<>();
    private final List<JSONObject> guardados = new ArrayList<>();
    private Consumer<List<Uri>> alElegir;
    private Consumer<Boolean> alPermitir;

    @Override
    protected void onCreate(Bundle b) {
        super.onCreate(b);
        Avisos.canales(this);
        if (Build.VERSION.SDK_INT < 35) {
            getWindow().setDecorFitsSystemWindows(false);
            getWindow().setStatusBarColor(Color.TRANSPARENT);
            getWindow().setNavigationBarColor(Color.TRANSPARENT);
        }
        getWindow().setNavigationBarContrastEnforced(false);
        raiz = new FrameLayout(this);
        setContentView(raiz);
        sistema = new Sistema(this);
        sistema.tema(!Nucleo.ajustes(this).getString("tema", "oscuro").equals("claro"));
        crearVista();
        raiz.setOnApplyWindowInsetsListener((v, i) -> {
            Insets barras = i.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout()), teclado = i.getInsets(WindowInsets.Type.ime());
            // El teclado reduce la ventana; las barras del sistema las respeta la propia interfaz.
            raiz.setPadding(barras.left, 0, barras.right, teclado.bottom);
            margenes = new int[]{barras.top, teclado.bottom > 0 ? 0 : barras.bottom};
            pintarMargenes();
            return WindowInsets.CONSUMED;
        });
        // El dibujo de inicio se queda hasta que la interfaz esté lista, sin detener la ventana.
        portada = new ImageView(this);
        portada.setImageResource(R.drawable.inicio_img);
        int lado = Math.round(138 * getResources().getDisplayMetrics().density);
        raiz.addView(portada, new FrameLayout.LayoutParams(lado, lado, Gravity.CENTER));
        HILOS.execute(() -> Archivos.limpiar(this));
        if (b == null) recibir(getIntent());
    }

    private int[] margenes = {0, 0};

    private void pintarMargenes() {
        float d = getResources().getDisplayMetrics().density;
        js("(e=>{if(e){e.style.setProperty('--arriba','" + Math.round(margenes[0] / d) + "px');e.style.setProperty('--abajo','" + Math.round(margenes[1] / d) + "px')}})(document.documentElement)");
    }

    @SuppressLint({"SetJavaScriptEnabled", "AddJavascriptInterface"})
    private void crearVista() {
        vista = new WebView(this);
        vista.setBackgroundColor(Color.TRANSPARENT);
        vista.setOverScrollMode(View.OVER_SCROLL_NEVER);
        WebSettings s = vista.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        s.setGeolocationEnabled(false);
        s.setSupportMultipleWindows(false);
        s.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        s.setTextZoom(letra(getResources().getConfiguration()));
        if (Build.VERSION.SDK_INT >= 33) s.setAlgorithmicDarkeningAllowed(false);
        else s.setForceDark(WebSettings.FORCE_DARK_OFF);
        WebView.setWebContentsDebuggingEnabled((getApplicationInfo().flags & android.content.pm.ApplicationInfo.FLAG_DEBUGGABLE) != 0);
        vista.addJavascriptInterface(new Puente(), "Puente");
        vista.setWebViewClient(new Cliente());
        vista.setWebChromeClient(new WebChromeClient() {
            @Override
            public boolean onShowFileChooser(WebView v, ValueCallback<Uri[]> r, FileChooserParams p) {
                elegir("image/*", false, l -> r.onReceiveValue(l.isEmpty() ? null : l.toArray(new Uri[0])));
                return true;
            }
        });
        raiz.addView(vista, new FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT));
        vista.loadUrl(CASA + "/movil/index.html");
    }

    /** El tamaño de letra del teléfono, con un tope para que nada se corte. */
    private static int letra(Configuration c) {
        return Math.min(Math.round(c.fontScale * 100), 130);
    }

    @Override
    public void onConfigurationChanged(Configuration c) {
        super.onConfigurationChanged(c);
        if (vista != null) vista.getSettings().setTextZoom(letra(c));
    }

    /** Lo que la interfaz puede pedir. Los correos se muestran en marcos sin permiso para ejecutar nada, así que no llegan aquí. */
    private final class Puente {
        @JavascriptInterface
        public void pedir(int n, String canal, String que, String datos) {
            (que.equals("foto") ? FOTOS : HILOS).execute(() -> {
                Object v = JSONObject.NULL;
                boolean bien = true;
                try {
                    if (canal.equals("orden")) {
                        Nucleo.preparar(Principal.this);
                        v = Nucleo.valor(Nucleo.orden(que, datos));
                    } else v = sistema.hacer(que, new JSONObject(datos));
                } catch (Nucleo.Falla | IOException e) {
                    bien = false;
                    v = e.getMessage() == null ? "Algo falló. Intente de nuevo." : e.getMessage();
                } catch (JSONException | RuntimeException e) {
                    bien = false;
                    v = "Algo falló. Intente de nuevo.";
                }
                responder(n, bien, v);
            });
        }
    }

    private void responder(int n, boolean bien, Object v) {
        String t = v == null ? "null" : v instanceof String s ? JSONObject.quote(s) : v.toString();
        if (t.length() > 100_000) {
            respuestas.put(n, t.getBytes(StandardCharsets.UTF_8));
            js("__listo(" + n + "," + bien + ")");
        } else js("__listo(" + n + "," + bien + "," + t.replace("\u2028", "\\u2028").replace("\u2029", "\\u2029") + ")");
    }

    void js(String codigo) {
        runOnUiThread(() -> {
            if (vista != null) vista.evaluateJavascript(codigo, null);
        });
    }

    /** Muestra un mensaje de error de la propia aplicación. */
    void decir(String t) {
        try {
            aviso(new JSONObject().put("tipo", "mensaje").put("texto", t));
        } catch (JSONException e) {
            throw new IllegalStateException(e);
        }
    }

    void aviso(JSONObject a) {
        runOnUiThread(() -> {
            if (lista) js("__aviso(" + a.toString().replace("\u2028", "\\u2028").replace("\u2029", "\\u2029") + ")");
            else guardados.add(a);
        });
    }

    /** La interfaz avisa que ya se dibujó. */
    void yaLista() {
        runOnUiThread(() -> {
            lista = true;
            if (portada != null) {
                ImageView p = portada;
                portada = null;
                p.animate().alpha(0).setDuration(160).withEndAction(() -> raiz.removeView(p));
                Log.i("LexBuzon", "Interfaz lista en " + (SystemClock.elapsedRealtime() - Process.getStartElapsedRealtime()) + " ms");
            }
            pintarMargenes();
            guardados.forEach(this::aviso);
            guardados.clear();
        });
    }

    private final class Cliente extends WebViewClient {
        @Override
        public WebResourceResponse shouldInterceptRequest(WebView v, WebResourceRequest r) {
            Uri u = r.getUrl();
            if (!u.toString().startsWith(CASA + "/")) return null;
            String p = u.getPath();
            if (p.startsWith("/respuesta/")) {
                byte[] b = respuestas.remove(Integer.parseInt(p.substring(11)));
                return b == null ? nada() : new WebResourceResponse("application/json", "utf-8", 200, "OK", Map.of("Cache-Control", "no-store"), new ByteArrayInputStream(b));
            }
            try {
                InputStream i = getAssets().open("ui" + p);
                String x = p.substring(p.lastIndexOf('.') + 1), t = switch (x) {
                    case "html" -> "text/html";
                    case "js" -> "text/javascript";
                    case "css" -> "text/css";
                    case "svg" -> "image/svg+xml";
                    case "png" -> "image/png";
                    case "woff2" -> "font/woff2";
                    default -> "application/octet-stream";
                };
                return new WebResourceResponse(t, "utf-8", 200, "OK", Map.of("Content-Security-Policy", POLITICA, "Cache-Control", "no-store"), i);
            } catch (IOException e) {
                return nada();
            }
        }

        private WebResourceResponse nada() {
            return new WebResourceResponse("text/plain", "utf-8", 404, "No existe", Map.of(), new ByteArrayInputStream(new byte[0]));
        }

        @Override
        public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest r) {
            // Nada de un correo puede llevar la aplicación a otra página.
            return true;
        }

        @Override
        public void onPageFinished(WebView v, String u) {
            pintarMargenes();
        }

        @Override
        public boolean onRenderProcessGone(WebView v, RenderProcessGoneDetail d) {
            // Android cerró el dibujo por falta de memoria: se vuelve a crear en vez de cerrarse la aplicación.
            raiz.removeView(v);
            v.destroy();
            lista = false;
            crearVista();
            return true;
        }
    }

    // ── Elegir archivos y permisos ──

    void elegir(String tipo, boolean varios, Consumer<List<Uri>> f) {
        runOnUiThread(() -> {
            if (alElegir != null) alElegir.accept(List.of());
            alElegir = f;
            Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType(tipo).putExtra(Intent.EXTRA_ALLOW_MULTIPLE, varios);
            try {
                startActivityForResult(i, ELEGIR);
            } catch (RuntimeException e) {
                alElegir = null;
                f.accept(List.of());
            }
        });
    }

    @Override
    protected void onActivityResult(int que, int r, Intent d) {
        if (que == INSTALAR && alPermitir != null) {
            alPermitir.accept(getPackageManager().canRequestPackageInstalls());
            alPermitir = null;
        }
        if (que != ELEGIR || alElegir == null) return;
        Consumer<List<Uri>> f = alElegir;
        alElegir = null;
        List<Uri> l = new ArrayList<>();
        if (r == RESULT_OK && d != null) {
            if (d.getClipData() != null) for (int i = 0; i < d.getClipData().getItemCount(); i++) l.add(d.getClipData().getItemAt(i).getUri());
            else if (d.getData() != null) l.add(d.getData());
        }
        f.accept(l);
    }

    void permisoAvisos(Consumer<Boolean> f) {
        runOnUiThread(() -> {
            if (Build.VERSION.SDK_INT < 33 || checkSelfPermission("android.permission.POST_NOTIFICATIONS") == android.content.pm.PackageManager.PERMISSION_GRANTED) {
                f.accept(true);
                return;
            }
            alPermitir = f;
            requestPermissions(new String[]{"android.permission.POST_NOTIFICATIONS"}, 2);
        });
    }

    void permisoInstalar(Consumer<Boolean> f) {
        runOnUiThread(() -> {
            alPermitir = f;
            startActivityForResult(new Intent(android.provider.Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + getPackageName())), INSTALAR);
        });
    }

    @Override
    public void onRequestPermissionsResult(int que, String[] p, int[] r) {
        if (alPermitir != null) alPermitir.accept(r.length > 0 && r[0] == android.content.pm.PackageManager.PERMISSION_GRANTED);
        alPermitir = null;
    }

    // ── Vida de la ventana ──

    @Override
    protected void onStart() {
        super.onStart();
        Nucleo.visible = true;
        Nucleo.pantalla = this::aviso;
        Avisos.limpiar(this);
        HILOS.execute(() -> {
            try {
                Nucleo.preparar(this);
                Nucleo.atender(true);
            } catch (Nucleo.Falla e) {
                // La interfaz mostrará el motivo al pedir los datos.
            }
            Avisos.aplicar(this);
        });
    }

    @Override
    protected void onStop() {
        super.onStop();
        Nucleo.visible = false;
        if (!Avisos.modo(this).equals("instante")) HILOS.execute(() -> {
            try {
                Nucleo.preparar(this);
                if (!Nucleo.visible) Nucleo.atender(false);
            } catch (Nucleo.Falla e) {
                // Nada que soltar.
            }
        });
    }

    @Override
    protected void onDestroy() {
        if (Nucleo.pantalla != null && !Nucleo.visible) Nucleo.pantalla = null;
        if (vista != null) {
            raiz.removeView(vista);
            vista.destroy();
            vista = null;
        }
        super.onDestroy();
    }

    @SuppressLint("GestureBackNavigation")
    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        if (vista == null || !lista) {
            moveTaskToBack(true);
            return;
        }
        vista.evaluateJavascript("__atras()", r -> {
            if (!"true".equals(r)) moveTaskToBack(true);
        });
    }

    // ── Lo que llega de fuera: tocar un aviso, compartir archivos o pulsar una dirección de correo ──

    @Override
    protected void onNewIntent(Intent i) {
        super.onNewIntent(i);
        recibir(i);
    }

    @SuppressWarnings("deprecation")
    private void recibir(Intent i) {
        String a = i == null ? null : i.getAction();
        if (a == null) return;
        try {
            if (a.equals("correo")) {
                aviso(new JSONObject().put("tipo", "abrir").put("cuenta", i.getStringExtra("cuenta")).put("id", i.getLongExtra("id", 0)));
            } else if (a.equals(Intent.ACTION_SENDTO) || a.equals(Intent.ACTION_VIEW)) {
                if (i.getData() == null || !"mailto".equals(i.getData().getScheme())) return;
                MailTo m = MailTo.parse(i.getDataString());
                aviso(new JSONObject().put("tipo", "escribir").put("para", personas(m.getTo())).put("asunto", nada(m.getSubject())).put("cuerpo", nada(m.getBody())));
            } else if (a.equals(Intent.ACTION_SEND) || a.equals(Intent.ACTION_SEND_MULTIPLE)) {
                List<Uri> l = new ArrayList<>();
                ClipData c = i.getClipData();
                if (a.equals(Intent.ACTION_SEND_MULTIPLE)) {
                    ArrayList<Uri> x = i.getParcelableArrayListExtra(Intent.EXTRA_STREAM);
                    if (x != null) l.addAll(x);
                } else if (i.getParcelableExtra(Intent.EXTRA_STREAM) instanceof Uri u) l.add(u);
                else if (c != null) for (int n = 0; n < c.getItemCount(); n++) if (c.getItemAt(n).getUri() != null) l.add(c.getItemAt(n).getUri());
                String[] para = i.getStringArrayExtra(Intent.EXTRA_EMAIL);
                String asunto = nada(i.getStringExtra(Intent.EXTRA_SUBJECT)), cuerpo = nada(i.getStringExtra(Intent.EXTRA_TEXT));
                HILOS.execute(() -> {
                    try {
                        aviso(new JSONObject().put("tipo", "escribir").put("para", personas(para == null ? null : String.join(",", para))).put("asunto", asunto).put("cuerpo", cuerpo).put("archivos", sistema.anexar(l)));
                    } catch (JSONException | Nucleo.Falla | IOException e) {
                        decir(e.getMessage());
                    }
                });
            }
        } catch (JSONException e) {
            throw new IllegalStateException(e);
        }
    }

    private static String nada(String t) {
        return t == null ? "" : t;
    }

    private static JSONArray personas(String l) throws JSONException {
        JSONArray a = new JSONArray();
        if (l != null) for (String x : l.split("[,;]")) if (!x.trim().isEmpty()) a.put(new JSONObject().put("nombre", "").put("correo", x.trim()));
        return a;
    }
}
