/**
 * Returns a human-readable relative time string.
 * Accepts a unix timestamp (number or numeric string) or an ISO date string.
 */
export function relativeTime(s) {
  if (s == null) return "—";

  let ts;
  const n = Number(s);
  if (!isNaN(n) && String(s).trim() !== "") {
    // Unix seconds or milliseconds
    ts = n < 1e12 ? n * 1000 : n;
  } else {
    ts = new Date(s).getTime();
  }

  if (isNaN(ts)) return String(s);

  const diff = (Date.now() - ts) / 1000; // seconds ago

  if (diff < 30) return "just now";
  if (diff < 3600) return `${Math.floor(diff / 60)}m ago`;
  if (diff < 86400) return `${Math.floor(diff / 3600)}h ago`;
  if (diff < 86400 * 30) return `${Math.floor(diff / 86400)}d ago`;
  return new Date(ts).toLocaleDateString();
}
