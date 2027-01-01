/* ============================================================================
 * Satya: Awakened — Interactive Web Graphic Novel Reader Engine
 * Zero external dependencies; supports file:// direct open via window.SATYA_GN_ARC4
 * ============================================================================ */

(function () {
  "use strict";

  const DATA = window.SATYA_GN_ARC4;
  if (!DATA || !Array.isArray(DATA.pages)) {
    document.body.innerHTML =
      '<div style="padding:32px;font-family:sans-serif;color:#f87171;">Failed to load <code>arc_4_data.js</code>.</div>';
    return;
  }

  const state = {
    layoutMode: "spread",   // spread | single | webtoon | guided
    styleMode: "B",         // B | C | hybrid | split | wipe
    lettering: true,
    drawerOpen: false,
    spreadIndex: 0,
    pageIndex: 0,
    guidedIndex: 0,
    wipePct: 50,
  };

  // Flatten all 27 panels for Guided Panel View
  const flatPanels = [];
  DATA.pages.forEach((pg, pIdx) => {
    pg.panels.forEach((panel) => {
      flatPanels.push({ page: pg, pageIndex: pIdx, panel });
    });
  });

  const elStage = document.getElementById("gn-stage");
  const elPageIndicator = document.getElementById("gn-page-indicator");
  const elSceneLabel = document.getElementById("gn-scene-label");
  const elStyleLabel = document.getElementById("gn-style-label");
  const elDrawer = document.getElementById("gn-drawer");
  const elDrawerBody = document.getElementById("gn-drawer-body");
  const elGlobalWipe = document.getElementById("gn-global-wipe");
  const elGlobalWipePct = document.getElementById("gn-global-wipe-pct");

  function esc(str) {
    return String(str ?? "")
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function resolvePanelStyle(panel, requestedMode) {
    if (requestedMode === "C") {
      return {
        src: panel.styleC || panel.styleB,
        activeStyle: panel.styleC ? "C" : "B",
        isPendingC: !panel.styleC,
      };
    }
    if (requestedMode === "hybrid") {
      const target = panel.hybridStyle || "B";
      if (target === "C") {
        return {
          src: panel.styleC || panel.styleB,
          activeStyle: panel.styleC ? "C" : "B",
          isPendingC: !panel.styleC,
        };
      }
      return { src: panel.styleB, activeStyle: "B", isPendingC: false };
    }
    return { src: panel.styleB, activeStyle: "B", isPendingC: false };
  }

  function renderLetteringHTML(page, panel) {
    const parts = [];
    if (page.titleBlock && panel.id === page.panels[0].id) {
      parts.push(
        `<div class="gn-title-block">` +
          `<div class="gn-title-series">${esc(page.titleBlock.series)}</div>` +
          `<div class="gn-title-main">${esc(page.titleBlock.title)}</div>` +
          `<div class="gn-title-sub">${esc(page.titleBlock.subtitle)}</div>` +
        `</div>`
      );
    }

    const inner = [];
    (panel.captions || []).forEach((c) => {
      inner.push(
        `<div class="gn-caption" data-variant="${esc(c.variant)}" ` +
          `style="left:${c.x}%;top:${c.y}%;max-width:${c.maxWidth || 44}%;">` +
          `${esc(c.text)}` +
        `</div>`
      );
    });

    (panel.balloons || []).forEach((b) => {
      inner.push(
        `<div class="gn-balloon" data-variant="${esc(b.variant || "speech")}" ` +
          `data-tail="${esc(b.tail || "none")}" ` +
          `style="left:${b.x}%;top:${b.y}%;max-width:${b.maxWidth || 44}%;">` +
          (b.speaker ? `<span class="gn-speaker">${esc(b.speaker)}</span>` : "") +
          `${esc(b.text)}` +
        `</div>`
      );
    });

    if (inner.length) {
      parts.push(`<div class="gn-lettering">${inner.join("")}</div>`);
    }
    return parts.join("");
  }

  function renderPanelHTML(page, panel, overrideAspect) {
    const aspectStyle = `aspect-ratio:${overrideAspect || panel.aspect};`;
    let mediaHTML = "";

    if (state.styleMode === "split") {
      const rightSrc = panel.styleC || panel.styleB;
      const rightTag = panel.styleC ? "STYLE C" : "STYLE C (PENDING — SHOWING B)";
      mediaHTML =
        `<div class="gn-panel-media gn-split-wrap" style="${aspectStyle}">` +
          `<div class="gn-split-slot">` +
            `<span class="gn-split-tag">STYLE B</span>` +
            `<img class="gn-panel-img" src="${esc(panel.styleB)}" alt="${esc(panel.alt)} (Style B)" loading="eager"/>` +
          `</div>` +
          `<div class="gn-split-slot">` +
            `<span class="gn-split-tag">${rightTag}</span>` +
            `<img class="gn-panel-img" src="${esc(rightSrc)}" alt="${esc(panel.alt)} (Style C)" loading="eager"/>` +
          `</div>` +
        `</div>`;
    } else if (state.styleMode === "wipe") {
      const hasC = Boolean(panel.styleC);
      if (hasC) {
        mediaHTML =
          `<div class="gn-panel-media gn-wipe-stage" data-wipe-panel="${esc(panel.id)}" style="${aspectStyle};--wipe:${state.wipePct}%;">` +
            `<img class="gn-panel-img" src="${esc(panel.styleC)}" alt="${esc(panel.alt)} (Style C)" loading="eager"/>` +
            `<div class="gn-wipe-top">` +
              `<img class="gn-panel-img" src="${esc(panel.styleB)}" alt="${esc(panel.alt)} (Style B)" loading="eager"/>` +
            `</div>` +
            `<div class="gn-wipe-divider"></div>` +
            `<div class="gn-wipe-handle" title="Drag to compare Style B (left) vs Style C (right)">B &#8596; C</div>` +
          `</div>`;
      } else {
        mediaHTML =
          `<div class="gn-panel-media" style="${aspectStyle}">` +
            `<img class="gn-panel-img" src="${esc(panel.styleB)}" alt="${esc(panel.alt)}" loading="eager"/>` +
            `<span class="gn-pending-pill">Style C pending 4h quota reset (showing B)</span>` +
          `</div>`;
      }
    } else {
      const resolved = resolvePanelStyle(panel, state.styleMode);
      const pendingBadge = resolved.isPendingC
        ? `<span class="gn-pending-pill">Style C pending quota reset (showing B)</span>`
        : "";
      const hybridTag =
        state.styleMode === "hybrid"
          ? `<span class="gn-split-tag" style="top:auto;bottom:7px;right:7px;left:auto;">HYBRID: STYLE ${resolved.activeStyle}</span>`
          : "";
      mediaHTML =
        `<div class="gn-panel-media" style="${aspectStyle}">` +
          `<img class="gn-panel-img" src="${esc(resolved.src)}" alt="${esc(panel.alt)}" loading="eager"/>` +
          pendingBadge +
          hybridTag +
        `</div>`;
    }

    return (
      `<div class="gn-panel" data-area="${esc(panel.area)}" data-panel-id="${esc(panel.id)}">` +
        mediaHTML +
        renderLetteringHTML(page, panel) +
      `</div>`
    );
  }

  function renderPageHTML(page) {
    const panelsHTML = page.panels.map((p) => renderPanelHTML(page, p)).join("");
    return (
      `<section class="gn-page" data-page="${page.pageNumber}" data-side="${esc(page.bookSide)}">` +
        `<div class="gn-page-grid" data-layout="${esc(page.layout)}">${panelsHTML}</div>` +
        `<footer class="gn-page-footer">` +
          `<span>${esc(page.sceneTitle)}</span>` +
          `<span>Page ${page.pageNumber} / ${DATA.pages.length} &middot; Arc 4 OGN (~${DATA.plannedTotalPages} pp.)</span>` +
        `</footer>` +
      `</section>`
    );
  }

  function bindWipeInteractions() {
    elStage.querySelectorAll(".gn-wipe-stage").forEach((stage) => {
      let dragging = false;
      const updateFromClientX = (clientX) => {
        const rect = stage.getBoundingClientRect();
        if (!rect.width) return;
        const pct = Math.max(4, Math.min(96, ((clientX - rect.left) / rect.width) * 100));
        state.wipePct = Math.round(pct);
        elStage.querySelectorAll(".gn-wipe-stage").forEach((s) => {
          s.style.setProperty("--wipe", state.wipePct + "%");
        });
        if (elGlobalWipe) elGlobalWipe.value = String(state.wipePct);
        if (elGlobalWipePct) elGlobalWipePct.textContent = `${state.wipePct}%`;
      };

      stage.addEventListener("pointerdown", (e) => {
        dragging = true;
        stage.setPointerCapture(e.pointerId);
        updateFromClientX(e.clientX);
      });
      stage.addEventListener("pointermove", (e) => {
        if (dragging) updateFromClientX(e.clientX);
      });
      stage.addEventListener("pointerup", () => {
        dragging = false;
      });
      stage.addEventListener("pointercancel", () => {
        dragging = false;
      });
    });

    // Clicking a panel in Spread/Single/Webtoon opens Guided Panel View unless wiping
    elStage.querySelectorAll(".gn-panel").forEach((panelEl) => {
      panelEl.addEventListener("click", (e) => {
        if (state.styleMode === "wipe") return;
        if (e.target.closest("a, button")) return;
        const pid = panelEl.getAttribute("data-panel-id");
        const foundIdx = flatPanels.findIndex((x) => x.panel.id === pid);
        if (foundIdx >= 0 && state.layoutMode !== "guided") {
          state.guidedIndex = foundIdx;
          state.layoutMode = "guided";
          render();
        }
      });
    });
  }

  function renderDrawer(activePages) {
    if (!state.drawerOpen) {
      elDrawer.hidden = true;
      return;
    }
    elDrawer.hidden = false;

    const pagesHtml = activePages
      .map((pg) => {
        const panelBlocks = pg.panels
          .map((p) => {
            const lines = []
              .concat(
                (p.captions || []).map(
                  (c) => `<div class="gn-drawer-line"><strong>[${esc(c.variant).toUpperCase()}]</strong> ${esc(c.text)}</div>`
                )
              )
              .concat(
                (p.balloons || []).map(
                  (b) => `<div class="gn-drawer-line"><strong>${esc(b.speaker || "Voice")}:</strong> ${esc(b.text)}</div>`
                )
              );
            return (
              `<div class="gn-drawer-panel">` +
                `<header><span>${esc(p.id)} (${esc(p.aspect)})</span><span>Hybrid: Style ${esc(p.hybridStyle)} &middot; ${p.styleC ? "B + C ready" : "B ready / C pending"}</span></header>` +
                `<div class="gn-drawer-line" style="color:#93a7c4;"><em>${esc(p.cameraNote)}</em></div>` +
                lines.join("") +
              `</div>`
            );
          })
          .join("");
        return (
          `<div class="gn-drawer-section">` +
            `<strong>Page ${pg.pageNumber}: ${esc(pg.sceneTitle)}</strong><br/>` +
            `<span style="color:#93a7c4;font-size:11.5px;">${esc(pg.location)} &middot; ${esc(pg.weather)}</span>` +
            `<div style="margin-top:8px;">${panelBlocks}</div>` +
          `</div>`
        );
      })
      .join("");

    const movementHtml = DATA.movements
      .map(
        (m) =>
          `<div class="gn-drawer-line"><strong>${esc(m.title)}</strong> (pp. ${esc(m.pages)}, ${esc(m.episodes)}): ${esc(m.summary)}</div>`
      )
      .join("");

    elDrawerBody.innerHTML =
      pagesHtml +
      `<div class="gn-drawer-section">` +
        `<strong>Full ~${DATA.plannedTotalPages}-Page OGN Architecture</strong>` +
        movementHtml +
      `</div>`;
  }

  function updateToolbarButtons() {
    document.querySelectorAll("[data-layout]").forEach((btn) => {
      btn.classList.toggle("is-active", btn.getAttribute("data-layout") === state.layoutMode);
    });
    document.querySelectorAll("[data-style]").forEach((btn) => {
      btn.classList.toggle("is-active", btn.getAttribute("data-style") === state.styleMode);
    });
    const btnLet = document.getElementById("btn-lettering");
    if (btnLet) {
      btnLet.classList.toggle("is-active", state.lettering);
      btnLet.textContent = state.lettering ? "Lettering: ON (L)" : "Clean Art (L)";
    }
    const btnScript = document.getElementById("btn-script");
    if (btnScript) btnScript.classList.toggle("is-active", state.drawerOpen);

    document.body.setAttribute("data-layout-mode", state.layoutMode);
    document.body.setAttribute("data-style-mode", state.styleMode);
    document.body.setAttribute("data-lettering", state.lettering ? "on" : "off");
  }

  function render() {
    updateToolbarButtons();

    let activePages = [];
    if (state.layoutMode === "spread") {
      const pair = DATA.spreads[state.spreadIndex] || DATA.spreads[0];
      activePages = pair.map((num) => DATA.pages[num - 1]).filter(Boolean);
      const facingCls = activePages.length === 2 ? "is-facing" : "is-single";
      elStage.innerHTML = `<div class="gn-spread ${facingCls}">${activePages.map(renderPageHTML).join("")}</div>`;
      elPageIndicator.textContent =
        activePages.length === 2
          ? `Pages ${activePages[0].pageNumber}–${activePages[1].pageNumber} / 10`
          : `Page ${activePages[0].pageNumber} / 10`;
    } else if (state.layoutMode === "single") {
      const pg = DATA.pages[state.pageIndex] || DATA.pages[0];
      activePages = [pg];
      elStage.innerHTML = `<div class="gn-spread is-single">${renderPageHTML(pg)}</div>`;
      elPageIndicator.textContent = `Page ${pg.pageNumber} / 10`;
    } else if (state.layoutMode === "webtoon") {
      activePages = DATA.pages;
      elStage.innerHTML = `<div class="gn-spread">${DATA.pages.map(renderPageHTML).join("")}</div>`;
      elPageIndicator.textContent = `All 10 Pages`;
    } else if (state.layoutMode === "guided") {
      const item = flatPanels[state.guidedIndex] || flatPanels[0];
      activePages = [item.page];
      elStage.innerHTML =
        `<div class="gn-guided-stage">` +
          `<div class="gn-guided-bar">` +
            `<span>Page ${item.page.pageNumber} &middot; Panel ${state.guidedIndex + 1} of ${flatPanels.length} (${esc(item.panel.id)})</span>` +
            `<button type="button" class="gn-btn" id="btn-exit-guided">Back to Page View</button>` +
          `</div>` +
          `<div class="gn-guided-frame">${renderPanelHTML(item.page, item.panel)}</div>` +
        `</div>`;
      elPageIndicator.textContent = `Panel ${state.guidedIndex + 1} / ${flatPanels.length}`;
      const exitBtn = document.getElementById("btn-exit-guided");
      if (exitBtn) {
        exitBtn.addEventListener("click", () => {
          state.layoutMode = "spread";
          state.pageIndex = item.pageIndex;
          syncSpreadFromPage();
          render();
        });
      }
    }

    elSceneLabel.textContent = activePages.map((p) => `P.${p.pageNumber}: ${p.sceneTitle}`).join("  |  ");
    const styleDesc =
      state.styleMode === "split"
        ? "Side-by-Side (Style B | Style C)"
        : state.styleMode === "wipe"
        ? "Curtain Wipe Slider (Drag B ↔ C)"
        : (DATA.styleMeta[state.styleMode] && DATA.styleMeta[state.styleMode].label) || state.styleMode;
    elStyleLabel.textContent = styleDesc;

    bindWipeInteractions();
    renderDrawer(activePages);
  }

  function syncSpreadFromPage() {
    const pNum = state.pageIndex + 1;
    const sIdx = DATA.spreads.findIndex((pair) => pair.includes(pNum));
    if (sIdx >= 0) state.spreadIndex = sIdx;
  }

  function stepNav(delta) {
    if (state.layoutMode === "spread") {
      state.spreadIndex = Math.max(0, Math.min(DATA.spreads.length - 1, state.spreadIndex + delta));
      state.pageIndex = (DATA.spreads[state.spreadIndex][0] || 1) - 1;
    } else if (state.layoutMode === "single") {
      state.pageIndex = Math.max(0, Math.min(DATA.pages.length - 1, state.pageIndex + delta));
      syncSpreadFromPage();
    } else if (state.layoutMode === "guided") {
      state.guidedIndex = Math.max(0, Math.min(flatPanels.length - 1, state.guidedIndex + delta));
    }
    render();
  }

  // Bind toolbar clicks
  document.querySelectorAll("[data-layout]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.layoutMode = btn.getAttribute("data-layout");
      render();
    });
  });

  document.querySelectorAll("[data-style]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.styleMode = btn.getAttribute("data-style");
      render();
    });
  });

  document.getElementById("btn-prev").addEventListener("click", () => stepNav(-1));
  document.getElementById("btn-next").addEventListener("click", () => stepNav(1));
  document.getElementById("btn-lettering").addEventListener("click", () => {
    state.lettering = !state.lettering;
    render();
  });
  document.getElementById("btn-script").addEventListener("click", () => {
    state.drawerOpen = !state.drawerOpen;
    render();
  });

  if (elGlobalWipe) {
    elGlobalWipe.addEventListener("input", () => {
      state.wipePct = Number(elGlobalWipe.value);
      elStage.querySelectorAll(".gn-wipe-stage").forEach((s) => {
        s.style.setProperty("--wipe", state.wipePct + "%");
      });
      if (elGlobalWipePct) elGlobalWipePct.textContent = `${state.wipePct}%`;
    });
  }

  // Keyboard shortcuts
  document.addEventListener("keydown", (e) => {
    if (e.target && /INPUT|TEXTAREA|SELECT/.test(e.target.tagName)) return;
    if (e.key === "ArrowLeft") {
      stepNav(-1);
    } else if (e.key === "ArrowRight") {
      stepNav(1);
    } else if (e.key.toLowerCase() === "b") {
      state.styleMode = "B";
      render();
    } else if (e.key.toLowerCase() === "c") {
      state.styleMode = "C";
      render();
    } else if (e.key.toLowerCase() === "h") {
      state.styleMode = "hybrid";
      render();
    } else if (e.key.toLowerCase() === "w") {
      state.styleMode = "wipe";
      render();
    } else if (e.key.toLowerCase() === "l") {
      state.lettering = !state.lettering;
      render();
    } else if (e.key.toLowerCase() === "s") {
      state.drawerOpen = !state.drawerOpen;
      render();
    }
  });

  render();
})();
