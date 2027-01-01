// The window puts the number of the step after the `#` of this page's address, and changes it as the setup goes on.
// An update has the old version and the new one there too.
const steps = [...document.getElementById("steps").children];
const time = document.createElement("time");
let current = -1;
let startedAt = 0;

function readAddress() {
  const texts = new URLSearchParams(location.hash.slice(1));
  const from = texts.get("from");
  if (from) {
    document.getElementById("title").textContent = "Updating jdesk";
    document.getElementById("versions").textContent = `${from} to ${texts.get("to")}`;
  }
  document.getElementById("versions").hidden = !from;
  document.getElementById("added").hidden = Boolean(from);

  const step = Number(texts.get("step"));
  if (step === current) return;
  current = step;
  startedAt = Date.now();
  steps.forEach((element, index) => {
    element.className = index < step ? "done" : "";
    if (index === step) element.setAttribute("aria-current", "step");
    else element.removeAttribute("aria-current");
  });
  showTime();
  steps[step]?.append(time);
}

function showTime() {
  const seconds = Math.floor((Date.now() - startedAt) / 1000);
  time.textContent = `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}

addEventListener("hashchange", readAddress);
setInterval(showTime, 1000);
readAddress();
