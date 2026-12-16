import {
  createIcons,
  Keyboard,
  Lightbulb,
  Layers,
  Replace,
  Settings,
  Bug,
} from "lucide";

const ICONS = { Keyboard, Lightbulb, Layers, Replace, Settings, Bug };

export function renderIcons(root = document) {
  createIcons({ icons: ICONS, attrs: { class: "icon" }, nameAttr: "data-icon", root });
}
