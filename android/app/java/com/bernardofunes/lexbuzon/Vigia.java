package com.bernardofunes.lexbuzon;

import android.app.job.JobParameters;
import android.app.job.JobService;

/** Revisión periódica del buzón, cuando Android la permite (cada 15 minutos como mínimo). */
public class Vigia extends JobService {
    @Override
    public boolean onStartJob(JobParameters p) {
        new Thread(() -> {
            boolean bien = false;
            try {
                Nucleo.preparar(this);
                bien = Nucleo.revisar(90_000);
            } catch (Nucleo.Falla e) {
                // Se intentará en la siguiente vuelta.
            }
            jobFinished(p, !bien);
        }, "revision").start();
        return true;
    }

    @Override
    public boolean onStopJob(JobParameters p) {
        return true;
    }
}
