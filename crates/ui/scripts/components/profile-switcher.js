import { api, reportError } from "../api.js";
import { state } from "../state.js";

let outsideHandler = null;

export function renderProfileSwitcher(container) {
  container.innerHTML = "";
  const profiles = state.get("profiles") ?? [];
  const activeId = state.get("activeProfileId");
  const active = profiles.find((p) => p.id === activeId);

  const wrap = document.createElement("div");
  wrap.className = "profile-switcher";

  const btn = document.createElement("button");
  btn.type = "button";
  btn.className = "profile-switcher-btn";
  btn.innerHTML = `
    <span>${active ? escape(active.name) : "No profile"}</span>
    <span class="profile-switcher-caret">▾</span>
  `;

  const menu = document.createElement("div");
  menu.className = "profile-switcher-menu";
  menu.hidden = true;

  if (profiles.length === 0) {
    const empty = document.createElement("div");
    empty.className = "profile-switcher-empty";
    empty.textContent = "No profiles saved";
    menu.appendChild(empty);
  } else {
    profiles.forEach((p) => {
      const item = document.createElement("button");
      item.type = "button";
      item.className = "profile-switcher-item" + (p.id === activeId ? " active" : "");
      item.textContent = p.name;
      item.onclick = async () => {
        menu.hidden = true;
        btn.classList.remove("open");
        try {
          await api.applyProfile(p.id);
          state.set("activeProfileId", p.id);
        } catch (err) {
          reportError(err);
        }
      };
      menu.appendChild(item);
    });
  }

  btn.onclick = (e) => {
    e.stopPropagation();
    const open = menu.hidden;
    menu.hidden = !open;
    btn.classList.toggle("open", open);
  };

  wrap.appendChild(btn);
  wrap.appendChild(menu);
  container.appendChild(wrap);

  if (outsideHandler) document.removeEventListener("click", outsideHandler);
  outsideHandler = (e) => {
    if (!wrap.contains(e.target)) {
      menu.hidden = true;
      btn.classList.remove("open");
    }
  };
  document.addEventListener("click", outsideHandler);
}

function escape(s) {
  return String(s).replace(/[&<>"']/g, (c) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
  })[c]);
}
