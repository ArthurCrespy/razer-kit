export function debounce(fn, wait = 50) {
  let timer = null;
  let lastArgs = null;
  const wrapped = (...args) => {
    lastArgs = args;
    if (timer) clearTimeout(timer);
    timer = setTimeout(() => {
      timer = null;
      const args = lastArgs;
      lastArgs = null;
      fn(...args);
    }, wait);
  };
  wrapped.flush = () => {
    if (timer && lastArgs) {
      clearTimeout(timer);
      const args = lastArgs;
      timer = null;
      lastArgs = null;
      fn(...args);
    }
  };
  wrapped.cancel = () => {
    if (timer) clearTimeout(timer);
    timer = null;
    lastArgs = null;
  };
  return wrapped;
}
