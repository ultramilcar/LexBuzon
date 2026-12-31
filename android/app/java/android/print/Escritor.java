package android.print;

import android.os.CancellationSignal;
import android.os.ParcelFileDescriptor;

import java.io.File;
import java.io.IOException;
import java.util.function.Consumer;

/** Guarda como PDF lo mismo que se enviaría a una impresora. Está en este paquete porque Android solo deja crear aquí estas respuestas. */
public final class Escritor {
    public static void guardar(PrintDocumentAdapter a, PrintAttributes at, File destino, Consumer<String> fin) {
        a.onStart();
        a.onLayout(null, at, new CancellationSignal(), new PrintDocumentAdapter.LayoutResultCallback() {
            @Override
            public void onLayoutFinished(PrintDocumentInfo info, boolean cambio) {
                final ParcelFileDescriptor d;
                try {
                    d = ParcelFileDescriptor.open(destino, ParcelFileDescriptor.MODE_CREATE | ParcelFileDescriptor.MODE_TRUNCATE | ParcelFileDescriptor.MODE_READ_WRITE);
                } catch (IOException e) {
                    fin.accept("No se pudo crear el PDF.");
                    return;
                }
                a.onWrite(new PageRange[]{PageRange.ALL_PAGES}, d, new CancellationSignal(), new PrintDocumentAdapter.WriteResultCallback() {
                    private void cerrar(String error) {
                        try {
                            d.close();
                        } catch (IOException ignorado) {
                            // Ya estaba cerrado.
                        }
                        a.onFinish();
                        fin.accept(error);
                    }

                    @Override
                    public void onWriteFinished(PageRange[] p) {
                        cerrar(p.length == 0 ? "El PDF quedó vacío." : null);
                    }

                    @Override
                    public void onWriteFailed(CharSequence e) {
                        cerrar("No se pudo guardar el PDF.");
                    }

                    @Override
                    public void onWriteCancelled() {
                        cerrar("Se canceló el PDF.");
                    }
                });
            }

            @Override
            public void onLayoutFailed(CharSequence e) {
                a.onFinish();
                fin.accept("No se pudo preparar el PDF.");
            }
        }, null);
    }

    private Escritor() {
    }
}
