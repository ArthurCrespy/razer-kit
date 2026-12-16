const clone = (value) => JSON.parse(JSON.stringify(value));

/**
 * Working copy of one `DeviceProfile`, shared by Lighting, Remap and Macros so
 * a macro created on one page can be bound on another before anything is saved.
 */
export function createDraft() {
  const subscribers = new Set();
  let saved = null;
  let working = null;

  const notify = () => subscribers.forEach((fn) => fn(working));

  return {
    /** Current working copy. Treat as read-only: change it through `update`. */
    get: () => working,
    isDirty: () => JSON.stringify(working) !== JSON.stringify(saved),
    load(deviceProfile) {
      saved = deviceProfile ? clone(deviceProfile) : null;
      working = saved ? clone(saved) : null;
      notify();
    },
    update(patch) {
      working = { ...working, ...clone(patch) };
      notify();
    },
    discard() {
      working = saved ? clone(saved) : null;
      notify();
    },
    /** The given copy reached the disk; later edits stay dirty. */
    markSaved(deviceProfile) {
      saved = clone(deviceProfile);
      notify();
    },
    subscribe(fn) {
      subscribers.add(fn);
      return () => subscribers.delete(fn);
    },
  };
}
