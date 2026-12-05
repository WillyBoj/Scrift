// Applies the saved appearance (light/dark and the accent colour) before
// the page is drawn, so the window never flashes the wrong colours. (A
// separate file, as the app's content security policy does not allow
// inline scripts.) main.ts calls scriftAppearance() again when it changes.
(function () {
  function hex(c) {
    var m = /^#([0-9a-f]{6})$/i.exec(c || "");
    if (!m) return null;
    var n = parseInt(m[1], 16);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  }
  function mix(a, b, t) {
    return a.map(function (v, i) { return Math.round(v + (b[i] - v) * t); });
  }
  function css(c) {
    return "#" + c.map(function (v) { return ("0" + v.toString(16)).slice(-2); }).join("");
  }
  function rgba(c, a) {
    return "rgba(" + c.join(", ") + ", " + a + ")";
  }
  function light(c) {
    var l = (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]) / 255;
    return l > 0.6;
  }
  var KEYS = ["--brand", "--brand-hover", "--on-brand", "--accent", "--accent-tint", "--accent-text", "--hover", "--row-hover", "--p-accent", "--p-selected"];

  window.scriftAppearance = function () {
    var root = document.documentElement;
    var mode = "system";
    var accent = "";
    try {
      mode = localStorage.getItem("scrift-theme") || "system";
      accent = localStorage.getItem("scrift-accent") || "";
    } catch (e) {}
    var dark = mode === "dark" || (mode === "system" && matchMedia("(prefers-color-scheme: dark)").matches);
    root.dataset.theme = dark ? "dark" : "light";
    KEYS.forEach(function (k) { root.style.removeProperty(k); });
    var c = hex(accent);
    // No colour, or the warm grey-brown: the colours written in style.css.
    if (!c || accent.toLowerCase() === "#6b5e55") return;
    var white = [255, 255, 255];
    var black = [0, 0, 0];
    var set = function (k, v) { root.style.setProperty(k, v); };
    if (dark) {
      var base = [33, 31, 29];
      var brand = light(c) ? mix(c, black, 0.45) : mix(c, black, 0.15);
      set("--brand", css(brand));
      set("--brand-hover", css(mix(brand, white, 0.1)));
      set("--on-brand", "#ffffff");
      set("--accent", css(mix(c, white, 0.45)));
      set("--accent-tint", css(mix(c, base, 0.72)));
      set("--accent-text", css(mix(c, white, 0.7)));
    } else {
      var strong = light(c) ? mix(c, black, 0.35) : c;
      set("--brand", css(strong));
      set("--brand-hover", css(mix(strong, black, 0.15)));
      set("--on-brand", "#ffffff");
      set("--accent", css(strong));
      set("--accent-tint", css(mix(c, white, 0.85)));
      set("--accent-text", css(mix(strong, black, 0.3)));
      set("--hover", rgba(strong, 0.1));
      set("--row-hover", css(mix(c, white, 0.92)));
    }
    set("--p-accent", css(light(c) ? mix(c, black, 0.35) : c));
    set("--p-selected", rgba(c, 0.2));
  };
  window.scriftAppearance();
})();
