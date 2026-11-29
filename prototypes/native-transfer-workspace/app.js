const state = {
  activeView: "workspace",
  theme: localStorage.getItem("alter-sendmer-theme") || "dark",
  toastTimer: null,
};

const views = [...document.querySelectorAll("[data-panel]")];
const navItems = [...document.querySelectorAll("[data-view]")];
const mainContent = document.querySelector(".main-content");
const toast = document.querySelector("#toast");

// 视图切换集中在工作区层，生产实现可以替换为 NSH 的路由状态。
function showView(viewName) {
  state.activeView = viewName;
  views.forEach((view) => {
    const isVisible = view.dataset.panel === viewName;
    view.hidden = !isVisible;
    view.classList.toggle("is-visible", isVisible);
  });
  navItems.forEach((item) => {
    const isActive = item.dataset.view === viewName;
    item.classList.toggle("is-active", isActive);
    if (isActive) item.setAttribute("aria-current", "page");
    else item.removeAttribute("aria-current");
  });
  mainContent.focus({ preventScroll: true });
}

function notify(message) {
  toast.textContent = message;
  toast.hidden = false;
  window.clearTimeout(state.toastTimer);
  state.toastTimer = window.setTimeout(() => {
    toast.hidden = true;
  }, 2800);
}

function applyTheme() {
  const isLight = state.theme === "light";
  document.body.classList.toggle("is-light", isLight);
  const toggle = document.querySelector("#theme-toggle");
  toggle.setAttribute("aria-pressed", String(isLight));
  toggle.textContent = isLight ? "☀" : "☾";
  toggle.setAttribute("aria-label", isLight ? "切换为深色主题" : "切换为浅色主题");
  toggle.title = isLight ? "切换为深色主题" : "切换为浅色主题";
}

function bindNavigation() {
  navItems.forEach((item) => item.addEventListener("click", () => showView(item.dataset.view)));
  document.querySelectorAll("[data-view-link]").forEach((link) => {
    link.addEventListener("click", () => showView(link.dataset.viewLink));
  });
}

function bindBrand() {
  document.querySelector(".brand").addEventListener("click", (event) => {
    event.preventDefault();
    mainContent.scrollTo({ top: 0, behavior: "smooth" });
    history.replaceState(null, "", "#app-top");
  });
}

function bindFileSelection() {
  const input = document.querySelector("#file-input");
  document.querySelector("#select-files").addEventListener("click", () => input.click());
  input.addEventListener("change", () => {
    const count = input.files.length;
    if (count > 0) notify(`已选择 ${count} 个项目，可以开始发送。`);
  });
}

function bindTicketForm() {
  const form = document.querySelector("#ticket-form");
  const input = document.querySelector("#ticket-input");
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const ticketIsValid = input.value.trim().length >= 8;
    if (!ticketIsValid) {
      form.classList.add("has-error");
      input.focus();
      return;
    }
    form.classList.remove("has-error");
    notify("票据已校验，正在连接发送方。");
    input.value = "";
    document.querySelector("#ticket-hint").textContent = "连接已建立，接收任务已加入活动列表。";
  });
  input.addEventListener("input", () => {
    if (input.value.length > 0) input.setCustomValidity("");
    if (input.checkValidity()) form.classList.remove("has-error");
  });
}

function bindTransferActions() {
  document.querySelectorAll("[data-action]").forEach((button) => {
    button.addEventListener("click", () => {
      const row = button.closest(".transfer-row");
      const name = row.querySelector("h3").textContent;
      if (button.dataset.action === "pause") {
        button.dataset.action = "resume";
        button.textContent = "继续";
        button.setAttribute("aria-label", `继续 ${name}`);
        notify(`${name} 已暂停，已确认数据会保留。`);
      } else if (button.dataset.action === "resume") {
        button.dataset.action = "pause";
        button.textContent = "暂停";
        button.setAttribute("aria-label", `暂停 ${name}`);
        notify(`${name} 已继续传输。`);
      } else {
        row.remove();
        notify(`${name} 已取消，临时数据已清理。`);
      }
    });
  });
}

function bindHistoryDetails() {
  const panel = document.querySelector("#detail-panel");
  const title = document.querySelector("#detail-title");
  const copy = document.querySelector("#detail-copy");
  const details = {
    report: ["report.pdf", "文件已经完成校验并原子提交到目标目录。"],
    archive: ["archive.tar", "接收任务已完成，恢复缓存已经安全清理。"],
    failed: ["release-notes.md", "任务已取消。可以从原始票据重新发起传输。"],
  };
  document.querySelectorAll("[data-detail]").forEach((item) => {
    item.addEventListener("click", () => {
      const detail = details[item.dataset.detail];
      [title.textContent, copy.textContent] = detail;
      panel.hidden = false;
      panel.scrollIntoView({ block: "nearest", behavior: "smooth" });
    });
  });
  document.querySelector("#close-detail").addEventListener("click", () => {
    panel.hidden = true;
  });
}

function bindSettings() {
  const form = document.querySelector("#settings-form");
  const saveState = document.querySelector("#save-state");
  form.addEventListener("change", () => {
    saveState.textContent = "有未保存的修改";
    saveState.style.color = "var(--warning)";
  });
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    saveState.textContent = "设置已保存";
    saveState.style.color = "var(--accent)";
    notify("传输设置已保存到本机。");
  });
  document.querySelector("#clear-history").addEventListener("click", () => {
    document.querySelectorAll(".activity-record").forEach((row) => row.remove());
    notify("已清除已完成记录，已取消任务仍会保留。");
  });
}

document.querySelector("#theme-toggle").addEventListener("click", () => {
  state.theme = state.theme === "dark" ? "light" : "dark";
  localStorage.setItem("alter-sendmer-theme", state.theme);
  applyTheme();
});

applyTheme();
bindBrand();
bindNavigation();
bindFileSelection();
bindTicketForm();
bindTransferActions();
bindHistoryDetails();
bindSettings();
