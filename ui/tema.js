// Antes de pintar, para que no haya un destello del otro tema.
try { document.documentElement.dataset.tema = localStorage.getItem("tema") || "oscuro"; document.documentElement.dataset.tarjetas = localStorage.getItem("tarjetas") || "2"; document.documentElement.dataset.lateral = localStorage.getItem("lateral") || "ancho"; } catch { /* sin memoria local */ }
