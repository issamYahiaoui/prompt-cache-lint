// The demo GIF moves, so it gets a pause button, and it starts paused under reduced motion.
(() => {
  const image = document.getElementById("demo-image");
  const button = document.querySelector("[data-demo]");
  if (!image || !button) return;
  const moving = image.getAttribute("src");
  const still = image.dataset.still;
  const show = (playing) => {
    image.src = playing ? moving : still;
    button.className = `icon ${playing ? "pause" : "play"}`;
    button.setAttribute("aria-label", playing ? "Pause the demo" : "Play the demo");
    button.dataset.playing = String(playing);
  };
  show(!window.matchMedia("(prefers-reduced-motion: reduce)").matches);
  button.hidden = false;
  button.addEventListener("click", () => show(button.dataset.playing !== "true"));
})();
