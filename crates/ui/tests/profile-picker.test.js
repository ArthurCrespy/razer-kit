import assert from "node:assert/strict";
import { test } from "node:test";

import { profilePickerHtml } from "../scripts/components/profile-picker.js";
import { state } from "../scripts/state.js";

test("the profile picker names the edited profile and tells when it is not active", () => {
  assert.match(profilePickerHtml(), /No profile/);
  state.set("profiles", [{ id: "a", name: "Work" }, { id: "b", name: "<Play>" }]);
  state.set("activeProfileId", "a");
  assert.match(profilePickerHtml(), /aria-label="Profile: Work"/);
  state.set("editingProfileId", "b");
  assert.match(profilePickerHtml(), /aria-label="Profile: &lt;Play&gt;, not active"/);
});
