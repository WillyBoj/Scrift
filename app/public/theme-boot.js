// Applies the saved light/dark theme before the page is drawn, so the window
// never flashes white in dark mode. (A separate file, as the app's content
// security policy does not allow inline scripts.)
try {
  var t = localStorage.getItem("scrift-theme") || "system";
  var dark = t === "dark" || (t === "system" && matchMedia("(prefers-color-scheme: dark)").matches);
  document.documentElement.dataset.theme = dark ? "dark" : "light";
} catch (e) {}
