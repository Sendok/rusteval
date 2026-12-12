(() => {
  let csrf = "";
  const $ = (id) => document.getElementById(id);
  const message = (text) => { $("message").textContent = text; };
  const safe = (s) => String(s ?? "").replace(/[&<>"']/g, c => ({"&":"&amp;","<":"&lt;",">":"&gt;","\"":"&quot;","'":"&#39;"}[c]));

  async function api(path, options = {}) {
    const headers = new Headers(options.headers || {});
    if (csrf && options.method) headers.set("x-csrf-token", csrf);
    const response = await fetch(path, { ...options, headers, credentials: "same-origin" });
    if (!response.ok) throw new Error(`Request failed (${response.status})`);
    return response;
  }

  function rows(runs) {
    const q = $("filter").value.toLowerCase();
    const matches = runs.filter(r => `${r.run_id} ${r.suite_id} ${r.gate.status}`.toLowerCase().includes(q));
    $("rows").innerHTML = matches.map(r => `<tr><td><code>${safe(r.run_id.slice(0, 8))}</code></td><td>${safe(r.suite_id)}</td><td><span class="status ${safe(r.gate.status)}">${safe(r.gate.status)}</span></td><td>${safe(r.counts.pass + r.counts.fail + r.counts.error + r.counts.skip)} / ${safe(r.counts.planned)}</td><td>${safe(Math.round(r.pass_rate * 100))}%</td><td><div class="row"><button class="secondary export" data-format="json" data-id="${safe(r.run_id)}">JSON</button><button class="secondary export" data-format="junit" data-id="${safe(r.run_id)}">JUnit</button><button class="secondary export" data-format="html" data-id="${safe(r.run_id)}">HTML</button></div></td></tr>`).join("");
    $("empty").hidden = matches.length > 0;
    $("runCount").textContent = String(runs.length);
    $("attemptCount").textContent = String(runs.reduce((n, r) => n + Number(r.counts.planned || 0), 0));
    $("latestGate").textContent = runs[0]?.gate.status || "—";
  }

  async function refresh() {
    const result = await (await api("/api/v1/runs")).json();
    rows(result.runs);
  }

  async function connect() {
    const token = location.hash.slice(1);
    history.replaceState(null, "", location.pathname);
    if (!token) throw new Error("Open the one-time local launch link shown in the terminal.");
    const boot = await api("/api/v1/session/bootstrap", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ token }),
    });
    csrf = (await boot.json()).csrf_token;
    $("connection").textContent = "Connected · local only";
    await refresh();
    const stream = new EventSource("/api/v1/runs/events");
    stream.onmessage = () => refresh().catch(() => {});
    stream.onerror = () => { $("connection").textContent = "Reconnecting locally"; };
  }

  $("refresh").addEventListener("click", () => refresh().catch(e => message(e.message)));
  $("filter").addEventListener("input", () => refresh().catch(e => message(e.message)));

  $("runButton").addEventListener("click", async () => {
    $("runButton").disabled = true;
    $("cancelButton").hidden = false;
    message("Running the approved local fixture suite…");
    try {
      const response = await api("/api/v1/runs", { method: "POST" });
      const run = await response.json();
      await refresh();
      const outcome = run.gate.status === "INCOMPLETE" ? "Run interrupted." : `Gate ${run.gate.status}.`;
      message(`${outcome} ${run.counts.pass}/${run.counts.planned} attempts passed.`);
    } catch (e) {
      message(e.message);
    } finally {
      $("runButton").disabled = false;
      $("cancelButton").hidden = true;
    }
  });

  $("cancelButton").addEventListener("click", async () => {
    $("cancelButton").disabled = true;
    try {
      await api("/api/v1/runs/cancel", { method: "POST" });
      message("Cancellation requested. Waiting for the active fixture run to stop…");
    } catch (e) {
      message(e.message);
    } finally {
      $("cancelButton").disabled = false;
    }
  });

  document.addEventListener("click", async event => {
    const button = event.target.closest("button.export");
    if (!button) return;
    try {
      const format = button.dataset.format;
      const response = await api(`/api/v1/runs/${encodeURIComponent(button.dataset.id)}/report?format=${format}`);
      const blob = await response.blob();
      const link = document.createElement("a");
      link.href = URL.createObjectURL(blob);
      link.download = `${button.dataset.id}.${format === "junit" ? "xml" : format}`;
      link.click();
      URL.revokeObjectURL(link.href);
    } catch (e) {
      message(e.message);
    }
  });

  connect().catch(e => {
    $("connection").textContent = "Not connected";
    message(e.message);
  });
})();
