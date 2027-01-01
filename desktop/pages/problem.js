// The window puts the texts after the `#` of this page's address.
const texts = new URLSearchParams(location.hash.slice(1));

for (const name of ["title", "advice", "command", "details"]) {
  const element = document.getElementById(name);
  element.textContent = texts.get(name);
  element.hidden = !texts.get(name);
}
document.getElementById("keep").hidden = !texts.has("keep");
