/**
 * Stream values through `send` (async), one call at a time: the first value
 * goes out at once, and of those arriving meanwhile only the last one follows.
 * A failure is only passed to `onError` when no newer value replaces it.
 */
export function sendLatest(send, onError) {
  let pending = null;
  let busy = false;
  let idle = Promise.resolve();

  async function drain() {
    while (pending) {
      const args = pending;
      pending = null;
      try {
        await send(...args);
      } catch (err) {
        if (!pending) onError(err);
      }
    }
    busy = false;
  }

  const push = (...args) => {
    pending = args;
    if (busy) return;
    busy = true;
    idle = drain();
  };
  /** Drop the waiting value. Resolves once the one being sent is done. */
  push.cancel = () => {
    pending = null;
    return idle;
  };
  return push;
}
