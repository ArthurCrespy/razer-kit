const subscribers = new Map();

const data = {
  connectedDevices: [],
  knownDeviceStates: [],
  // Device being edited, not necessarily connected
  selectedPid: null,
  // Profile applied to the hardware
  activeProfileId: null,
  // Profile being edited when it is not the active one
  editingProfileId: null,
  profiles: [],
  settings: {
    dont_ask_save_new_device: false,
    theme: "system",
    show_in_menu_bar: true,
    start_minimized: false,
    apply_on_connect: true,
    hid_log: false,
  },
  appInfo: null,
  accessibilityGranted: true,
  // Why the mappings are not running, null when they are or when there are none
  remapError: null,
  currentView: "lighting",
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
  subscribe(key, fn) {
    if (!subscribers.has(key)) subscribers.set(key, new Set());
    subscribers.get(key).add(fn);
    return () => subscribers.get(key).delete(fn);
  },
};
