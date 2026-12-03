import init from "/pkg/pethealth_web.js";

window.addEventListener("pageshow", (event) => {
  if (event.persisted) location.reload();
});

try {
  await init();
} catch {
  const message = document.createElement("p");
  message.className = "centered";
  message.setAttribute("role", "alert");
  message.textContent = "Não foi possível abrir o pethealth.ai. Recarregue a página.";
  document.body.append(message);
}
