import { keyLabel } from "./keys.js";

export const ACTION_TYPES = [
  { id: "default", label: "Default" },
  { id: "keystroke", label: "Single key", kind: "Key" },
  { id: "shortcut", label: "Shortcut", kind: "Shortcut" },
  { id: "run_macro", label: "Run macro", kind: "Macro" },
  { id: "launch_app", label: "Launch app", kind: "App" },
  { id: "disable", label: "Disable", kind: "Disabled" },
];

// `{ type, value }` of a `KeyAction`; "default" stands for no mapping
export function readAction(action) {
  if (action == null) return { type: "default", value: null };
  if (action === "disable") return { type: "disable", value: null };
  const [type, value] = Object.entries(action)[0];
  return { type, value };
}

// `KeyAction` for an editor choice, or null while it is incomplete
export function buildAction({ type, value }) {
  if (type === "disable") return "disable";
  if (value == null || value.length === 0) return null;
  return { [type]: value };
}

export const actionKind = (action) => ACTION_TYPES.find((t) => t.id === readAction(action).type)?.kind ?? "";

export function actionSummary(action, macros) {
  const { type, value } = readAction(action);
  switch (type) {
    case "keystroke":
      return keyLabel(value);
    case "shortcut":
      return value.map(keyLabel).join(" + ");
    case "run_macro":
      return macros.find((m) => m.id === value)?.name ?? "Missing macro";
    case "launch_app":
      return value.split("/").pop().replace(/\.app$/, "");
    default:
      return "Disabled";
  }
}

export const layerMappings = (mappings, layer) => mappings.filter((m) => m.layer === layer);

export const findMapping = (mappings, layer, source) =>
  mappings.find((m) => m.layer === layer && m.source === source) ?? null;

// Mappings with `source` set to `action` on `layer`, or cleared when `action` is null
export function setMapping(mappings, layer, source, action) {
  const index = mappings.findIndex((m) => m.layer === layer && m.source === source);
  if (!action) return mappings.filter((_, i) => i !== index);
  const mapping = { source, action, layer };
  return index < 0 ? [...mappings, mapping] : mappings.map((m, i) => (i === index ? mapping : m));
}

// Draft patch choosing the Hypershift key, or none. Its own mappings go away: a held key only opens the layer
export const holdKeyPatch = (mappings, key) => ({
  hypershift_key: key || null,
  key_mappings: mappings.filter((m) => m.source !== key),
});
