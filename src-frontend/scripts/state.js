const subscribers = new Map();

const data = {
  connectedDevices: [],
  activeDevice: null,
  activeProfileId: null,
  profiles: [],
  currentView: "devices",
  brightness: 255,
  liveApply: true,
};

export const state = {
  get(key) {
    return data[key];
  },
  set(key, value) {
    if (data[key] === value) return;
    data[key] = value;
    const subs = subscribers.get(key);
    if (subs) subs.forEach((fn) => fn(value));
  },
  update(key, updater) {
    const next = updater(data[key]);
    this.set(key, next);
  },
  subscribe(key, fn) {
    if (!subscribers.has(key)) subscribers.set(key, new Set());
    subscribers.get(key).add(fn);
    return () => subscribers.get(key).delete(fn);
  },
  all() {
    return { ...data };
  },
};
