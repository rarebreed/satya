# Tab 11: Apache Iggy, Topics & PyLance (Admin Telemetry, `#notebook-pane-iggy`)

The **Apache Iggy, Topics & PyLance** tab is an **opt-in Deployment Admin telemetry inspector**. It is hidden by default because Players and GMs never need it during normal play.

![Apache Iggy, Topics & PyLance Admin Telemetry Tab](../../assets/manuals/19_tab_apache_iggy.png)

---

## 1. Enabling the Tab

Open **Hamburger Menu → Settings → Advanced** and check **`Show Apache Iggy, Topics & PyLance Tab`** (`#menu-show-iggy-tab`). Your preference is saved in `localStorage`.

---

## 2. Admin Access & Controls

- **Admin Requirement**: Only accounts listed in `bootstrap_admins` / with `ADMIN` privileges see the live metrics card (`#admin-inspector-card`). Non-admin users see `#iggy-non-admin-notice`.
- **Refresh (`window.satyaRefreshMetrics()`)**: Reloads live topic names, message offsets, and CRC-64-AVRO schema fingerprints in `#topic-metrics-table`.
- **Flush Avro Batches Now (`window.satyaFlushBatches()`)**: Triggers an immediate `.avro` micro-batch flush from the `satya-storage` WAL sink for downstream PyLance ingestion (`data/lance/*.lance`).
