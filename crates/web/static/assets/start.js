import init from "/pkg/pethealth_web.js";

window.addEventListener("pageshow", (event) => {
  if (event.persisted) location.reload();
});

try {
  await init();
  if ("serviceWorker" in navigator && /^\/tutor(?:\/|$)/.test(location.pathname)) {
    navigator.serviceWorker.register("/sw.js", { scope: "/tutor/" }).catch(() => {});
  }
} catch {
  const message = document.createElement("p");
  message.className = "centered";
  message.setAttribute("role", "alert");
  message.textContent = "Não foi possível abrir o pethealth.ai. Recarregue a página.";
  document.body.append(message);
}
