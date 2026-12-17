import { reportError } from "../api.js";

// `done` is trusted HTML, shown by `button` for a moment
export async function copyFrom(button, text, done) {
  try {
    await navigator.clipboard.writeText(text);
  } catch (err) {
    reportError(err);
    return;
  }
  const before = button.innerHTML;
  button.innerHTML = done;
  setTimeout(() => {
    button.innerHTML = before;
  }, 1500);
}
