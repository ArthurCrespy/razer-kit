import { reportError } from "../api.js";

/** Copy `text` and let `button` show `done` (trusted HTML) for a moment. */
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
