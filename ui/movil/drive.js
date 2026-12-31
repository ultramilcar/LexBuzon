// Google Drive en el teléfono.
import { explorar } from "../drive.js";
import { volver } from "./app.js";
export const verDrive = (p, d) => explorar(p, { quien: d.quien, listo: d.listo, cerrar: () => volver(true) });
