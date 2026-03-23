const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const app = document.getElementById("app");
let currentMetric = "weekly";

function getColor(pct) {
  if (pct >= 90) return "red";
  if (pct >= 75) return "orange";
  if (pct >= 50) return "yellow";
  return "green";
}

function formatTimeLeft(resetAt) {
  if (!resetAt) return "";
  const reset = new Date(resetAt);
  const diff = reset - new Date();
  if (diff <= 0) return "resetting...";
  const h = Math.floor(diff / 3600000);
  const m = Math.floor((diff % 3600000) / 60000);

  const days = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
  const day = days[reset.getDay()];
  const time = reset.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  const dateStr = `${day} ${time}`;

  if (h > 24) return `resets in ${Math.floor(h / 24)}d ${h % 24}h (${dateStr})`;
  if (h > 0) return `resets in ${h}h ${m}m (${dateStr})`;
  return `resets in ${m}m`;
}

function formatTier(raw) {
  if (!raw) return "FREE";
  const t = raw.toUpperCase().replace("DEFAULT_CLAUDE_", "").replace("DEFAULT_", "");
  return t.replace(/_/g, " ");
}

function renderUsageItem(label, limit) {
  if (!limit) return "";
  const pct = Math.round(limit.utilization);
  const color = getColor(pct);
  const time = formatTimeLeft(limit.resets_at);

  return `
    <div class="usage-item">
      <div class="usage-header">
        <span class="usage-label">${label}</span>
        <span class="usage-value ${color}">${pct}%</span>
      </div>
      <div class="usage-bar-bg">
        <div class="usage-bar-fill ${color}" style="width: ${Math.max(pct, 1)}%"></div>
      </div>
      ${time ? `<div class="reset-time">${time}</div>` : ""}
    </div>
  `;
}

function renderExtraUsage(extra) {
  if (!extra || !extra.is_enabled) return "";
  const rawUsed = extra.used_credits || 0;
  const rawLimit = extra.monthly_limit || 0;
  const used = (rawLimit > 1000 ? rawUsed / 100 : rawUsed).toFixed(2);
  const limit = (rawLimit > 1000 ? rawLimit / 100 : rawLimit).toFixed(2);
  return `
    <div class="extra-inline">
      <span class="extra-label">EXTRA USAGE</span>
      <span class="extra-value"><span class="dollar">$</span>${used} <span class="extra-sep">/</span> <span class="dollar">$</span>${limit}</span>
    </div>
  `;
}

function metricBtn(id, label) {
  const active = currentMetric === id ? "active" : "";
  return `<button class="metric-btn ${active}" onclick="setMetric('${id}')">${label}</button>`;
}

function renderDashboard(data) {
  const { usage, tier, trayMetric } = data;
  currentMetric = trayMetric || "weekly";

  if (!usage) {
    return `<div class="error-state fade-in"><div class="icon">?</div><p>No data</p></div>`;
  }

  const items = [];
  if (usage.five_hour) items.push(renderUsageItem("Session (5h)", usage.five_hour));
  if (usage.seven_day) items.push(renderUsageItem("Weekly", usage.seven_day));
  if (usage.seven_day_sonnet) items.push(renderUsageItem("Sonnet (weekly)", usage.seven_day_sonnet));
  if (usage.seven_day_opus) items.push(renderUsageItem("Opus (weekly)", usage.seven_day_opus));
  if (usage.seven_day_cowork) items.push(renderUsageItem("Cowork (weekly)", usage.seven_day_cowork));

  return `
    <div class="header fade-in">
      <h1>CLAUDE BURNRATE</h1>
      <span class="tier-badge">${formatTier(tier)}</span>
    </div>

    <div class="usage-section fade-in">${items.join("")}</div>

    ${usage.extra_usage ? renderExtraUsage(usage.extra_usage) : ""}

    <div class="settings-section fade-in">
      <div class="settings-row">
        <div class="metric-btns">
          ${metricBtn("session", "5H")}
          ${metricBtn("weekly", "WEEK")}
          ${metricBtn("sonnet", "SONNET")}
        </div>
        <button class="refresh-icon-btn" onclick="doRefresh()" title="Refresh">&#x21bb;</button>
      </div>
    </div>
  `;
}

function renderLoading() {
  return `<div class="loading-state"><div class="spinner"></div><div class="loading-text">Connecting...</div></div>`;
}

function renderError(err) {
  return `<div class="error-state fade-in"><div class="icon">!</div><p>Connection failed</p><p class="error-detail">${err}</p><button class="refresh-btn" style="margin-top:14px" onclick="doRefresh()">Retry</button></div>`;
}

async function loadData() {
  try {
    const data = await invoke("get_usage");
    if (data.usage) {
      app.innerHTML = renderDashboard(data);
    } else {
      app.innerHTML = renderLoading();
      const fresh = await invoke("refresh_usage");
      app.innerHTML = renderDashboard(fresh);
    }
  } catch (err) {
    app.innerHTML = renderError(err);
  }
}

window.doRefresh = async function () {
  const btn = document.querySelector(".refresh-icon-btn");
  if (btn) btn.classList.add("loading");
  try {
    const data = await invoke("refresh_usage");
    app.innerHTML = renderDashboard(data);
  } catch (err) {
    app.innerHTML = renderError(err);
  }
};

window.setMetric = async function (metric) {
  currentMetric = metric;
  try {
    await invoke("set_tray_metric", { metric });
    const data = await invoke("get_usage");
    app.innerHTML = renderDashboard(data);
  } catch (_) {}
};

listen("usage-updated", async () => {
  try {
    const data = await invoke("get_usage");
    app.innerHTML = renderDashboard(data);
  } catch (_) {}
});

document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") window.__TAURI__.window.getCurrentWindow().hide();
});

loadData();
